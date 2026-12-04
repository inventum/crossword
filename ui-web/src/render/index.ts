// Play window. Subscribes to ipc state and paints #app.
// The thesaurus mount is an empty #thesaurus-root. This module does not fill it.

import { listen } from '@tauri-apps/api/event';
import { cellLabel, trapFocus } from '../a11y';
import * as ipc from '../ipc';
import {
  isDialogCancelKey,
  keyToAction,
  type KeyLike,
  type KeymapCtx,
} from '../input/keymap';
import { QUERY_MAX } from '../thesaurus';
import type { ActionDto, Cell, Clue, Direction, Mark, UiState } from '../types';
import { elapsedSince, formatElapsed } from './clock';
import '../styles.css';

type Pending = 'newPuzzle' | 'revealPuzzle';

type SimpleAction = 'checkLetter' | 'checkWord' | 'checkPuzzle' | 'revealLetter' | 'revealWord';

const MARK_GLYPH: Record<Mark, string | null> = {
  none: null,
  wrong: '✗',
  correct: '✓',
  revealed: '◆',
};

let mounted = false;
let appEl: HTMLElement | null = null;
let view: UiState | null = null;
let confirm: Pending | null = null;
let clockBaseMs = 0;
let clockBaseAt = 0;
let releaseTrap: (() => void) | null = null;

function tauriInternals(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

function appRoot(): HTMLElement {
  const found = document.getElementById('app');
  if (found) return found;
  const created = document.createElement('div');
  created.id = 'app';
  document.body.append(created);
  return created;
}

function el<T extends keyof HTMLElementTagNameMap>(
  tag: T,
  attrs: Record<string, string> = {},
  children: ReadonlyArray<Node | string> = [],
): HTMLElementTagNameMap[T] {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(attrs)) {
    if (key === 'class') node.className = value;
    else node.setAttribute(key, value);
  }
  for (const child of children) node.append(child);
  return node;
}

async function send(action: ActionDto): Promise<void> {
  try {
    await ipc.dispatch(action);
  } catch {
    // No session yet, or the command failed. The next payload repaints.
  }
}

function cellAt(state: UiState, row: number, col: number): Cell | null {
  if (row < 0 || col < 0 || row >= state.rows || col >= state.cols) return null;
  return state.cells[row * state.cols + col] ?? null;
}

function blocked(cell: Cell | null): boolean {
  return cell === null || cell.block;
}

function hasFilledLetter(state: UiState): boolean {
  return state.cells.some((cell) => cell.letter !== null && cell.letter.length > 0);
}

function entryStart(
  state: UiState,
  row: number,
  col: number,
  direction: Direction,
): { row: number; col: number } | null {
  if (blocked(cellAt(state, row, col))) return null;
  let r = row;
  let c = col;
  if (direction === 'across') {
    while (c > 0 && !blocked(cellAt(state, r, c - 1))) c -= 1;
  } else {
    while (r > 0 && !blocked(cellAt(state, r - 1, c))) r -= 1;
  }
  return { row: r, col: c };
}

function clueRef(
  state: UiState,
  row: number,
  col: number,
  direction: Direction,
): { number: number; direction: Direction } | null {
  const start = entryStart(state, row, col, direction);
  if (start === null) return null;
  const number = cellAt(state, start.row, start.col)?.number;
  if (number === null || number === undefined) return null;
  return { number, direction };
}

function activeClue(state: UiState): { number: number; direction: Direction } | null {
  return clueRef(state, state.cursor.row, state.cursor.col, state.direction);
}

function entryIndexes(state: UiState): Set<number> {
  const indexes = new Set<number>();
  const start = entryStart(state, state.cursor.row, state.cursor.col, state.direction);
  if (start === null) return indexes;
  let row = start.row;
  let col = start.col;
  while (row < state.rows && col < state.cols) {
    const cell = cellAt(state, row, col);
    if (blocked(cell)) break;
    indexes.add(row * state.cols + col);
    if (state.direction === 'across') col += 1;
    else row += 1;
  }
  return indexes;
}

function isStart(state: UiState, row: number, col: number, direction: Direction): boolean {
  if (blocked(cellAt(state, row, col))) return false;
  if (direction === 'across') {
    const atEdge = col === 0 || blocked(cellAt(state, row, col - 1));
    const hasRun = col + 1 < state.cols && !blocked(cellAt(state, row, col + 1));
    return atEdge && hasRun;
  }
  const atEdge = row === 0 || blocked(cellAt(state, row - 1, col));
  const hasRun = row + 1 < state.rows && !blocked(cellAt(state, row + 1, col));
  return atEdge && hasRun;
}

