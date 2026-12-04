import { describe, expect, it } from 'vitest';
import {
  escapeAction,
  isDialogCancelKey,
  keyToAction,
  listHighlightDelta,
  type KeyLike,
  type KeymapCtx,
} from './keymap';

function key(k: string, mods: Partial<Omit<KeyLike, 'key'>> = {}): KeyLike {
  return {
    key: k,
    ctrlKey: false,
    metaKey: false,
    shiftKey: false,
    altKey: false,
    isComposing: false,
    repeat: false,
    ...mods,
  };
}

function ctx(extra: Partial<KeymapCtx> = {}): KeymapCtx {
  return {
    focus: 'grid',
    thesaurusOpen: false,
    confirmOpen: false,
    highlightedWord: null,
    ...extra,
  };
}

const LETTERS = 'abcdefghijklmnopqrstuvwxyz'.split('');
const FOCI = ['grid', 'list', 'search'] as const;

describe('keyToAction: grid (SPEC.md §9.2)', () => {
  const c = ctx();

  it('maps a-z and A-Z to typeLetter as a lowercase letter', () => {
    for (const letter of LETTERS) {
      expect(keyToAction(key(letter), c)).toEqual({ type: 'typeLetter', letter });
      expect(keyToAction(key(letter.toUpperCase(), { shiftKey: true }), c)).toEqual({
        type: 'typeLetter',
        letter,
      });
    }
  });

  it('maps arrows to navigate', () => {
    expect(keyToAction(key('ArrowLeft'), c)).toEqual({ type: 'navigate', dir: 'left' });
    expect(keyToAction(key('ArrowRight'), c)).toEqual({ type: 'navigate', dir: 'right' });
    expect(keyToAction(key('ArrowUp'), c)).toEqual({ type: 'navigate', dir: 'up' });
    expect(keyToAction(key('ArrowDown'), c)).toEqual({ type: 'navigate', dir: 'down' });
    expect(keyToAction(key('ArrowLeft', { shiftKey: true }), c)).toEqual({
      type: 'navigate',
      dir: 'left',
    });
  });

  it('maps Tab and Shift+Tab to the wrapping entry actions', () => {
    expect(keyToAction(key('Tab'), c)).toEqual({ type: 'nextEntry' });
    expect(keyToAction(key('Tab', { shiftKey: true }), c)).toEqual({ type: 'prevEntry' });
  });

  it('maps Space, Backspace, and Delete', () => {
    expect(keyToAction(key(' '), c)).toEqual({ type: 'toggleDirection' });
    expect(keyToAction(key(' ', { shiftKey: true }), c)).toBeNull();
    expect(keyToAction(key('Backspace'), c)).toEqual({ type: 'backspace' });
    expect(keyToAction(key('Delete'), c)).toEqual({ type: 'delete' });
  });

  it('maps Enter to thesaurusOpen', () => {
    expect(keyToAction(key('Enter'), c)).toEqual({ type: 'thesaurusOpen' });
    expect(keyToAction(key('NumpadEnter'), c)).toEqual({ type: 'thesaurusOpen' });
  });

  it('leaves digits, punctuation, and setCursor unbound', () => {
    for (const k of ['1', '0', '.', '/', '?', 'F1', 'Home']) {
      expect(keyToAction(key(k), c)).toBeNull();
    }
    for (const k of ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'a', 'Tab', 'Enter']) {
      expect(keyToAction(key(k), c)?.type).not.toBe('setCursor');
    }
  });
});

describe('keyToAction: thesaurus list', () => {
  const c = ctx({ focus: 'list', thesaurusOpen: true, highlightedWord: 'Glad' });

  it('Enter picks the highlighted word unchanged', () => {
    expect(keyToAction(key('Enter'), c)).toEqual({ type: 'thesaurusPick', word: 'Glad' });
    expect(keyToAction(key('NumpadEnter'), c)).toEqual({ type: 'thesaurusPick', word: 'Glad' });
  });

  it('Enter does nothing when no row is highlighted or the panel is closed', () => {
    expect(keyToAction(key('Enter'), ctx({ focus: 'list', thesaurusOpen: true }))).toBeNull();
    expect(
      keyToAction(key('Enter'), ctx({ focus: 'list', thesaurusOpen: true, highlightedWord: '' })),
    ).toBeNull();
    expect(
      keyToAction(key('Enter'), ctx({ focus: 'list', thesaurusOpen: false, highlightedWord: 'Glad' })),
    ).toBeNull();
  });

  it('Up and Down move the highlight and do not navigate', () => {
    expect(listHighlightDelta(key('ArrowUp'), c)).toBe(-1);
    expect(listHighlightDelta(key('ArrowDown'), c)).toBe(1);
    expect(listHighlightDelta(key('ArrowDown', { repeat: true }), c)).toBe(1);
    expect(keyToAction(key('ArrowUp'), c)).toBeNull();
    expect(keyToAction(key('ArrowDown'), c)).toBeNull();
    expect(keyToAction(key('ArrowLeft'), c)).toBeNull();
    expect(listHighlightDelta(key('ArrowLeft'), c)).toBeNull();
  });

  it('does not move the highlight from the grid or while the panel is closed', () => {
    expect(listHighlightDelta(key('ArrowUp'), ctx())).toBeNull();
    expect(
      listHighlightDelta(key('ArrowDown'), ctx({ focus: 'list', thesaurusOpen: false })),
    ).toBeNull();
  });
});

