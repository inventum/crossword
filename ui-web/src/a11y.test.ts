import { afterEach, describe, expect, it } from 'vitest';
import { cellLabel, nextTabIndex, trapFocus } from './a11y';

afterEach(() => {
  document.body.innerHTML = '';
});

function tab(shift: boolean): void {
  window.dispatchEvent(
    new KeyboardEvent('keydown', {
      key: 'Tab',
      shiftKey: shift,
      bubbles: true,
      cancelable: true,
    }),
  );
}

function dialog(): HTMLElement {
  const root = document.createElement('div');
  root.setAttribute('role', 'dialog');
  root.tabIndex = -1;
  for (const label of ['One', 'Two', 'Three']) {
    const button = document.createElement('button');
    button.type = 'button';
    button.textContent = label;
    root.append(button);
  }
  document.body.append(root);
  return root;
}

describe('nextTabIndex', () => {
  it('wraps forward and backward', () => {
    expect(nextTabIndex(3, 0, false)).toBe(1);
    expect(nextTabIndex(3, 2, false)).toBe(0);
    expect(nextTabIndex(3, 0, true)).toBe(2);
    expect(nextTabIndex(3, 2, true)).toBe(1);
    expect(nextTabIndex(0, 0, false)).toBe(-1);
    expect(nextTabIndex(3, -1, false)).toBe(0);
    expect(nextTabIndex(3, -1, true)).toBe(2);
  });
});

describe('cellLabel', () => {
  it('names an open square the way the spec describes', () => {
    expect(cellLabel(1, 2, false, 'B', 'none', { number: 1, direction: 'down' })).toBe(
      'Row 1, column 2, 1 down, letter B, unchecked',
    );
  });

  it('names blocks and marks with words', () => {
    expect(cellLabel(1, 1, true, 'A', 'wrong', { number: 1, direction: 'across' })).toBe(
      'Black square',
    );
    expect(cellLabel(2, 2, false, null, 'wrong', { number: 1, direction: 'down' })).toBe(
      'Row 2, column 2, 1 down, empty, incorrect',
    );
    expect(cellLabel(1, 1, false, 'C', 'correct', null)).toBe(
      'Row 1, column 1, letter C, correct',
    );
    expect(cellLabel(3, 1, false, 'D', 'revealed', { number: 4, direction: 'across' })).toBe(
      'Row 3, column 1, 4 across, letter D, revealed',
    );
  });
});

describe('trapFocus', () => {
  it('pulls focus inside and wraps Tab', () => {
    const outside = document.createElement('button');
    outside.type = 'button';
    outside.textContent = 'Outside';
    document.body.append(outside);
    outside.focus();

    const root = dialog();
    const hidden = document.createElement('button');
    hidden.type = 'button';
    hidden.hidden = true;
    hidden.textContent = 'Skip';
    root.insertBefore(hidden, root.firstChild);

    const release = trapFocus(root);
    const buttons = [...root.querySelectorAll('button')].filter((button) => !button.hidden);
    expect(document.activeElement).toBe(buttons[0]);

    tab(false);
    expect(document.activeElement).toBe(buttons[1]);
    tab(false);
    expect(document.activeElement).toBe(buttons[2]);
    tab(false);
    expect(document.activeElement).toBe(buttons[0]);
    tab(true);
    expect(document.activeElement).toBe(buttons[2]);

    release();
    const stay = document.activeElement;
    tab(false);
    expect(document.activeElement).toBe(stay);
  });
});
