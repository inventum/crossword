import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { publish } from '../ipc';
import type { Candidate, Thesaurus, UiState } from '../types';
import { mountThesaurus } from './index';

const dispatchMock = vi.hoisted(() => vi.fn((_action: unknown) => Promise.resolve()));

vi.mock('../ipc', async () => {
  const actual = await vi.importActual<typeof import('../ipc')>('../ipc');
  return {
    ...actual,
    dispatch: (action: unknown) => dispatchMock(action),
  };
});

function ui(over: Partial<UiState> = {}, thesaurus: Partial<Thesaurus> = {}): UiState {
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
    notices: [],
    ...over,
    thesaurus: {
      open: true,
      query: '',
      status: null,
      entryLabel: '18 Across',
      length: 4,
      pattern: '_A_E',
      results: null,
      ...thesaurus,
    },
  };
}

function candidate(word: string, source: Candidate['source'] = 'synonym', senseLabel: string | null = null): Candidate {
  return { word, senseLabel, source };
}

function resultsOf(rows: Candidate[], truncated = false, total = rows.length) {
  return { candidates: rows, truncated, totalBeforeLimit: total };
}

function root(): HTMLElement {
  const element = document.getElementById('thesaurus-root');
  if (!element) {
    throw new Error('missing #thesaurus-root');
  }
  return element;
}

function search(): HTMLInputElement {
  const element = root().querySelector('.th-search');
  if (!(element instanceof HTMLInputElement)) {
    throw new Error('missing search box');
  }
  return element;
}

function mountApp(html: string): void {
  document.body.innerHTML = html;
  mountThesaurus();
}

beforeEach(() => {
  dispatchMock.mockClear();
  mountApp('<div id="app"><p id="grid">GRID</p><div id="cell">_</div><div id="thesaurus-root"></div></div>');
});

afterEach(() => {
  vi.clearAllTimers();
  vi.useRealTimers();
});