describe('keyToAction: search field', () => {
  const c = ctx({ focus: 'search', thesaurusOpen: true });

  it('disables grid keys', () => {
    for (const k of ['a', 'A', 'ArrowLeft', 'Tab', ' ', 'Backspace', 'Delete', 'Enter']) {
      expect(keyToAction(key(k), c)).toBeNull();
    }
    expect(keyToAction(key('Tab', { shiftKey: true }), c)).toBeNull();
  });

  it('still closes the thesaurus on Esc', () => {
    expect(keyToAction(key('Escape'), c)).toEqual({ type: 'thesaurusClose' });
  });
});

describe('keyToAction: Esc (D-8, D-16)', () => {
  it('closes the thesaurus and does nothing when it is already closed', () => {
    expect(keyToAction(key('Escape'), ctx({ thesaurusOpen: true }))).toEqual({
      type: 'thesaurusClose',
    });
    expect(keyToAction(key('Escape', { shiftKey: true }), ctx({ thesaurusOpen: true }))).toEqual({
      type: 'thesaurusClose',
    });
    expect(escapeAction(ctx({ thesaurusOpen: true }))).toEqual({ type: 'thesaurusClose' });
    expect(keyToAction(key('Escape'), ctx())).toBeNull();
    expect(escapeAction(ctx())).toBeNull();
  });

  it('never quits', () => {
    expect(keyToAction(key('q', { metaKey: true }), ctx())).toBeNull();
    expect(keyToAction(key('Q', { metaKey: true, shiftKey: true }), ctx({ thesaurusOpen: true }))).toBeNull();
    expect(keyToAction(key('Escape'), ctx())).toBeNull();
  });

  it('lets the confirm dialog consume Esc without closing the thesaurus', () => {
    const open = ctx({ confirmOpen: true, thesaurusOpen: true });
    expect(keyToAction(key('Escape'), open)).toBeNull();
    expect(isDialogCancelKey(key('Escape'), open)).toBe(true);
    expect(escapeAction(open)).toBeNull();
    expect(isDialogCancelKey(key('Escape'), ctx({ thesaurusOpen: true }))).toBe(false);
    expect(isDialogCancelKey(key('Escape', { metaKey: true }), open)).toBe(false);
    expect(isDialogCancelKey(key('Escape', { repeat: true }), open)).toBe(false);
    expect(keyToAction(key('a'), open)).toBeNull();
    expect(keyToAction(key('n', { metaKey: true }), open)).toBeNull();
  });

  it('ignores chorded Esc', () => {
    expect(keyToAction(key('Escape', { metaKey: true }), ctx({ thesaurusOpen: true }))).toBeNull();
    expect(keyToAction(key('Escape', { ctrlKey: true }), ctx({ thesaurusOpen: true }))).toBeNull();
    expect(keyToAction(key('Escape', { altKey: true }), ctx({ thesaurusOpen: true }))).toBeNull();
  });
});

