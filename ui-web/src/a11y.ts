// Focus trap for modal dialogs, and accessible names for grid cells.
// Row and column numbers passed to cellLabel are 1-based.

import type { Direction, Mark } from './types';

const FOCUSABLE_SELECTOR = [
  'a[href]',
  'button:not([disabled])',
  'input:not([disabled]):not([type="hidden"])',
  'select:not([disabled])',
  'textarea:not([disabled])',
  '[tabindex]:not([tabindex="-1"])',
].join(',');

const MARK_NAME: Record<Mark, string> = {
  none: 'unchecked',
  wrong: 'incorrect',
  correct: 'correct',
  revealed: 'revealed',
};

let trapped: HTMLElement | null = null;
let listening = false;

/**
 * Index to focus for a Tab press. Wraps at both ends.
 * Returns -1 when there is nothing to focus.
 */
export function nextTabIndex(count: number, active: number, shift: boolean): number {
  if (count <= 0) return -1;
  if (active < 0 || active >= count) return shift ? count - 1 : 0;
  if (shift) return active === 0 ? count - 1 : active - 1;
  return active === count - 1 ? 0 : active + 1;
}

/** Accessible name for one square. Blocks are "Black square". */
export function cellLabel(
  row: number,
  column: number,
  block: boolean,
  letter: string | null,
  mark: Mark,
  clue: { number: number; direction: Direction } | null,
): string {
  if (block) return 'Black square';
  const parts = [`Row ${row}, column ${column}`];
  if (clue !== null) parts.push(`${clue.number} ${clue.direction}`);
  const shown = letter === null || letter === '' ? null : letter;
  parts.push(shown === null ? 'empty' : `letter ${shown}`);
  parts.push(MARK_NAME[mark]);
  return parts.join(', ');
}

function isShown(node: HTMLElement): boolean {
  return node.closest('[hidden]') === null && !node.hasAttribute('disabled');
}

function focusables(root: HTMLElement): HTMLElement[] {
  return [...root.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)].filter(isShown);
}

function onTab(event: KeyboardEvent): void {
  const root = trapped;
  if (root === null || !root.isConnected) return;
  if (event.key !== 'Tab' || event.altKey || event.ctrlKey || event.metaKey || event.isComposing) {
    return;
  }
  const items = focusables(root);
  event.preventDefault();
  event.stopPropagation();
  if (items.length === 0) {
    root.focus();
    return;
  }
  const active = items.indexOf(document.activeElement as HTMLElement);
  const next = nextTabIndex(items.length, active, event.shiftKey);
  items[next]?.focus();
}

/**
 * Keeps Tab inside `root` while the returned function has not been called.
 * Moves focus into `root` when it is currently outside.
 */
export function trapFocus(root: HTMLElement): () => void {
  trapped = root;
  if (!listening) {
    listening = true;
    window.addEventListener('keydown', onTab, true);
  }
  if (!root.contains(document.activeElement)) {
    const first = focusables(root)[0];
    (first ?? root).focus();
  }
  return () => {
    if (trapped === root) trapped = null;
  };
}
