// Fills `#thesaurus-root` only. The pattern string and the cells stay on the wire.

import { keyToAction, listHighlightDelta, type KeyLike } from '../input/keymap';
import { dispatch, subscribe } from '../ipc';
import type { Candidate, Thesaurus, UiState } from '../types';
import { ensureThesaurusStyles } from './style';

const QUERY_DEBOUNCE_MS = 80;
/** Long enough for a clue. The search box and Copy both stop here. */
export const QUERY_MAX = 400;

type FilterName = 'length' | 'pattern' | 'excludeFilled';

interface Filters {
  length: boolean;
  pattern: boolean;
  excludeFilled: boolean;
}

let unsubscribe: (() => void) | null = null;
let listening = false;
let timer: ReturnType<typeof setTimeout> | null = null;
let pendingQuery: string | null = null;
let latest: UiState | null = null;
let filters: Filters = defaultFilters();
let candidates: Candidate[] = [];
let highlight = 0;
let wasOpen = false;
let restore: 'search' | 'list' | null = null;
let keyboardPick = false;

function defaultFilters(): Filters {
  return { length: true, pattern: true, excludeFilled: true };
}

/** Subscribes to play state and fills `#thesaurus-root` when that element exists. */
export function mountThesaurus(): void {
  ensureThesaurusStyles();
  if (!listening) {
    document.addEventListener('focusin', onFocusIn);
    listening = true;
  }
  unsubscribe?.();
  unsubscribe = null;
  reset();
  unsubscribe = subscribe(onState);
}

function reset(): void {
  if (timer !== null) {
    clearTimeout(timer);
    timer = null;
  }
  pendingQuery = null;
  latest = null;
  filters = defaultFilters();
  candidates = [];
  highlight = 0;
  wasOpen = false;
  restore = null;
  keyboardPick = false;
}

function onState(state: UiState): void {
  latest = state;
  const root = document.getElementById('thesaurus-root');
  if (!root) {
    return;
  }
  paint(root, state);
}

function onFocusIn(event: FocusEvent): void {
  const target = event.target;
  if (!(target instanceof Node)) {
    return;
  }
  const root = document.getElementById('thesaurus-root');
  if (!root || !root.contains(target)) {
    if (target === document.body || target === document.documentElement) {
      return;
    }
    restore = null;
    return;
  }
  if (!(target instanceof Element)) {
    return;
  }
  if (target.closest('.th-results')) {
    restore = 'list';
    return;
  }
  if (target instanceof HTMLInputElement && target.classList.contains('th-search')) {
    restore = 'search';
    return;
  }
  restore = null;
}

function paint(root: HTMLElement, state: UiState): void {
  root.classList.add('th-root');
  const existing = root.querySelector(':scope > .th-panel');
  const created = !(existing instanceof HTMLElement);
  const panel: HTMLElement = existing instanceof HTMLElement ? existing : buildPanel();
  if (created) {
    root.replaceChildren(panel);
  }
  const search = panel.querySelector('.th-search');
  const heading = panel.querySelector('.th-entry');
  const summary = panel.querySelector('.th-pattern-summary');
  const pattern = panel.querySelector('.th-pattern-value');
  const status = panel.querySelector('.th-status');
  const results = panel.querySelector('.th-results');
  if (
    !(search instanceof HTMLInputElement) ||
    !(heading instanceof HTMLElement) ||
    !(summary instanceof HTMLElement) ||
    !(pattern instanceof HTMLElement) ||
    !(status instanceof HTMLElement) ||
    !(results instanceof HTMLElement)
  ) {
    return;
  }
  const thesaurus = state.thesaurus;
  heading.textContent = thesaurus.entryLabel;
  summary.textContent = patternSummary(thesaurus);
  pattern.textContent = thesaurus.pattern;
  pattern.hidden = thesaurus.pattern === '';
  status.textContent = thesaurus.status ?? '';
  syncFilters(panel);
  const externalQuery =
    pendingQuery === null && search.value !== thesaurus.query && thesaurus.query !== '';
  syncSearch(search, thesaurus.query, created);
  fillResults(results, thesaurus);
  const opened = thesaurus.open && !wasOpen;
  const closed = wasOpen && !thesaurus.open;
  wasOpen = thesaurus.open;
  if (closed) {
    const active = document.activeElement;
    if (active instanceof HTMLElement && root.contains(active)) {
      active.blur();
    }
    return;
  }
  settleFocus(search, results, opened);
  if (thesaurus.open && externalQuery) {
    search.focus({ preventScroll: true });
  }
}

function patternSummary(thesaurus: Thesaurus): string {
  const parts: string[] = [];
  if (thesaurus.length !== null) {
    parts.push(thesaurus.length === 1 ? '1 letter' : `${thesaurus.length} letters`);
  }
  if (thesaurus.pattern !== '') {
    parts.push('pattern');
  }
  return parts.join(' · ');
}