function clueStart(state: UiState, clue: Clue): { row: number; col: number } | null {
  let fallback: { row: number; col: number } | null = null;
  for (let row = 0; row < state.rows; row += 1) {
    for (let col = 0; col < state.cols; col += 1) {
      const cell = cellAt(state, row, col);
      if (cell === null || cell.block || cell.number !== clue.number) continue;
      const at = { row, col };
      if (fallback === null) fallback = at;
      if (isStart(state, row, col, clue.direction)) return at;
    }
  }
  return fallback;
}

function labelFor(state: UiState, row: number, col: number, cell: Cell): string {
  if (cell.block) return cellLabel(row + 1, col + 1, true, null, cell.mark, null);
  const other: Direction = state.direction === 'across' ? 'down' : 'across';
  const clue = clueRef(state, row, col, state.direction) ?? clueRef(state, row, col, other);
  return cellLabel(row + 1, col + 1, false, cell.letter, cell.mark, clue);
}

function liveText(state: UiState): string {
  const wrong = state.cells.filter((cell) => cell.mark === 'wrong').length;
  const revealed = state.cells.filter((cell) => cell.mark === 'revealed').length;
  if (state.phase === 'solved') return revealed > 0 ? 'Solved. Revealed' : 'Solved';
  if (wrong > 0 && revealed > 0) return `${wrong} incorrect. Revealed`;
  if (wrong > 0) return `${wrong} incorrect`;
  if (revealed > 0) return 'Revealed';
  return '';
}

function seedText(state: UiState): string {
  if (state.puzzleId !== '') return state.puzzleId;
  return `seed-${state.seed}`;
}

function shownMs(): number {
  if (view === null) return 0;
  return elapsedSince(clockBaseMs, clockBaseAt, Date.now(), view.phase === 'playing');
}

function writeClock(node: HTMLElement, ms: number): void {
  const text = formatElapsed(ms);
  node.textContent = text;
  node.setAttribute('aria-label', `Elapsed ${text}`);
}

function tickClock(): void {
  // Local display only. Playing does not call get_state on a timer.
  if (view === null || view.phase !== 'playing' || appEl === null) return;
  const node = appEl.querySelector<HTMLElement>('.toolbar__time');
  if (node === null) return;
  writeClock(node, shownMs());
}

function actionButton(text: string, label: string, type: SimpleAction): HTMLButtonElement {
  const button = el('button', { type: 'button', 'aria-label': label }, [text]);
  button.addEventListener('click', () => {
    void send({ type });
  });
  return button;
}

function group(name: string, items: ReadonlyArray<[string, string, SimpleAction]>): HTMLElement {
  const label = el('span', { class: 'toolbar__name', id: `toolbar-${name}` }, [name]);
  const buttons = items.map(([text, aria, type]) => actionButton(text, aria, type));
  return el('div', { class: 'toolbar__group', role: 'group', 'aria-labelledby': label.id }, [
    label,
    ...buttons,
  ]);
}

function buildToolbar(state: UiState): HTMLElement {
  const time = el('span', { class: 'toolbar__time' });
  writeClock(time, shownMs());
  const status = el('p', {
    class: 'toolbar__status',
    role: 'status',
    'aria-live': 'polite',
    'aria-atomic': 'true',
  });
  status.textContent = liveText(state);
  const fresh = el('button', { type: 'button', class: 'toolbar__new' }, ['New puzzle']);
  fresh.addEventListener('click', () => requestNewPuzzle());
  return el('div', { class: 'toolbar' }, [
    el('span', { class: 'toolbar__seed' }, [seedText(state)]),
    el('span', { class: 'toolbar__size' }, [`${state.rows}×${state.cols}`]),
    time,
    status,
    el('span', { class: 'toolbar__spacer', 'aria-hidden': 'true' }),
    group('Check', [
      ['Letter', 'Check letter', 'checkLetter'],
      ['Word', 'Check word', 'checkWord'],
      ['Puzzle', 'Check puzzle', 'checkPuzzle'],
    ]),
    group('Reveal', [
      ['Letter', 'Reveal letter', 'revealLetter'],
      ['Word', 'Reveal word', 'revealWord'],
    ]),
    fresh,
  ]);
}

