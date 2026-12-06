import type { ActionDto, Phase, UiState } from './types';

type Engine = {
  load_daily(dailyJson: string, progressJson?: string): string;
  dispatch_action(actionJson: string): string;
  save_progress(elapsedMs: bigint, completedAt?: string): string;
};

let engine: Engine | null = null;
let loadedDate: string | null = null;
let anchorMs = 0;
let anchorAt = 0;
let running = false;
let phase: Phase = 'playing';
let starting: Promise<UiState> | null = null;
let watching = false;

export function inTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export function dailyActive(): boolean {
  return engine !== null && loadedDate !== null;
}

export function bootDaily(): Promise<UiState> {
  if (starting === null) {
    starting = openDate(utcDate(0), true).catch((err: unknown) => {
      starting = null;
      throw err;
    });
  }
  return starting;
}

export async function dailyDispatch(action: ActionDto): Promise<UiState> {
  if (!dailyActive()) {
    await bootDaily();
  }
  if (action.type === 'newPuzzle') {
    if (loadedDate === null) {
      throw new Error('no puzzle is loaded');
    }
    return openDate(nextDate(loadedDate), false);
  }
  if (engine === null) {
    throw new Error('no puzzle is loaded');
  }
  let raw: string;
  try {
    raw = engine.dispatch_action(JSON.stringify(action));
  } catch (err) {
    throw new Error(errorText(err));
  }
  const state = note(JSON.parse(raw) as UiState);
  save(state.elapsedMs);
  return state;
}

async function openDate(date: string, clearBadProgress: boolean): Promise<UiState> {
  const host = await ensureEngine();
  watchPage();
  const response = await fetch(dailyUrl(date));
  const dailyJson = response.ok ? await response.text() : '';
  if (!response.ok || !dailyJson.trimStart().startsWith('{')) {
    throw new Error(`Could not load the puzzle for ${date}.`);
  }
  const key = storageKey(date);
  const saved = readSaved(key);
  let raw: string;
  try {
    raw = host.load_daily(dailyJson, saved ?? undefined);
  } catch (err) {
    const message = errorText(err);
    if (saved !== null && clearBadProgress && message.startsWith('progress:')) {
      localStorage.removeItem(key);
      raw = host.load_daily(dailyJson);
    } else {
      throw new Error(message);
    }
  }
  resetClock();
  loadedDate = date;
  const state = note(JSON.parse(raw) as UiState);
  save(state.elapsedMs);
  return state;
}

async function ensureEngine(): Promise<Engine> {
  if (engine !== null) {
    return engine;
  }
  const configured = import.meta.env.VITE_WASM_URL;
  const href = configured
    ? new URL(configured, document.baseURI).href
    : new URL('./daily/pkg/crossword_wasm.js', import.meta.url).href;
  const load = new Function('href', 'return import(href)') as (
    href: string,
  ) => Promise<Engine & { default(module?: unknown): Promise<unknown> }>;
  const mod = await load(href);
  await mod.default();
  engine = mod;
  return mod;
}

function note(state: UiState): UiState {
  phase = state.phase;
  if (state.phase === 'playing') {
    if (!running) {
      anchorMs = state.elapsedMs;
      anchorAt = Date.now();
      running = true;
    }
    return { ...state, elapsedMs: liveElapsed() };
  }
  if (running) {
    anchorMs = liveElapsed();
    running = false;
  } else {
    anchorMs = state.elapsedMs;
  }
  return { ...state, elapsedMs: anchorMs };
}

function liveElapsed(): number {
  if (!running) return anchorMs;
  return anchorMs + Math.max(0, Date.now() - anchorAt);
}

function resetClock(): void {
  anchorMs = 0;
  anchorAt = 0;
  running = false;
}

function save(elapsedMs: number): void {
  if (engine === null || loadedDate === null) return;
  const completed = phase === 'solved' ? stamp(new Date()) : undefined;
  const json = engine.save_progress(BigInt(Math.max(0, Math.trunc(elapsedMs))), completed);
  try {
    localStorage.setItem(storageKey(loadedDate), json);
  } catch {
    // A private window can refuse the write. Play still works.
  }
}

function watchPage(): void {
  if (watching || typeof window === 'undefined') return;
  watching = true;
  window.addEventListener('pagehide', () => {
    save(liveElapsed());
  });
}

function readSaved(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function storageKey(date: string): string {
  return `daily:${date}`;
}

function dailyUrl(date: string): string {
  return new URL(`daily/${date}.json`, document.baseURI).href;
}

export function utcDate(offsetDays: number): string {
  const now = new Date();
  const utc = new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate() + offsetDays));
  return format(utc);
}

function nextDate(date: string): string {
  const [year, month, day] = date.split('-').map((part) => Number(part));
  return format(new Date(Date.UTC(year, month - 1, day + 1)));
}

function format(utc: Date): string {
  const year = utc.getUTCFullYear();
  const month = String(utc.getUTCMonth() + 1).padStart(2, '0');
  const day = String(utc.getUTCDate()).padStart(2, '0');
  return `${year}-${month}-${day}`;
}

function stamp(now: Date): string {
  const year = now.getUTCFullYear();
  const month = String(now.getUTCMonth() + 1).padStart(2, '0');
  const day = String(now.getUTCDate()).padStart(2, '0');
  const hour = String(now.getUTCHours()).padStart(2, '0');
  const minute = String(now.getUTCMinutes()).padStart(2, '0');
  const second = String(now.getUTCSeconds()).padStart(2, '0');
  return `${year}-${month}-${day}T${hour}:${minute}:${second}Z`;
}

function errorText(err: unknown): string {
  if (err instanceof Error) return err.message;
  return String(err);
}
