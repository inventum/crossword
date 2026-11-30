// About dialog. Fills `#about-root` only and leaves `#app` alone.

import { listen } from '@tauri-apps/api/event';
import * as a11y from './a11y';
import { subscribe } from './ipc';
import type { UiState } from './types';

const STYLE_ID = 'about-styles';
const GUTENBERG_HREF = 'https://www.gutenberg.org/';

const CSS = `
#about-root {
  position: fixed;
  inset: 0;
  z-index: 40;
  display: grid;
  place-items: center;
  padding: 16px;
  background: rgba(20, 20, 20, 0.45);
  color: #1a1a1a;
  font: 16px/1.4 Helvetica, Arial, sans-serif;
}
#about-root .about-dialog {
  box-sizing: border-box;
  width: min(36rem, 100%);
  max-height: min(36rem, calc(100vh - 32px));
  display: flex;
  flex-direction: column;
  gap: 12px;
  overflow: hidden;
  background: #fff;
  color: #1a1a1a;
  border-radius: 8px;
  padding: 16px 18px;
  box-shadow: 0 10px 28px rgba(0, 0, 0, 0.28);
}
#about-root h2 {
  margin: 0;
  font-size: 1.25rem;
  line-height: 1.3;
}
#about-root .about-body {
  overflow: auto;
  min-height: 0;
}
#about-root .about-credit,
#about-root .about-notice {
  margin: 0;
  color: #1a1a1a;
}
#about-root .about-notice {
  margin-top: 12px;
  white-space: pre-wrap;
  font: 14px/1.45 Helvetica, Arial, sans-serif;
}
#about-root a {
  color: #083a8a;
}
#about-root .about-close {
  align-self: flex-end;
  background: #fff;
  color: #1a1a1a;
  border: 1px solid #3a3a3a;
  border-radius: 4px;
  padding: 4px 12px;
  font: inherit;
}
#about-root .about-close:hover {
  background: #f3f3f3;
}
#about-root :focus-visible {
  outline: 3px solid #0b57d0;
  outline-offset: 2px;
}
`;

let subscribed = false;
let menuBound = false;
let open = false;
let latest: UiState | null = null;
let release: (() => void) | null = null;

function tauriInternals(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

function el(
  tag: string,
  attrs: Record<string, string>,
  children: Array<Node | string> = [],
): HTMLElement {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(attrs)) {
    node.setAttribute(key, value);
  }
  for (const child of children) {
    node.append(typeof child === 'string' ? document.createTextNode(child) : child);
  }
  return node;
}

function ensureStyles(): void {
  if (document.getElementById(STYLE_ID) !== null) return;
  const style = document.createElement('style');
  style.id = STYLE_ID;
  style.textContent = CSS;
  document.head.append(style);
}

function onKey(event: KeyboardEvent): void {
  if (!open || event.isComposing) return;
  if (event.key === 'Tab') return;
  const escape =
    event.key === 'Escape' && !event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey;
  if (escape) {
    event.preventDefault();
    event.stopPropagation();
    closeAbout();
    return;
  }
  const target = event.target;
  const activates =
    (event.key === 'Enter' || event.key === ' ') &&
    target instanceof Element &&
    target.closest('a, button') !== null;
  if (activates) return;
  event.preventDefault();
  event.stopPropagation();
}

function onBackdrop(event: MouseEvent): void {
  if (event.target === event.currentTarget) closeAbout();
}

function ensureSubscribed(): void {
  if (subscribed) return;
  subscribed = true;
  subscribe((state) => {
    latest = state;
    if (open) renderNotices();
  });
  window.addEventListener('keydown', onKey, true);
}

function attachMenu(): void {
  if (menuBound || !tauriInternals()) return;
  menuBound = true;
  void listen('menu-about', () => {
    openAbout();
  });
}

function ensureRoot(): HTMLElement {
  const found = document.getElementById('about-root');
  if (found !== null) return found;
  const created = document.createElement('div');
  created.id = 'about-root';
  created.addEventListener('mousedown', onBackdrop);
  document.body.append(created);
  return created;
}

function buildDialog(): HTMLElement {
  const link = el('a', { href: GUTENBERG_HREF, rel: 'noreferrer', target: '_blank' }, [
    'Project Gutenberg',
  ]);
  const credit = el('p', { class: 'about-credit' }, [
    "Webster's Unabridged Dictionary (1913) via OPTED and ",
    link,
    '.',
  ]);
  const body = el('div', { class: 'about-body' }, [credit, el('div', { class: 'about-notices' })]);
  const close = el('button', { type: 'button', class: 'about-close' }, ['Close']);
  close.addEventListener('click', () => {
    closeAbout();
  });
  return el(
    'div',
    {
      class: 'about-dialog',
      role: 'dialog',
      'aria-modal': 'true',
      'aria-labelledby': 'about-title',
      tabindex: '-1',
    },
    [el('h2', { id: 'about-title' }, ['Crossword']), body, close],
  );
}

function renderNotices(): void {
  const slot = document.querySelector('#about-root .about-notices');
  if (slot === null) return;
  const blocks = (latest?.notices ?? []).map((notice) =>
    el('p', { class: 'about-notice', 'data-notice': notice.name }, [notice.text]),
  );
  slot.replaceChildren(...blocks);
}

/** Subscribes to play state. Listens for `menu-about` only inside Tauri. */
export function mountAbout(): void {
  ensureSubscribed();
  attachMenu();
}

/** Opens the About dialog. Tests call this; the menu event does too. */
export function openAbout(): void {
  ensureSubscribed();
  ensureStyles();
  open = true;
  const host = ensureRoot();
  if (host.querySelector('[role="dialog"]') === null) {
    host.replaceChildren(buildDialog());
    const dialog = host.querySelector<HTMLElement>('[role="dialog"]');
    if (dialog !== null) {
      release?.();
      release = a11y.trapFocus(dialog);
    }
  }
  renderNotices();
}

/** Closes the dialog and drops `#about-root`. */
export function closeAbout(): void {
  open = false;
  const done = release;
  release = null;
  done?.();
  document.getElementById('about-root')?.remove();
}
