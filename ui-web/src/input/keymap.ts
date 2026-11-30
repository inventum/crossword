import type { ActionDto } from '../types';

/**
 * Pure key map (SPEC.md §9.2, D-8, D-16).
 * Esc closes the thesaurus, or cancels a confirm while that dialog is open.
 * Quit stays on the native menu. Reveal puzzle is not a key. Ctrl+R is unbound.
 */
export interface KeyLike {
  key: string;
  /** Physical key. Used when Alt rewrites `key` (⌘⌥L on a US keyboard). */
  code?: string;
  ctrlKey: boolean;
  metaKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
  isComposing: boolean;
  repeat: boolean;
}

/** Grid keys are off while the search field has focus. */
export type KeyFocus = 'grid' | 'list' | 'search';

export interface KeymapCtx {
  focus: KeyFocus;
  thesaurusOpen: boolean;
  /** True while a confirm dialog is open. The dialog consumes Esc. */
  confirmOpen: boolean;
  /** Highlighted thesaurus row. Enter in the list picks this word. */
  highlightedWord: string | null;
}

/** Actions that may auto-repeat while a key is held. */
const REPEATABLE: ReadonlySet<ActionDto['type']> = new Set<ActionDto['type']>([
  'typeLetter',
  'backspace',
  'delete',
  'navigate',
]);

function isLetter(key: string): boolean {
  return /^[a-zA-Z]$/.test(key);
}

/** Letter for a meta shortcut. `code` covers Alt rewriting `key`. */
function shortcutLetter(k: KeyLike): string {
  if (isLetter(k.key)) {
    return k.key.toLowerCase();
  }
  if (k.code !== undefined && /^Key[A-Z]$/.test(k.code)) {
    return k.code.slice(3).toLowerCase();
  }
  return '';
}

function bareEscape(k: KeyLike): boolean {
  return k.key === 'Escape' && !k.ctrlKey && !k.metaKey && !k.altKey && !k.isComposing;
}

/** Maps a key to an action. Returns null when the key is unbound. */
export function keyToAction(k: KeyLike, ctx: KeymapCtx): ActionDto | null {
  const action = resolve(k, ctx);
  if (action === null) {
    return null;
  }
  if (k.repeat && !REPEATABLE.has(action.type)) {
    return null;
  }
  return action;
}

/**
 * True when Esc cancels the confirm dialog. The caller closes the dialog.
 * `keyToAction` returns null in this case.
 */
export function isDialogCancelKey(k: KeyLike, ctx: KeymapCtx): boolean {
  return ctx.confirmOpen && bareEscape(k) && !k.repeat;
}

/**
 * Up or down in the thesaurus list moves the highlight. That motion stays in
 * the panel, so it is not an ActionDto.
 */
export function listHighlightDelta(k: KeyLike, ctx: KeymapCtx): -1 | 1 | null {
  if (k.isComposing || ctx.confirmOpen || ctx.focus !== 'list' || !ctx.thesaurusOpen) {
    return null;
  }
  if (k.ctrlKey || k.metaKey || k.altKey || k.shiftKey) {
    return null;
  }
  if (k.key === 'ArrowUp') {
    return -1;
  }
  if (k.key === 'ArrowDown') {
    return 1;
  }
  return null;
}

/** Esc closes an open thesaurus. A confirm consumes Esc before this runs. */
export function escapeAction(ctx: KeymapCtx): ActionDto | null {
  if (ctx.confirmOpen || !ctx.thesaurusOpen) {
    return null;
  }
  return { type: 'thesaurusClose' };
}

function resolve(k: KeyLike, ctx: KeymapCtx): ActionDto | null {
  if (k.isComposing || ctx.confirmOpen) {
    return null;
  }
  if (k.key === 'Escape') {
    return k.ctrlKey || k.metaKey || k.altKey ? null : escapeAction(ctx);
  }
  if (k.metaKey || k.ctrlKey) {
    return metaShortcut(k);
  }
  if (k.altKey) {
    return null;
  }
  switch (ctx.focus) {
    case 'grid':
      return gridKey(k);
    case 'list':
      return listKey(k, ctx);
    case 'search':
      return null;
  }
}

/** Meta shortcuts only. Ctrl is not an alias. Meta+Q and reveal-puzzle are unbound. */
function metaShortcut(k: KeyLike): ActionDto | null {
  if (!k.metaKey || k.ctrlKey) {
    return null;
  }
  const key = shortcutLetter(k);
  if (key === 'l' && k.shiftKey && !k.altKey) {
    return { type: 'checkWord' };
  }
  if (key === 'l' && k.altKey && !k.shiftKey) {
    return { type: 'checkPuzzle' };
  }
  if (key === 'l' && !k.shiftKey && !k.altKey) {
    return { type: 'checkLetter' };
  }
  if (key === 'e' && k.shiftKey && !k.altKey) {
    return { type: 'revealWord' };
  }
  if (key === 'e' && !k.shiftKey && !k.altKey) {
    return { type: 'revealLetter' };
  }
  if (key === 'n' && !k.shiftKey && !k.altKey) {
    return { type: 'newPuzzle' };
  }
  return null;
}

function gridKey(k: KeyLike): ActionDto | null {
  if (isLetter(k.key)) {
    return { type: 'typeLetter', letter: k.key.toLowerCase() };
  }
  switch (k.key) {
    case 'ArrowLeft':
      return { type: 'navigate', dir: 'left' };
    case 'ArrowRight':
      return { type: 'navigate', dir: 'right' };
    case 'ArrowUp':
      return { type: 'navigate', dir: 'up' };
    case 'ArrowDown':
      return { type: 'navigate', dir: 'down' };
    case 'Tab':
      // Next and previous entry wrap in clue order. The reducer wraps.
      return k.shiftKey ? { type: 'prevEntry' } : { type: 'nextEntry' };
    case ' ':
      return k.shiftKey ? null : { type: 'toggleDirection' };
    case 'Backspace':
      return { type: 'backspace' };
    case 'Delete':
      return { type: 'delete' };
    case 'Enter':
    case 'NumpadEnter':
      return { type: 'thesaurusOpen' };
    default:
      return null;
  }
}

function listKey(k: KeyLike, ctx: KeymapCtx): ActionDto | null {
  if ((k.key !== 'Enter' && k.key !== 'NumpadEnter') || !ctx.thesaurusOpen) {
    return null;
  }
  const word = ctx.highlightedWord;
  if (word === null || word === '') {
    return null;
  }
  return { type: 'thesaurusPick', word };
}
