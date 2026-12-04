import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import * as ipc from '../ipc';
import { publish } from '../ipc';
import type { Cell, UiState } from '../types';
import { handleMenuRevealPuzzle, mountRender } from './index';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(async () => () => undefined),
}));

const dispatchSpy = vi.spyOn(ipc, 'dispatch');

function openCells(rows: number, cols: number): Cell[] {
  return Array.from({ length: rows * cols }, (_, index) => ({
    letter: null,
    mark: 'none' as const,
    number: index === 0 ? 1 : null,
    block: false,
  }));
}

function state(partial: Partial<UiState> = {}): UiState {
  const rows = partial.rows ?? 10;
  const cols = partial.cols ?? 10;
  return {
    phase: 'playing',
    seed: 1,
    puzzleId: 'seed-1',
    rows,
    cols,
    cursor: { row: 0, col: 0 },
    direction: 'across',
    helped: false,
    autoAdvance: true,
    elapsedMs: 0,
    cells: openCells(rows, cols),
    clues: [
      { direction: 'across', number: 1, text: 'First across' },
      { direction: 'down', number: 1, text: 'First down' },
    ],
    thesaurus: {
      open: false,
      query: '',
      status: null,
      entryLabel: '',
      length: null,
      pattern: '',
      results: null,
    },
    notices: [],
    ...partial,
  };
}

function installing(text: string): UiState {
  return state({
    phase: 'installing',
    seed: 0,
    puzzleId: '',
    rows: 0,
    cols: 0,
    elapsedMs: 0,
    cells: [],
    clues: [],
    notices: [{ name: 'install', text }],
  });
}

function press(key: string, mods: Partial<KeyboardEventInit> = {}): void {
  window.dispatchEvent(
    new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...mods }),
  );
}

function clickLabel(label: string): void {
  const button = document.querySelector<HTMLButtonElement>(`button[aria-label="${label}"]`);
  if (button === null) throw new Error(`missing ${label}`);
  button.click();
}

function clickNamed(text: string, root: ParentNode = document): void {
  const button = [...root.querySelectorAll('button')].find((node) => node.textContent?.trim() === text);
  if (button === undefined) throw new Error(`missing ${text}`);
  button.click();
}