function buildCell(state: UiState, row: number, col: number, active: Set<number>): HTMLElement {
  const data = cellAt(state, row, col) ?? { letter: null, mark: 'none', number: null, block: true };
  const cursor = !data.block && state.cursor.row === row && state.cursor.col === col;
  const classes = ['cell'];
  if (data.block) classes.push('cell--block');
  if (!data.block && active.has(row * state.cols + col)) classes.push('cell--entry');
  if (cursor) classes.push('cell--cursor');
  if (!data.block && data.mark !== 'none') classes.push(`cell--${data.mark}`);
  const node = el('div', {
    class: classes.join(' '),
    role: 'gridcell',
    'aria-label': labelFor(state, row, col, data),
    'aria-rowindex': String(row + 1),
    'aria-colindex': String(col + 1),
    tabindex: cursor ? '0' : '-1',
  });
  if (cursor) node.setAttribute('aria-selected', 'true');
  if (!data.block && data.number !== null) {
    node.append(el('span', { class: 'cell__num', 'aria-hidden': 'true' }, [String(data.number)]));
  }
  if (!data.block) {
    node.append(el('span', { class: 'cell__letter' }, [data.letter ?? '']));
    const glyph = MARK_GLYPH[data.mark];
    if (glyph !== null) {
      node.append(el('span', { class: 'cell__glyph', 'aria-hidden': 'true' }, [glyph]));
    }
    node.addEventListener('click', () => {
      void send({ type: 'setCursor', row, col });
    });
  }
  return node;
}

function buildGrid(state: UiState): HTMLElement {
  const grid = el('div', {
    class: 'grid',
    role: 'grid',
    'aria-label': 'Puzzle',
    'aria-rowcount': String(state.rows),
    'aria-colcount': String(state.cols),
  });
  grid.style.setProperty('--rows', String(state.rows));
  grid.style.setProperty('--cols', String(state.cols));
  grid.style.aspectRatio = `${state.cols} / ${state.rows}`;
  const active = entryIndexes(state);
  for (let row = 0; row < state.rows; row += 1) {
    const rowEl = el('div', { class: 'grid__row', role: 'row' });
    for (let col = 0; col < state.cols; col += 1) {
      rowEl.append(buildCell(state, row, col, active));
    }
    grid.append(rowEl);
  }
  if (grid.querySelector('[tabindex="0"]') === null) {
    const open = grid.querySelector<HTMLElement>('[role="gridcell"]:not(.cell--block)');
    if (open !== null) open.tabIndex = 0;
  }
  return grid;
}

function buildClueSection(state: UiState, direction: Direction): HTMLElement {
  const headingId = `clues-${direction}`;
  const listClass = direction === 'across' ? 'clues clues--stack' : 'clues clues--wrap';
  const sectionClass = direction === 'across' ? 'across' : 'down';
  const active = activeClue(state);
  const items = state.clues
    .filter((clue) => clue.direction === direction)
    .map((clue) => {
      const button = el('button', { type: 'button', class: 'clue' }, [
        el('span', { class: 'clue__num' }, [String(clue.number)]),
        el('span', { class: 'clue__text' }, [clue.text]),
      ]);
      if (active !== null && active.direction === clue.direction && active.number === clue.number) {
        button.setAttribute('aria-current', 'true');
      }
      button.addEventListener('click', () => {
        void chooseClue(clue);
      });
      const copy = el(
        'button',
        { type: 'button', class: 'clue__copy', 'aria-label': 'Copy clue into thesaurus' },
        ['Copy'],
      );
      copy.addEventListener('click', () => {
        copyClue(clue);
      });
      return el('li', {}, [el('div', { class: 'clue-row' }, [button, copy])]);
    });
  const title = direction === 'across' ? 'Across' : 'Down';
  return el('section', { class: sectionClass, 'aria-labelledby': headingId }, [
    el('h2', { id: headingId, class: 'clues__heading' }, [title]),
    el('ol', { class: listClass }, items),
  ]);
}

function buildMain(state: UiState, slot: HTMLElement | null): HTMLElement {
  const mount = slot ?? el('div', { id: 'thesaurus-root' });
  mount.id = 'thesaurus-root';
  const side = el('div', { class: 'side' }, [mount, buildClueSection(state, 'across')]);
  const pane = el('div', { class: 'grid-pane' }, [buildGrid(state)]);
  return el('div', { class: 'main' }, [pane, side]);
}

/** License bodies stay in About. A play-window row sized to them collapses the grid. */
const ABOUT_ONLY_NOTICES = new Set(['LICENSE', 'LICENSE-DATA.md']);

function buildNotices(state: UiState): HTMLElement | null {
  const items = state.notices
    .filter((notice) => !ABOUT_ONLY_NOTICES.has(notice.name))
    .map((notice) => el('p', { class: 'notice', 'data-notice': notice.name }, [notice.text]));
  if (items.length === 0) return null;
  return el('div', { class: 'notices' }, items);
}