describe('mountThesaurus', () => {
  it('returns when #thesaurus-root is missing and does not replace #app', () => {
    mountApp('<div id="app"><p id="grid">GRID</p></div>');
    publish(ui());
    const app = document.getElementById('app');
    expect(app?.innerHTML).toBe('<p id="grid">GRID</p>');
    expect(document.getElementById('thesaurus-root')).toBeNull();
    expect(document.querySelector('.th-panel')).toBeNull();
  });

  it('fills a root that appears on a later publish', () => {
    mountApp('<div id="app"><p id="grid">GRID</p></div>');
    publish(ui());
    const host = document.createElement('div');
    host.id = 'thesaurus-root';
    document.getElementById('app')?.append(host);
    publish(ui({}, { entryLabel: '2 Down', length: 3, pattern: 'AB_' }));
    expect(host.querySelector('.th-entry')?.textContent).toBe('2 Down');
    expect(host.querySelector('.th-pattern-value')?.textContent).toBe('AB_');
    expect(document.getElementById('grid')?.textContent).toBe('GRID');
    expect(document.querySelector('#app > .th-panel')).toBeNull();
  });

  it('shows the active entry, the pattern from state, and the three chips', () => {
    publish(
      ui(
        {
          cells: [
            { letter: 'Q', mark: 'none', number: 18, block: false },
            { letter: null, mark: 'none', number: null, block: false },
          ],
        },
        { entryLabel: '18 Across', length: 4, pattern: '____', status: "doesn't fit" },
      ),
    );
    expect(root().querySelector('.th-entry')?.textContent).toBe('18 Across');
    expect(root().querySelector('.th-pattern-summary')?.textContent).toBe('4 letters · pattern');
    expect(root().querySelector('.th-pattern-value')?.textContent).toBe('____');
    expect(root().textContent).not.toContain('Q');
    expect(root().querySelector('.th-status')?.textContent).toBe("doesn't fit");
    expect([...root().querySelectorAll('.th-chip')].map((chip) => chip.textContent)).toEqual([
      'Length',
      'Pattern',
      'Hide used',
    ]);
    expect(root().querySelector('[data-filter="gloss"]')).toBeNull();
    expect(document.getElementById('cell')?.textContent).toBe('_');
    expect(document.getElementById('grid')?.textContent).toBe('GRID');
  });

  it('formats a one-letter entry and a missing length from the given fields', () => {
    publish(ui({}, { length: 1, pattern: 'A' }));
    expect(root().querySelector('.th-pattern-summary')?.textContent).toBe('1 letter · pattern');
    expect(root().querySelector('.th-pattern-value')?.textContent).toBe('A');
    publish(ui({}, { length: null, pattern: 'X_' }));
    expect(root().querySelector('.th-pattern-summary')?.textContent).toBe('pattern');
    expect(root().querySelector('.th-pattern-value')?.textContent).toBe('X_');
    publish(ui({}, { length: 5, pattern: '' }));
    expect(root().querySelector('.th-pattern-summary')?.textContent).toBe('5 letters');
    expect(root().querySelector('.th-pattern-value')?.textContent).toBe('');
  });

  it('toggles Length, Pattern, and Hide used', () => {
    publish(ui());
    const click = (name: string) => {
      const button = root().querySelector(`[data-filter="${name}"]`);
      if (!(button instanceof HTMLButtonElement)) {
        throw new Error(`missing chip ${name}`);
      }
      button.click();
      return button;
    };
    expect(click('length').getAttribute('aria-pressed')).toBe('false');
    expect(click('pattern').getAttribute('aria-pressed')).toBe('false');
    expect(click('excludeFilled').getAttribute('aria-pressed')).toBe('false');
    expect(click('length').getAttribute('aria-pressed')).toBe('true');
    expect(dispatchMock.mock.calls.map((call) => call[0])).toEqual([
      { type: 'thesaurusSetFilter', name: 'length', value: false },
      { type: 'thesaurusSetFilter', name: 'pattern', value: false },
      { type: 'thesaurusSetFilter', name: 'excludeFilled', value: false },
      { type: 'thesaurusSetFilter', name: 'length', value: true },
    ]);
    expect(root().querySelector('.th-pattern-value')?.textContent).toBe('_A_E');
    expect(document.getElementById('cell')?.textContent).toBe('_');
  });

  it('opens the panel when the search box is focused', () => {
    publish(ui({}, { open: false }));
    search().focus();
    expect(dispatchMock).toHaveBeenCalledWith({ type: 'thesaurusOpen' });
  });

  it('says when an open query has no matches', () => {
    publish(ui({}, { open: true, query: 'a state of high honor', results: resultsOf([]) }));
    expect(root().querySelector('.th-results')?.hasAttribute('hidden')).toBe(false);
    expect(root().querySelector('.th-truncated')?.textContent).toBe('No matches');
  });

  it('hides candidate words while the panel is closed', () => {
    publish(
      ui({}, {
        open: false,
        results: resultsOf([candidate('SECRETWORD')]),
      }),
    );
    expect(root().textContent).not.toContain('SECRETWORD');
    expect(root().querySelector('.th-results')?.hasAttribute('hidden')).toBe(true);
    publish(
      ui({}, {
        open: true,
        results: resultsOf([candidate('glad', 'synonym', 'adjective'), candidate('bad', 'gloss', 'adjective')]),
      }),
    );
    const rows = [...root().querySelectorAll('.th-result')];
    expect(rows.map((row) => row.querySelector('.th-word')?.textContent)).toEqual(['glad', 'bad']);
    expect(rows[0]?.querySelector('.th-meta')?.textContent).toBe('adjective · synonym');
    expect(rows[1]?.querySelector('.th-meta')?.textContent).toBe('adjective · gloss');
    expect(root().querySelectorAll('.th-chip')).toHaveLength(3);
  });

  it('picks a candidate without writing a cell', () => {
    publish(ui({}, { results: resultsOf([candidate('glad', 'synonym', 'adjective')]) }));
    const button = root().querySelector('.th-result');
    if (!(button instanceof HTMLButtonElement)) {
      throw new Error('missing candidate');
    }
    button.click();
    expect(dispatchMock).toHaveBeenCalledWith({ type: 'thesaurusPick', word: 'glad' });
    expect(document.getElementById('cell')?.textContent).toBe('_');
  });

  it('moves the highlight and picks on Enter', () => {
    publish(
      ui({}, {
        results: resultsOf([candidate('glad'), candidate('happy')]),
      }),
    );
    const buttons = () => [...root().querySelectorAll<HTMLButtonElement>('.th-result')];
    buttons()[0]?.focus();
    buttons()[0]?.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true }));
    expect(buttons()[1]?.getAttribute('aria-selected')).toBe('true');
    buttons()[1]?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, repeat: true }));
    expect(dispatchMock).not.toHaveBeenCalled();
    buttons()[1]?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    expect(dispatchMock).toHaveBeenCalledTimes(1);
    expect(dispatchMock).toHaveBeenCalledWith({ type: 'thesaurusPick', word: 'happy' });
    expect(document.getElementById('cell')?.textContent).toBe('_');
  });

  it('leaves the highlight in place when ArrowDown is pressed in the search box', () => {
    publish(ui({}, { results: resultsOf([candidate('glad'), candidate('happy')]) }));
    search().focus();
    search().dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true }));
    const first = root().querySelector('.th-result');
    if (!(first instanceof HTMLButtonElement)) {
      throw new Error('missing candidate');
    }
    expect(first.getAttribute('aria-selected')).toBe('true');
    expect(first.dataset.word).toBe('glad');
    expect(dispatchMock).not.toHaveBeenCalled();
  });

  it('keeps the highlighted result focused when state is published again', () => {
    const rows = resultsOf([candidate('glad'), candidate('happy')]);
    publish(ui({}, { open: false, results: null }));
    publish(ui({}, { open: true, results: rows }));
    const buttons = () => [...root().querySelectorAll<HTMLButtonElement>('.th-result')];
    buttons()[0]?.focus();
    buttons()[0]?.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true }));
    publish(ui({}, { open: true, entryLabel: '19 Across', results: rows }));
    expect(document.activeElement).toBeInstanceOf(HTMLButtonElement);
    expect((document.activeElement as HTMLButtonElement).dataset.word).toBe('happy');
    expect(root().querySelector('.th-entry')?.textContent).toBe('19 Across');
  });

  it('focuses the search box when the panel opens', () => {
    publish(ui({}, { open: false }));
    expect(document.activeElement).not.toBe(search());
    publish(ui({}, { open: true, query: 'happy' }));
    expect(document.activeElement).toBe(search());
    expect(search().value).toBe('happy');
  });

  it('debounces the search box by about 80 ms and keeps the latest text', async () => {
    vi.useFakeTimers();
    publish(ui({}, { query: '' }));
    const box = search();
    box.value = 'h';
    box.dispatchEvent(new Event('input', { bubbles: true }));
    await vi.advanceTimersByTimeAsync(50);
    box.value = 'happy';
    box.dispatchEvent(new Event('input', { bubbles: true }));
    await vi.advanceTimersByTimeAsync(79);
    expect(dispatchMock).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1);
    expect(dispatchMock).toHaveBeenCalledTimes(1);
    expect(dispatchMock).toHaveBeenCalledWith({ type: 'thesaurusQuery', query: 'happy' });
  });

  it('limits a query to 400 characters', async () => {
    vi.useFakeTimers();
    publish(ui());
    const box = search();
    box.value = 'c'.repeat(401);
    box.dispatchEvent(new Event('input', { bubbles: true }));
    expect(box.value).toHaveLength(400);
    await vi.advanceTimersByTimeAsync(80);
    expect(dispatchMock).toHaveBeenCalledWith({ type: 'thesaurusQuery', query: 'c'.repeat(400) });
  });

  it('does not replace typed text when a publish arrives during the debounce', async () => {
    vi.useFakeTimers();
    publish(ui({}, { open: true, query: '' }));
    const box = search();
    box.focus();
    box.value = 'hap';
    box.dispatchEvent(new Event('input', { bubbles: true }));
    publish(ui({}, { open: true, query: 'server' }));
    expect(box.value).toBe('hap');
    await vi.advanceTimersByTimeAsync(80);
    expect(dispatchMock).toHaveBeenCalledWith({ type: 'thesaurusQuery', query: 'hap' });
  });

  it('copies the query into the search box when the box is not being edited', () => {
    publish(ui({}, { open: true, query: '' }));
    search().blur();
    publish(ui({}, { open: true, query: 'glad' }));
    expect(search().value).toBe('glad');
    expect(dispatchMock).not.toHaveBeenCalled();
  });

  it('notes a truncated result list inside the scrolling region', () => {
    publish(
      ui({}, {
        results: resultsOf([candidate('glad'), candidate('happy')], true, 9),
      }),
    );
    const results = root().querySelector('.th-results');
    expect(results?.querySelector('.th-truncated')?.textContent).toBe('Showing 2 of 9');
    expect(getComputedStyle(results as Element).overflow).toBe('auto');
    expect(getComputedStyle(root().querySelector('.th-panel') as Element).overflow).toBe('hidden');
  });
});
