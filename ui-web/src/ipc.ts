import { invoke } from '@tauri-apps/api/core';
import { bootDaily, dailyActive, dailyDispatch } from './daily';
import type { ActionDto, UiState } from './types';

type Listener = (state: UiState) => void;

const listeners: Listener[] = [];
let queue: Promise<void> = Promise.resolve();
let latest: UiState | null = null;
let pollTimer: ReturnType<typeof setInterval> | null = null;
let fetchStarted = false;

function tauriInternals(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

function deliver(state: UiState): void {
  latest = state;
  for (const listener of listeners) {
    listener(state);
  }
  if (state.phase === 'installing') {
    startPoll();
  } else {
    stopPoll();
  }
}

function enqueue(task: () => Promise<void>): Promise<void> {
  const run = queue.then(task, task);
  queue = run.then(
    () => undefined,
    () => undefined,
  );
  return run;
}

function startPoll(): void {
  if (pollTimer !== null || !tauriInternals()) {
    return;
  }
  pollTimer = setInterval(() => {
    void enqueue(async () => {
      const state = await invoke<UiState>('get_state');
      deliver(state);
    });
  }, 500);
}

function stopPoll(): void {
  if (pollTimer !== null) {
    clearInterval(pollTimer);
    pollTimer = null;
  }
}

/** Delivers `state` to subscribers. Does not call `invoke`. */
export function publish(state: UiState): void {
  deliver(state);
}

/**
 * Registers `cb`. The first subscribe inside Tauri fetches `get_state`.
 * One poll timer, shared by every subscriber, runs only while the latest
 * phase is `installing`.
 */
export function subscribe(cb: Listener): () => void {
  listeners.push(cb);
  if (latest !== null) {
    cb(latest);
  }
  if (tauriInternals() && !fetchStarted) {
    fetchStarted = true;
    void enqueue(async () => {
      const state = await invoke<UiState>('get_state');
      deliver(state);
    });
  }
  return () => {
    const index = listeners.indexOf(cb);
    if (index >= 0) {
      listeners.splice(index, 1);
    }
  };
}

/** Queues `dispatch` behind any in-flight `get_state` or `dispatch`. */
export function dispatch(action: ActionDto): Promise<UiState> {
  const slot: { state: UiState | null } = { state: null };
  const run = enqueue(async () => {
    if (!tauriInternals()) {
      if (!dailyActive()) {
        if (latest !== null) {
          slot.state = latest;
          return;
        }
        await bootDaily();
      }
      const state = await dailyDispatch(action);
      deliver(state);
      slot.state = state;
      return;
    }
    const state = await invoke<UiState>('dispatch', { action });
    deliver(state);
    slot.state = state;
  });
  return run.then(() => {
    const state = slot.state;
    if (state === null) {
      throw new Error('dispatch produced no state');
    }
    return state;
  });
}