function buildInstall(state: UiState): HTMLElement {
  const root = el('div', { class: 'install' });
  const notices = state.notices.length > 0 ? state.notices : [{ name: 'install', text: '' }];
  for (const notice of notices) {
    root.append(
      el(
        'p',
        {
          class: 'install__notice',
          role: 'status',
          'aria-live': 'polite',
          'data-notice': notice.name,
        },
        [notice.text],
      ),
    );
  }
  return root;
}

function buildDialog(pending: Pending): HTMLElement {
  const copy =
    pending === 'newPuzzle'
      ? {
          title: 'New puzzle?',
          body: 'This puzzle has letters filled in. Start a new one?',
          accept: 'New puzzle',
        }
      : {
          title: 'Reveal puzzle?',
          body: 'Reveal every letter? This counts as help.',
          accept: 'Reveal puzzle',
        };
  const cancel = el('button', { type: 'button', class: 'confirm__cancel' }, ['Cancel']);
  const accept = el('button', { type: 'button', class: 'confirm__accept' }, [copy.accept]);
  cancel.addEventListener('click', () => closeConfirm());
  accept.addEventListener('click', () => acceptConfirm());
  return el(
    'div',
    {
      class: 'confirm',
      role: 'dialog',
      'aria-modal': 'true',
      'aria-labelledby': 'confirm-title',
      'aria-describedby': 'confirm-body',
      tabindex: '-1',
    },
    [
      el('h2', { id: 'confirm-title' }, [copy.title]),
      el('p', { id: 'confirm-body' }, [copy.body]),
      el('div', { class: 'confirm__actions' }, [cancel, accept]),
    ],
  );
}

function mountDialog(app: HTMLElement): void {
  if (confirm === null) return;
  const dialog = buildDialog(confirm);
  const backdrop = el('div', { class: 'confirm-backdrop' }, [dialog]);
  backdrop.addEventListener('mousedown', (event) => {
    if (event.target === backdrop) closeConfirm();
  });
  app.append(backdrop);
  releaseTrap = trapFocus(dialog);
}

function restoreFocus(previous: Element | null, slot: HTMLElement | null): void {
  if (
    previous instanceof HTMLElement &&
    slot !== null &&
    slot.contains(previous) &&
    previous.isConnected
  ) {
    previous.focus({ preventScroll: true });
    return;
  }
  appEl?.querySelector<HTMLElement>('[role="gridcell"][tabindex="0"]')?.focus({ preventScroll: true });
}

function clueScroll(): { across: number; downX: number; downY: number } {
  const down = appEl?.querySelector<HTMLElement>('.down .clues');
  return {
    across: appEl?.querySelector<HTMLElement>('.across')?.scrollTop ?? 0,
    downX: down?.scrollLeft ?? 0,
    downY: down?.scrollTop ?? 0,
  };
}

function applyClueScroll(saved: { across: number; downX: number; downY: number }): void {
  const across = appEl?.querySelector<HTMLElement>('.across');
  const down = appEl?.querySelector<HTMLElement>('.down .clues');
  if (across !== null && across !== undefined) across.scrollTop = saved.across;
  if (down !== null && down !== undefined) {
    down.scrollLeft = saved.downX;
    down.scrollTop = saved.downY;
  }
  const current = appEl?.querySelector<HTMLElement>('.clue[aria-current="true"]');
  if (!(current instanceof HTMLElement)) return;
  const scroller = current.closest('.across, .down .clues');
  if (!(scroller instanceof HTMLElement)) return;
  const item = current.closest('li') ?? current;
  const clueBox = item.getBoundingClientRect();
  const scrollBox = scroller.getBoundingClientRect();
  const onScreen =
    clueBox.bottom > scrollBox.top &&
    clueBox.top < scrollBox.bottom &&
    clueBox.right > scrollBox.left &&
    clueBox.left < scrollBox.right;
  if (!onScreen) current.scrollIntoView({ block: 'nearest', inline: 'nearest' });
}

function paint(): void {
  const app = appEl;
  const state = view;
  if (app === null || state === null) return;

  const previous = document.activeElement;
  const savedScroll = clueScroll();
  const slot = state.phase === 'installing' ? null : document.getElementById('thesaurus-root');
  slot?.remove();
  releaseTrap?.();
  releaseTrap = null;

  if (state.phase === 'installing') {
    app.replaceChildren(buildInstall(state));
  } else {
    const play = el('div', { class: 'play' }, [
      buildToolbar(state),
      buildMain(state, slot),
      buildClueSection(state, 'down'),
    ]);
    const notices = buildNotices(state);
    if (notices !== null) play.append(notices);
    app.replaceChildren(play);
  }
  app.dataset.phase = state.phase;

  if (confirm !== null) {
    mountDialog(app);
    return;
  }
  if (state.phase === 'playing' || state.phase === 'solved') {
    applyClueScroll(savedScroll);
    restoreFocus(previous, document.getElementById('thesaurus-root'));
    applyClueScroll(savedScroll);
  }
}

