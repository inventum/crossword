// Thesaurus panel styles. Injected once so the panel does not need styles.css.

const STYLE_ID = 'th-styles';

const CSS = `
.th-root {
  display: flex;
  flex-direction: column;
  min-height: 0;
  height: 100%;
}
.th-panel {
  box-sizing: border-box;
  display: flex;
  flex-direction: column;
  gap: 6px;
  min-height: 0;
  height: 100%;
  flex: 1 1 auto;
  overflow: hidden;
  padding: 8px 12px;
  background: #fafaf8;
  color: #1a1a1a;
  font: 13px/1.35 "Helvetica Neue", Helvetica, Arial, sans-serif;
}
.th-entry {
  margin: 0;
  font-size: 1rem;
  line-height: 1.2;
  font-weight: 700;
}
.th-search-label {
  display: block;
  font-size: 12px;
  color: #333;
}
.th-search {
  display: block;
  box-sizing: border-box;
  width: 100%;
  margin-top: 2px;
  padding: 6px 8px;
  border: 1px solid #222;
  border-radius: 4px;
  background: #fff;
  color: #1a1a1a;
  font: inherit;
}
.th-pattern {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 0.35rem;
  margin: 0;
  color: #333;
}
.th-pattern-value {
  font-family: ui-monospace, Menlo, monospace;
  letter-spacing: 0.12em;
  background: #fff;
  border: 1px solid #b9b9b9;
  padding: 0 4px;
}
.th-pattern-value:empty,
.th-pattern-value[hidden] {
  display: none;
}
.th-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.th-chip {
  font: inherit;
  color: inherit;
  background: #fff;
  border: 1px solid #b0b0b0;
  border-radius: 4px;
  padding: 3px 8px;
  cursor: pointer;
}
.th-chip[aria-pressed="true"] {
  background: #e7eef6;
  border-color: #1a1a1a;
  font-weight: 700;
}
.th-status {
  margin: 0;
  min-height: 0;
}
.th-status:empty { display: none; }
.th-results {
  flex: 1 1 auto;
  min-height: 0;
  overflow: auto;
  display: flex;
  flex-direction: column;
  gap: 3px;
}
.th-results[hidden] { display: none; }
.th-list {
  display: flex;
  flex-direction: column;
  gap: 3px;
}
.th-result {
  font: inherit;
  color: inherit;
  text-align: left;
  display: flex;
  justify-content: space-between;
  gap: 8px;
  width: 100%;
  padding: 3px 8px;
  border: 1px solid transparent;
  border-radius: 4px;
  background: transparent;
  cursor: pointer;
}
.th-result[aria-selected="true"] {
  background: #d7e6f5;
  font-weight: 700;
}
.th-meta {
  font-style: normal;
  color: #333;
  font-size: 12px;
  font-weight: 400;
}
.th-truncated {
  margin: 0;
  color: #333;
  font-size: 12px;
}
.th-truncated:empty { display: none; }
.th-search:focus-visible,
.th-chip:focus-visible,
.th-result:focus-visible {
  outline: 2px solid #1a1a1a;
  outline-offset: 1px;
}
`;

export function ensureThesaurusStyles(): void {
  if (document.getElementById(STYLE_ID)) {
    return;
  }
  const style = document.createElement('style');
  style.id = STYLE_ID;
  style.textContent = CSS;
  document.head.append(style);
}