describe('mountRender', () => {
  beforeAll(() => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date('2026-01-01T00:00:00.000Z'));
    document.body.innerHTML = '<div id="app"></div><div id="sibling">stay</div>';
    mountRender();
  });

  beforeEach(() => {
    press('Escape');
    publish(state());
    document.getElementById('thesaurus-root')?.replaceChildren();
    dispatchSpy.mockClear();
  });

  afterAll(() => {
    vi.clearAllTimers();
    vi.useRealTimers();
  });

  it('renders phase installing as the notice and no grid', () => {
    publish(installing('Downloading word list…'));
    const app = document.getElementById('app');
    expect(app?.textContent?.trim()).toBe('Downloading word list…');
    expect(app?.querySelector('[role="status"]')?.getAttribute('aria-live')).toBe('polite');
    expect(document.querySelector('[role="grid"]')).toBeNull();
    expect(document.querySelector('.toolbar')).toBeNull();
    expect(document.getElementById('thesaurus-root')).toBeNull();
    expect(document.getElementById('sibling')?.textContent).toBe('stay');
    vi.advanceTimersByTime(2000);
    expect(invoke).not.toHaveBeenCalled();
    expect(listen).not.toHaveBeenCalled();
  });

  it('keeps license text out of the play window', () => {
    publish(
      state({
        notices: [
          { name: 'LICENSE', text: 'MIT License Copyright (c) 2021 Crossword-Nexus' },
          { name: 'LICENSE-DATA.md', text: 'Data license for v2' },
          { name: 'progress', text: 'saved progress did not match this puzzle' },
        ],
      }),
    );
    const app = document.getElementById('app');
    expect(app?.textContent).not.toContain('Crossword-Nexus');
    expect(app?.textContent).not.toContain('Data license');
    expect(document.querySelector('.notice')?.getAttribute('data-notice')).toBe('progress');
    expect(document.querySelector('.notice')?.textContent).toBe(
      'saved progress did not match this puzzle',
    );
    expect(document.querySelector('[role="grid"]')).not.toBeNull();
    expect(document.querySelector('.play > .down')).not.toBeNull();
  });

  it('builds the play window from UiState', () => {
    const app = document.getElementById('app');
    expect(document.querySelector('.toolbar__seed')?.textContent).toBe('seed-1');
    expect(document.querySelector('.toolbar__size')?.textContent).toBe('10×10');
    expect(document.querySelector('.toolbar__time')?.textContent).toBe('0:00');
    expect(document.querySelector('.toolbar')?.textContent).toContain('Check');
    expect(document.querySelector('.toolbar')?.textContent).toContain('Reveal');
    expect(document.querySelector('.toolbar')?.textContent).toContain('New puzzle');

    const grid = document.querySelector<HTMLElement>('[role="grid"]');
    expect(grid).not.toBeNull();
    expect(grid?.style.aspectRatio.replace(/\s/g, '')).toBe('10/10');
    expect(grid?.querySelectorAll('[role="gridcell"]')).toHaveLength(100);
    expect(grid?.querySelectorAll('[tabindex="0"]')).toHaveLength(1);
    expect(grid?.querySelector('[aria-selected="true"]')?.getAttribute('aria-label')).toBe(
      'Row 1, column 1, 1 across, empty, unchecked',
    );

    const side = document.querySelector('.side');
    const slot = document.getElementById('thesaurus-root');
    expect(slot?.childNodes).toHaveLength(0);
    expect(slot?.querySelector('input, button, h2')).toBeNull();
    expect(side?.firstElementChild).toBe(slot);
    expect(slot?.nextElementSibling?.classList.contains('across')).toBe(true);
    expect(document.querySelector('.side .down')).toBeNull();
    expect(document.querySelector('.play > .down')).not.toBeNull();
    expect(document.querySelector('.across ol')?.classList.contains('clues--stack')).toBe(true);
    expect(document.querySelector('.down ol')?.classList.contains('clues--wrap')).toBe(true);
    expect(document.querySelector('.across ol button')).toBeInstanceOf(HTMLButtonElement);
    expect(document.querySelector('.down ol button')).toBeInstanceOf(HTMLButtonElement);
    expect(document.querySelector('.across button[aria-current="true"]')?.textContent).toContain(
      'First across',
    );
    expect(document.querySelector('.down button')?.hasAttribute('aria-current')).toBe(false);

    expect(document.querySelector('.titlebar, .lights, h1')).toBeNull();
    expect(app?.querySelector('input')).toBeNull();
    expect(document.documentElement.style.width).toBe('');
    expect(document.body.style.width).toBe('');
    expect(document.getElementById('sibling')?.textContent).toBe('stay');
  });

  it('uses the puzzle id, size, and direction from the payload', () => {
    publish(state({ seed: 2, puzzleId: 'seed-2', rows: 15, cols: 15, direction: 'down' }));
    expect(document.querySelector('.toolbar__seed')?.textContent).toBe('seed-2');
    expect(document.querySelector('.toolbar__size')?.textContent).toBe('15×15');
    expect(document.querySelector<HTMLElement>('[role="grid"]')?.style.aspectRatio.replace(/\s/g, '')).toBe(
      '15/15',
    );
    expect(document.querySelector('.down button')?.getAttribute('aria-current')).toBe('true');
    expect(document.querySelector('.across button')?.hasAttribute('aria-current')).toBe(false);

    publish(state({ puzzleId: '', seed: 4, rows: 8, cols: 10 }));
    expect(document.querySelector('.toolbar__seed')?.textContent).toBe('seed-4');
    expect(document.querySelector('.toolbar__size')?.textContent).toBe('8×10');
    expect(document.querySelector<HTMLElement>('[role="grid"]')?.style.aspectRatio.replace(/\s/g, '')).toBe(
      '10/8',
    );
  });

  it('labels the spec square and does not show marks by color alone', () => {
    publish(
      state({
        rows: 2,
        cols: 2,
        direction: 'down',
        cursor: { row: 0, col: 1 },
        cells: [
          { letter: null, mark: 'none', number: null, block: true },
          { letter: 'B', mark: 'none', number: 1, block: false },
          { letter: null, mark: 'none', number: null, block: true },
          { letter: null, mark: 'wrong', number: null, block: false },
        ],
        clues: [{ direction: 'down', number: 1, text: 'Second column' }],
      }),
    );
    const cells = [...document.querySelectorAll('[role="gridcell"]')];
    expect(cells[0]?.getAttribute('aria-label')).toBe('Black square');
    expect(cells[1]?.getAttribute('aria-label')).toBe(
      'Row 1, column 2, 1 down, letter B, unchecked',
    );
    expect(cells[3]?.getAttribute('aria-label')).toContain('incorrect');
    expect(cells[3]?.querySelector('.cell__glyph')?.textContent).toBe('✗');
    expect(document.querySelector('[role="status"]')?.textContent).toContain('incorrect');
    expect(document.querySelector('[role="status"]')?.getAttribute('aria-live')).toBe('polite');

    publish(
      state({
        cells: openCells(10, 10).map((cell, index) => {
          if (index === 1) return { ...cell, letter: 'B', mark: 'correct' as const };
          if (index === 2) return { ...cell, letter: 'C', mark: 'revealed' as const };
          return cell;
        }),
      }),
    );
    const again = [...document.querySelectorAll('[role="gridcell"]')];
    expect(again[1]?.querySelector('.cell__glyph')?.textContent).toBe('✓');
    expect(again[1]?.getAttribute('aria-label')).toContain('correct');
    expect(again[2]?.querySelector('.cell__glyph')?.textContent).toBe('◆');
    expect(again[2]?.getAttribute('aria-label')).toContain('revealed');
  });

  it('formats 724000 as 12:04 and adds time only while playing', () => {
    publish(state({ phase: 'solved', elapsedMs: 724000 }));
    expect(document.querySelector('.toolbar__time')?.textContent).toBe('12:04');
    expect(document.querySelector('.toolbar__status')?.textContent).toBe('Solved');
    vi.advanceTimersByTime(5000);
    expect(document.querySelector('.toolbar__time')?.textContent).toBe('12:04');

    publish(state({ phase: 'playing', elapsedMs: 724000 }));
    expect(document.querySelector('.toolbar__time')?.textContent).toBe('12:04');
    vi.advanceTimersByTime(2000);
    expect(document.querySelector('.toolbar__time')?.textContent).toBe('12:06');
    publish(state({ phase: 'playing', elapsedMs: 1000 }));
    expect(document.querySelector('.toolbar__time')?.textContent).toBe('0:01');
    vi.advanceTimersByTime(1000);
    expect(document.querySelector('.toolbar__time')?.textContent).toBe('0:02');
    expect(invoke).not.toHaveBeenCalled();
  });

  it('dispatches check and reveal from the toolbar', () => {
    clickLabel('Check letter');
    clickLabel('Check word');
    clickLabel('Check puzzle');
    clickLabel('Reveal letter');
    clickLabel('Reveal word');
    expect(dispatchSpy.mock.calls.map((call) => call[0])).toEqual([
      { type: 'checkLetter' },
      { type: 'checkWord' },
      { type: 'checkPuzzle' },
      { type: 'revealLetter' },
      { type: 'revealWord' },
    ]);
  });

  it('asks before newPuzzle when any cell has a letter', () => {
    clickNamed('New puzzle');
    expect(dispatchSpy).toHaveBeenCalledWith({ type: 'newPuzzle' });
    expect(document.querySelector('[role="dialog"]')).toBeNull();

    dispatchSpy.mockClear();
    const filled = state();
    filled.cells[8] = { ...filled.cells[8], letter: 'Z' };
    publish(filled);
    clickNamed('New puzzle');
    const dialog = document.querySelector('[role="dialog"]');
    expect(dialog).not.toBeNull();
    expect(dialog?.getAttribute('aria-modal')).toBe('true');
    expect(dispatchSpy).not.toHaveBeenCalled();
    clickNamed('Cancel', dialog ?? document);
    expect(dispatchSpy).not.toHaveBeenCalled();
    expect(document.querySelector('[role="dialog"]')).toBeNull();

    clickNamed('New puzzle');
    clickNamed('New puzzle', document.querySelector('[role="dialog"]') ?? document);
    expect(dispatchSpy).toHaveBeenCalledTimes(1);
    expect(dispatchSpy).toHaveBeenCalledWith({ type: 'newPuzzle' });
  });

  it('asks for menu-reveal-puzzle even when the grid is empty', () => {
    handleMenuRevealPuzzle();
    const dialog = document.querySelector('[role="dialog"]');
    expect(dialog?.textContent).toContain('Reveal puzzle?');
    expect(dispatchSpy).not.toHaveBeenCalled();
    const buttons = [...(dialog?.querySelectorAll('button') ?? [])];
    expect(document.activeElement).toBe(buttons[0]);
    press('Tab');
    expect(document.activeElement).toBe(buttons[1]);
    press('Escape');
    expect(document.querySelector('[role="dialog"]')).toBeNull();
    expect(dispatchSpy).not.toHaveBeenCalled();

    const open = state();
    open.thesaurus = { ...open.thesaurus, open: true };
    open.cells[0] = { ...open.cells[0], letter: 'A' };
    publish(open);
    dispatchSpy.mockClear();
    handleMenuRevealPuzzle();
    press('Escape');
    expect(dispatchSpy).not.toHaveBeenCalled();

    handleMenuRevealPuzzle();
    clickNamed('Reveal puzzle', document.querySelector('[role="dialog"]') ?? document);
    expect(dispatchSpy).toHaveBeenCalledTimes(1);
    expect(dispatchSpy).toHaveBeenCalledWith({ type: 'revealPuzzle' });
  });

  it('keeps the thesaurus slot and does not type letters locally', () => {
    const slot = document.getElementById('thesaurus-root');
    const marker = document.createElement('i');
    marker.id = 'marker';
    slot?.append(marker);
    publish(state({ elapsedMs: 5 }));
    expect(document.getElementById('thesaurus-root')).toBe(slot);
    expect(document.getElementById('marker')).toBe(marker);

    const before = document.querySelector('.cell__letter')?.textContent;
    press('a');
    expect(dispatchSpy).toHaveBeenCalledWith({ type: 'typeLetter', letter: 'a' });
    expect(document.querySelector('.cell__letter')?.textContent).toBe(before);
    press('ArrowRight');
    expect(dispatchSpy).toHaveBeenCalledWith({ type: 'navigate', dir: 'right' });

    const cells = [...document.querySelectorAll<HTMLElement>('[role="gridcell"]')];
    cells[1]?.click();
    expect(dispatchSpy).toHaveBeenCalledWith({ type: 'setCursor', row: 0, col: 1 });

    const blocked = state();
    blocked.cells[1] = { letter: null, mark: 'none', number: null, block: true };
    publish(blocked);
    dispatchSpy.mockClear();
    document.querySelectorAll<HTMLElement>('[role="gridcell"]')[1]?.click();
    expect(dispatchSpy).not.toHaveBeenCalled();

    publish(state());
    dispatchSpy.mockClear();
    document.querySelector<HTMLButtonElement>('.down button')?.click();
    expect(dispatchSpy.mock.calls.map((call) => call[0])).toEqual([
      { type: 'setCursor', row: 0, col: 0 },
      { type: 'toggleDirection' },
    ]);
  });

  it('keeps the clue list scrolled when the grid cursor changes', () => {
    const across = document.querySelector<HTMLElement>('.across');
    const down = document.querySelector<HTMLElement>('.down .clues');
    expect(across).not.toBeNull();
    expect(down).not.toBeNull();
    across!.scrollTop = 140;
    down!.scrollLeft = 36;
    down!.scrollTop = 18;
    publish(state({ cursor: { row: 0, col: 3 } }));
    expect(document.querySelector<HTMLElement>('.across')?.scrollTop).toBe(140);
    expect(document.querySelector<HTMLElement>('.down .clues')?.scrollLeft).toBe(36);
    expect(document.querySelector<HTMLElement>('.down .clues')?.scrollTop).toBe(18);
  });

  it('copies a clue into the thesaurus search', () => {
    document.querySelector<HTMLButtonElement>('.across .clue__copy')?.click();
    expect(dispatchSpy.mock.calls.map((call) => call[0])).toEqual([
      { type: 'setCursor', row: 0, col: 0 },
      { type: 'thesaurusQuery', query: 'First across' },
    ]);

    dispatchSpy.mockClear();
    document.querySelector<HTMLButtonElement>('.down .clue__copy')?.click();
    expect(dispatchSpy.mock.calls.map((call) => call[0])).toEqual([
      { type: 'setCursor', row: 0, col: 0 },
      { type: 'toggleDirection' },
      { type: 'thesaurusQuery', query: 'First down' },
    ]);

    dispatchSpy.mockClear();
    const long = 'a'.repeat(450);
    publish(
      state({
        clues: [
          { direction: 'across', number: 1, text: long },
          { direction: 'down', number: 1, text: 'First down' },
        ],
      }),
    );
    document.querySelector<HTMLButtonElement>('.across .clue__copy')?.click();
    expect(dispatchSpy).toHaveBeenCalledWith({ type: 'thesaurusQuery', query: 'a'.repeat(400) });
  });

  it('leaves grid keys alone while a clue button is focused', () => {
    const button = document.querySelector<HTMLButtonElement>('.across button');
    button?.focus();
    press(' ');
    press('a');
    expect(dispatchSpy).not.toHaveBeenCalled();
    press('l', { metaKey: true });
    expect(dispatchSpy).toHaveBeenCalledWith({ type: 'checkLetter' });
  });
});