describe('keyToAction: meta shortcuts (Q12, D-16)', () => {
  it('maps Meta+L, Meta+Shift+L, and Meta+Alt+L using metaKey', () => {
    for (const focus of FOCI) {
      const c = ctx({ focus, thesaurusOpen: true, highlightedWord: 'Glad' });
      expect(keyToAction(key('l', { metaKey: true }), c)).toEqual({ type: 'checkLetter' });
      expect(keyToAction(key('L', { metaKey: true, shiftKey: true }), c)).toEqual({
        type: 'checkWord',
      });
      expect(keyToAction(key('l', { metaKey: true, altKey: true }), c)).toEqual({
        type: 'checkPuzzle',
      });
    }
  });

  it('maps Meta+Alt+L when Alt rewrites the key character', () => {
    expect(
      keyToAction(key('¬', { code: 'KeyL', metaKey: true, altKey: true }), ctx()),
    ).toEqual({ type: 'checkPuzzle' });
  });

  it('maps Meta+E, Meta+Shift+E, and Meta+N', () => {
    const c = ctx();
    expect(keyToAction(key('e', { metaKey: true }), c)).toEqual({ type: 'revealLetter' });
    expect(keyToAction(key('E', { metaKey: true, shiftKey: true }), c)).toEqual({
      type: 'revealWord',
    });
    expect(keyToAction(key('n', { metaKey: true }), c)).toEqual({ type: 'newPuzzle' });
    expect(keyToAction(key('N', { metaKey: true }), c)).toEqual({ type: 'newPuzzle' });
  });

  it('does not bind Ctrl, Meta+Q, or reveal-puzzle', () => {
    const c = ctx();
    expect(keyToAction(key('l', { ctrlKey: true }), c)).toBeNull();
    expect(keyToAction(key('e', { ctrlKey: true, shiftKey: true }), c)).toBeNull();
    expect(keyToAction(key('n', { ctrlKey: true }), c)).toBeNull();
    expect(keyToAction(key('r', { ctrlKey: true }), c)).toBeNull();
    expect(keyToAction(key('R', { ctrlKey: true, shiftKey: true }), c)).toBeNull();
    expect(keyToAction(key('r', { metaKey: true }), c)).toBeNull();
    expect(keyToAction(key('l', { metaKey: true, ctrlKey: true }), c)).toBeNull();
    expect(keyToAction(key('l', { metaKey: true, shiftKey: true, altKey: true }), c)).toBeNull();
    expect(keyToAction(key('e', { metaKey: true, altKey: true }), c)).toBeNull();
    expect(keyToAction(key('e', { metaKey: true, shiftKey: true, altKey: true }), c)).toBeNull();
    expect(keyToAction(key('n', { metaKey: true, shiftKey: true }), c)).toBeNull();
    expect(keyToAction(key('q', { metaKey: true }), c)).toBeNull();

    const keys = ['l', 'L', 'e', 'E', 'n', 'N', 'q', 'Q', 'r', 'R', 'Enter', 'Escape', 'a'];
    const mods: Partial<KeyLike>[] = [
      {},
      { metaKey: true },
      { metaKey: true, shiftKey: true },
      { metaKey: true, altKey: true },
      { metaKey: true, shiftKey: true, altKey: true },
      { ctrlKey: true },
      { ctrlKey: true, shiftKey: true },
      { metaKey: true, ctrlKey: true },
    ];
    for (const focus of FOCI) {
      for (const name of keys) {
        for (const mod of mods) {
          expect(keyToAction(key(name, mod), ctx({ focus, thesaurusOpen: true }))?.type).not.toBe(
            'revealPuzzle',
          );
        }
      }
    }
  });
});

describe('keyToAction: composing and repeat', () => {
  const c = ctx({ thesaurusOpen: true });

  it('ignores composing keys', () => {
    expect(keyToAction(key('a', { isComposing: true }), c)).toBeNull();
    expect(keyToAction(key('Escape', { isComposing: true }), c)).toBeNull();
    expect(keyToAction(key('l', { metaKey: true, isComposing: true }), c)).toBeNull();
  });

  it('repeats typing, delete, and arrows, and swallows one-shot keys', () => {
    expect(keyToAction(key('a', { repeat: true }), c)).toEqual({ type: 'typeLetter', letter: 'a' });
    expect(keyToAction(key('Backspace', { repeat: true }), c)).toEqual({ type: 'backspace' });
    expect(keyToAction(key('Delete', { repeat: true }), c)).toEqual({ type: 'delete' });
    expect(keyToAction(key('ArrowRight', { repeat: true }), c)).toEqual({
      type: 'navigate',
      dir: 'right',
    });
    expect(keyToAction(key('Tab', { repeat: true }), c)).toBeNull();
    expect(keyToAction(key(' ', { repeat: true }), c)).toBeNull();
    expect(keyToAction(key('Enter', { repeat: true }), c)).toBeNull();
    expect(keyToAction(key('Escape', { repeat: true }), c)).toBeNull();
    expect(keyToAction(key('l', { metaKey: true, repeat: true }), c)).toBeNull();
    expect(keyToAction(key('n', { metaKey: true, repeat: true }), c)).toBeNull();
    expect(
      keyToAction(key('Enter', { repeat: true }), ctx({ focus: 'list', thesaurusOpen: true, highlightedWord: 'Glad' })),
    ).toBeNull();
  });
});