function syncFilters(panel: HTMLElement): void {
  const names: FilterName[] = ['length', 'pattern', 'excludeFilled'];
  for (const name of names) {
    const button = panel.querySelector(`[data-filter="${name}"]`);
    if (!(button instanceof HTMLButtonElement)) {
      continue;
    }
    const on = filters[name];
    button.setAttribute('aria-pressed', String(on));
    button.classList.toggle('th-on', on);
  }
}

function syncSearch(search: HTMLInputElement, query: string, created: boolean): void {
  if (pendingQuery !== null) {
    if (created) {
      search.value = pendingQuery;
    }
    return;
  }
  if (created || document.activeElement !== search) {
    search.value = query;
  }
}

function fillResults(results: HTMLElement, thesaurus: Thesaurus): void {
  const list = results.querySelector('.th-list');
  const note = results.querySelector('.th-truncated');
  if (!(list instanceof HTMLElement) || !(note instanceof HTMLElement)) {
    return;
  }
  if (!thesaurus.open || thesaurus.results === null) {
    candidates = [];
    highlight = 0;
    list.replaceChildren();
    list.removeAttribute('aria-activedescendant');
    note.textContent = '';
    results.hidden = true;
    return;
  }
  results.hidden = false;
  const previous = candidates[highlight]?.word;
  candidates = thesaurus.results.candidates.slice();
  const kept = previous === undefined ? -1 : candidates.findIndex((candidate) => candidate.word === previous);
  highlight = candidates.length === 0 ? 0 : kept >= 0 ? kept : 0;
  list.replaceChildren(...candidates.map((candidate, index) => resultButton(candidate, index)));
  applyHighlight(results);
  note.textContent =
    candidates.length === 0
      ? 'No matches'
      : thesaurus.results.truncated
        ? `Showing ${candidates.length} of ${thesaurus.results.totalBeforeLimit}`
        : '';
}

function resultButton(candidate: Candidate, index: number): HTMLButtonElement {
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 'th-result';
  button.id = `th-result-${index}`;
  button.role = 'option';
  button.dataset.word = candidate.word;
  button.dataset.index = String(index);
  const word = document.createElement('span');
  word.className = 'th-word';
  word.textContent = candidate.word;
  const meta = document.createElement('em');
  meta.className = 'th-meta';
  const sense = candidate.senseLabel ?? '';
  meta.textContent = sense === '' ? candidate.source : `${sense} · ${candidate.source}`;
  button.append(word, meta);
  return button;
}

function applyHighlight(results: HTMLElement): void {
  const buttons = results.querySelectorAll('.th-result');
  buttons.forEach((button, index) => {
    if (!(button instanceof HTMLButtonElement)) {
      return;
    }
    const selected = index === highlight;
    button.tabIndex = selected ? 0 : -1;
    button.setAttribute('aria-selected', selected ? 'true' : 'false');
  });
  const list = results.querySelector('.th-list');
  if (!(list instanceof HTMLElement)) {
    return;
  }
  if (candidates.length === 0) {
    list.removeAttribute('aria-activedescendant');
    return;
  }
  list.setAttribute('aria-activedescendant', `th-result-${highlight}`);
}

function settleFocus(search: HTMLInputElement, results: HTMLElement, opened: boolean): void {
  if (opened) {
    search.focus();
    return;
  }
  if (restore === null) {
    return;
  }
  const root = document.getElementById('thesaurus-root');
  const active = document.activeElement;
  if (root && active instanceof Node && root.contains(active)) {
    return;
  }
  if (restore === 'search') {
    search.focus();
    return;
  }
  if (restore === 'list' && !results.hidden) {
    const selected = results.querySelector('.th-result[aria-selected="true"]');
    if (selected instanceof HTMLElement) {
      selected.focus();
    }
  }
}

