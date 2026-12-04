import { listen } from '@tauri-apps/api/event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import * as a11y from './a11y';
import { publish } from './ipc';
import type { Notice, UiState } from './types';
import { closeAbout, mountAbout, openAbout } from './about';

vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(async () => () => undefined),
}));

interface TauriWindow extends Window {
  __TAURI_INTERNALS__?: object;
}

function state(notices: Notice[] = []): UiState {
  return {
    phase: 'playing',
    seed: 1,
    puzzleId: 'seed-1',
    rows: 10,
    cols: 10,
    cursor: { row: 0, col: 0 },
    direction: 'across',
    helped: false,
    autoAdvance: true,
    elapsedMs: 0,
    cells: [],
    clues: [],
    thesaurus: {
      open: false,
      query: '',
      status: null,
      entryLabel: '',
      length: null,
      pattern: '',
      results: null,
    },
    notices,
  };
}

function root(): HTMLElement {
  const element = document.getElementById('about-root');
  if (element === null) throw new Error('missing #about-root');
  return element;
}

function tab(shift = false): KeyboardEvent {
  const event = new KeyboardEvent('keydown', {
    key: 'Tab',
    shiftKey: shift,
    bubbles: true,
    cancelable: true,
  });
  window.dispatchEvent(event);
  return event;
}

describe('about dialog', () => {
  beforeEach(() => {
    document.body.innerHTML = '<div id="app">GRID</div>';
    delete (window as TauriWindow).__TAURI_INTERNALS__;
    vi.spyOn(a11y, 'trapFocus');
    vi.mocked(listen).mockClear();
    mountAbout();
    publish(state());
  });

  afterEach(() => {
    closeAbout();
    vi.mocked(a11y.trapFocus).mockRestore();
    document.body.innerHTML = '';
    delete (window as TauriWindow).__TAURI_INTERNALS__;
  });

  it('stays closed until opened and does not listen outside Tauri', () => {
    expect(document.getElementById('about-root')).toBeNull();
    expect(document.getElementById('app')?.textContent).toBe('GRID');
    expect(listen).not.toHaveBeenCalled();
    openAbout();
    expect(listen).not.toHaveBeenCalled();
  });

  it('opens on document.body, names the product Crossword, and traps focus', () => {
    const before = document.title;
    const outside = document.createElement('button');
    outside.type = 'button';
    outside.textContent = 'Outside';
    document.body.append(outside);
    outside.focus();

    openAbout();

    const host = root();
    const dialog = host.querySelector<HTMLElement>('[role="dialog"]');
    const link = host.querySelector('a');
    expect(host.parentElement).toBe(document.body);
    expect(document.getElementById('app')?.textContent).toBe('GRID');
    expect(document.getElementById('app')?.contains(host)).toBe(false);
    expect(document.title).toBe(before);
    expect(dialog?.getAttribute('aria-modal')).toBe('true');
    expect(dialog?.getAttribute('aria-labelledby')).toBe('about-title');
    expect(document.getElementById('about-title')?.textContent).toBe('Crossword');
    expect(host.querySelectorAll('a')).toHaveLength(1);
    expect(link?.textContent).toBe('Project Gutenberg');
    expect(link?.getAttribute('href')).toBe('https://www.gutenberg.org/');
    expect(a11y.trapFocus).toHaveBeenCalledTimes(1);
    expect(a11y.trapFocus).toHaveBeenCalledWith(dialog);
    expect(host.contains(document.activeElement)).toBe(true);
    expect(document.activeElement).toBe(link);

    const trapped = tab();
    expect(trapped.defaultPrevented).toBe(true);
    expect(host.contains(document.activeElement)).toBe(true);
  });

  it('renders UiState notices and refreshes them while open', () => {
    publish(
      state([
        { name: 'LICENSE', text: 'Copyright (c) 2021 Crossword-Nexus' },
        { name: 'LICENSE-DATA.md', text: 'CC BY 4.0\nWordNet notice' },
      ]),
    );
    openAbout();
    const host = root();
    const blocks = [...host.querySelectorAll('.about-notice')];
    expect(blocks.map((block) => block.getAttribute('data-notice'))).toEqual([
      'LICENSE',
      'LICENSE-DATA.md',
    ]);
    expect(blocks[0]?.textContent).toBe('Copyright (c) 2021 Crossword-Nexus');
    expect(blocks[1]?.textContent).toBe('CC BY 4.0\nWordNet notice');

    publish(state([{ name: 'install', text: '<img src=x>' }]));
    expect(host.querySelector('img')).toBeNull();
    expect(host.querySelector('.about-notice')?.textContent).toBe('<img src=x>');
    expect(host.querySelectorAll('#about-root')).toHaveLength(0);
    expect(document.querySelectorAll('#about-root')).toHaveLength(1);
  });

  it('closes from the button, Escape, and the backdrop, then releases focus', () => {
    openAbout();
    root().querySelector<HTMLButtonElement>('.about-close')?.click();
    expect(document.getElementById('about-root')).toBeNull();
    expect(tab().defaultPrevented).toBe(false);

    openAbout();
    window.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }),
    );
    expect(document.getElementById('about-root')).toBeNull();

    openAbout();
    root().dispatchEvent(new MouseEvent('mousedown', { bubbles: true }));
    expect(document.getElementById('about-root')).toBeNull();

    openAbout();
    root()
      .querySelector('[role="dialog"]')
      ?.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }));
    expect(document.getElementById('about-root')).not.toBeNull();
    expect(root().querySelectorAll('[role="dialog"]')).toHaveLength(1);
  });

  it('reuses an existing #about-root', () => {
    const existing = document.createElement('div');
    existing.id = 'about-root';
    document.body.append(existing);
    openAbout();
    expect(document.querySelectorAll('#about-root')).toHaveLength(1);
    expect(document.getElementById('about-root')).toBe(existing);
    expect(existing.querySelector('#about-title')?.textContent).toBe('Crossword');
  });

  it('opens when menu-about fires inside Tauri', () => {
    (window as TauriWindow).__TAURI_INTERNALS__ = {};
    mountAbout();
    expect(listen).toHaveBeenCalledTimes(1);
    expect(listen).toHaveBeenCalledWith('menu-about', expect.any(Function));
    const handler = vi.mocked(listen).mock.calls[0]?.[1];
    if (handler === undefined) throw new Error('missing menu-about handler');
    handler({ event: 'menu-about', id: 0, payload: undefined } as never);
    expect(document.getElementById('about-root')?.parentElement).toBe(document.body);
    expect(document.getElementById('app')?.textContent).toBe('GRID');
    expect(document.getElementById('about-title')?.textContent).toBe('Crossword');
    expect(document.querySelector('#about-root a')?.textContent).toBe('Project Gutenberg');
  });
});