function requestNewPuzzle(): void {
  if (confirm !== null) return;
  if (view !== null && hasFilledLetter(view)) {
    confirm = 'newPuzzle';
    paint();
    return;
  }
  void send({ type: 'newPuzzle' });
}

function closeConfirm(): void {
  if (confirm === null) return;
  confirm = null;
  paint();
}

function acceptConfirm(): void {
  if (confirm === null) return;
  const pending = confirm;
  confirm = null;
  paint();
  const action: ActionDto = pending === 'newPuzzle' ? { type: 'newPuzzle' } : { type: 'revealPuzzle' };
  void send(action);
}

/** Menu Reveal Puzzle. Always asks, then dispatches revealPuzzle. Tests call this directly. */
export function handleMenuRevealPuzzle(): void {
  if (confirm !== null) return;
  confirm = 'revealPuzzle';
  paint();
}

function chooseClue(clue: Clue): void {
  if (view === null || view.phase === 'installing') return;
  const start = clueStart(view, clue);
  if (start === null) return;
  const flip = view.direction !== clue.direction;
  // Queue both before either result repaints. dispatch runs them in order.
  void send({ type: 'setCursor', row: start.row, col: start.col });
  if (flip) void send({ type: 'toggleDirection' });
}

function copyClue(clue: Clue): void {
  chooseClue(clue);
  const query = clue.text.trim().slice(0, QUERY_MAX);
  if (query.length === 0) return;
  void send({ type: 'thesaurusQuery', query });
}

function keymapFocus(): KeymapCtx['focus'] {
  const active = document.activeElement;
  if (!(active instanceof HTMLElement) || active === document.body) return 'grid';
  const slot = document.getElementById('thesaurus-root');
  if (slot?.contains(active)) {
    return active.matches('input, textarea, [contenteditable="true"]') ? 'search' : 'list';
  }
  if (active.closest('[role="grid"]')) return 'grid';
  return 'search';
}

function readHighlightedWord(): string | null {
  const root = document.getElementById('thesaurus-root');
  const selected = root?.querySelector<HTMLElement>('[aria-selected="true"]');
  const word = selected?.dataset.word?.trim() ?? '';
  return word === '' ? null : word;
}

function keymapCtx(confirmOpen: boolean): KeymapCtx {
  return {
    focus: keymapFocus(),
    thesaurusOpen: view?.thesaurus.open ?? false,
    confirmOpen,
    highlightedWord: readHighlightedWord(),
  };
}

function toKeyLike(event: KeyboardEvent): KeyLike {
  return {
    key: event.key,
    code: event.code,
    ctrlKey: event.ctrlKey,
    metaKey: event.metaKey,
    shiftKey: event.shiftKey,
    altKey: event.altKey,
    isComposing: event.isComposing,
    repeat: event.repeat,
  };
}

function onConfirmKey(event: KeyboardEvent): void {
  if (isDialogCancelKey(toKeyLike(event), keymapCtx(true))) {
    event.preventDefault();
    event.stopPropagation();
    closeConfirm();
    return;
  }
  if (event.key === 'Tab') return;
  const dialog = appEl?.querySelector('[role="dialog"]');
  const inside = event.target instanceof Node && dialog?.contains(event.target) === true;
  if (!inside) {
    event.preventDefault();
    event.stopPropagation();
  }
}

function onKeyDown(event: KeyboardEvent): void {
  if (confirm !== null) {
    onConfirmKey(event);
    return;
  }
  if (view === null || view.phase === 'installing') return;
  const action = keyToAction(toKeyLike(event), keymapCtx(false));
  if (action === null) return;
  event.preventDefault();
  if (action.type === 'newPuzzle') {
    requestNewPuzzle();
    return;
  }
  void send(action);
}

function attachMenuListener(): void {
  if (!tauriInternals()) return;
  void listen('menu-reveal-puzzle', () => {
    handleMenuRevealPuzzle();
  });
}

/** Owns `#app`. Does not replace the document or fill the thesaurus. */
export function mountRender(): void {
  if (mounted) return;
  mounted = true;
  appEl = appRoot();
  window.addEventListener('keydown', onKeyDown);
  ipc.subscribe((state) => {
    view = state;
    clockBaseMs = state.elapsedMs;
    clockBaseAt = Date.now();
    paint();
  });
  window.setInterval(tickClock, 250);
  attachMenuListener();
}