function buildPanel(): HTMLElement {
  const panel = document.createElement('section');
  panel.className = 'th-panel';
  panel.setAttribute('aria-label', 'Thesaurus');

  const heading = document.createElement('h2');
  heading.className = 'th-entry';
  heading.id = 'th-entry';

  const search = document.createElement('input');
  search.className = 'th-search';
  search.id = 'th-search';
  search.type = 'text';
  search.maxLength = QUERY_MAX;
  search.autocomplete = 'off';
  search.spellcheck = false;
  const label = document.createElement('label');
  label.className = 'th-search-label';
  label.append(document.createTextNode('Search the thesaurus'), search);

  const pattern = document.createElement('p');
  pattern.className = 'th-pattern';
  pattern.id = 'th-pattern';
  const summary = document.createElement('span');
  summary.className = 'th-pattern-summary';
  const value = document.createElement('code');
  value.className = 'th-pattern-value';
  pattern.append(summary, value);

  const chips = document.createElement('div');
  chips.className = 'th-chips';
  chips.setAttribute('role', 'group');
  chips.setAttribute('aria-label', 'Filters');
  chips.append(chip('length', 'Length'), chip('pattern', 'Pattern'), chip('excludeFilled', 'Hide used'));

  const status = document.createElement('p');
  status.className = 'th-status';
  status.setAttribute('role', 'status');
  status.setAttribute('aria-live', 'polite');

  const results = document.createElement('div');
  results.className = 'th-results';
  results.hidden = true;
  const list = document.createElement('div');
  list.className = 'th-list';
  list.setAttribute('role', 'listbox');
  list.setAttribute('aria-label', 'Thesaurus results');
  const note = document.createElement('p');
  note.className = 'th-truncated';
  results.append(list, note);

  panel.append(heading, label, pattern, chips, status, results);
  search.addEventListener('focus', onSearchFocus);
  search.addEventListener('input', onSearchInput);
  chips.addEventListener('click', onChipClick);
  results.addEventListener('keydown', onResultsKeydown);
  results.addEventListener('click', onResultsClick);
  return panel;
}

function chip(name: FilterName, text: string): HTMLButtonElement {
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 'th-chip';
  button.dataset.filter = name;
  button.textContent = text;
  button.setAttribute('aria-pressed', 'true');
  return button;
}

function onSearchFocus(): void {
  if (latest !== null && !latest.thesaurus.open) {
    void dispatch({ type: 'thesaurusOpen' });
  }
}

function onSearchInput(event: Event): void {
  const input = event.target;
  if (!(input instanceof HTMLInputElement)) {
    return;
  }
  if (input.value.length > QUERY_MAX) {
    input.value = input.value.slice(0, QUERY_MAX);
  }
  scheduleQuery(input.value);
}

function scheduleQuery(query: string): void {
  pendingQuery = query;
  if (timer !== null) {
    clearTimeout(timer);
  }
  timer = setTimeout(() => {
    timer = null;
    const value = pendingQuery;
    pendingQuery = null;
    if (value === null) {
      return;
    }
    if (latest !== null && value === latest.thesaurus.query) {
      return;
    }
    void dispatch({ type: 'thesaurusQuery', query: value });
  }, QUERY_DEBOUNCE_MS);
}

function onChipClick(event: MouseEvent): void {
  const button = (event.target as Element | null)?.closest?.('button.th-chip');
  if (!(button instanceof HTMLButtonElement)) {
    return;
  }
  const name = button.dataset.filter;
  if (name !== 'length' && name !== 'pattern' && name !== 'excludeFilled') {
    return;
  }
  filters[name] = !filters[name];
  button.setAttribute('aria-pressed', String(filters[name]));
  button.classList.toggle('th-on', filters[name]);
  void dispatch({ type: 'thesaurusSetFilter', name, value: filters[name] });
}

function onResultsKeydown(event: KeyboardEvent): void {
  if (latest === null || !latest.thesaurus.open) {
    return;
  }
  const results = event.currentTarget;
  if (!(results instanceof HTMLElement)) {
    return;
  }
  const ctx = {
    focus: 'list' as const,
    thesaurusOpen: true,
    confirmOpen: document.querySelector('[role="dialog"]') !== null,
    highlightedWord: candidates[highlight]?.word ?? null,
  };
  const key = keyLike(event);
  const delta = listHighlightDelta(key, ctx);
  if (delta !== null) {
    event.preventDefault();
    moveHighlight(results, delta);
    return;
  }
  const action = keyToAction(key, ctx);
  if (action?.type === 'thesaurusPick') {
    event.preventDefault();
    keyboardPick = true;
    void dispatch(action);
    window.setTimeout(() => {
      keyboardPick = false;
    }, 0);
  }
}

function moveHighlight(results: HTMLElement, delta: -1 | 1): void {
  if (candidates.length === 0) {
    return;
  }
  const next = highlight + delta;
  if (next < 0 || next >= candidates.length) {
    return;
  }
  highlight = next;
  applyHighlight(results);
  const selected = results.querySelector('.th-result[aria-selected="true"]');
  if (selected instanceof HTMLElement) {
    selected.focus();
  }
}

function onResultsClick(event: MouseEvent): void {
  if (keyboardPick) {
    keyboardPick = false;
    return;
  }
  const results = event.currentTarget;
  const button = (event.target as Element | null)?.closest?.('.th-result');
  if (!(results instanceof HTMLElement) || !(button instanceof HTMLButtonElement)) {
    return;
  }
  const word = button.dataset.word;
  const index = Number(button.dataset.index);
  if (word === undefined || word === '' || !Number.isInteger(index)) {
    return;
  }
  highlight = index;
  applyHighlight(results);
  void dispatch({ type: 'thesaurusPick', word });
}

function keyLike(event: KeyboardEvent): KeyLike {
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
