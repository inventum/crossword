// Wire types for UiState and ActionDto. The page does not check answers.

export type Phase = 'installing' | 'playing' | 'solved';

export type Direction = 'across' | 'down';

export type Mark = 'none' | 'wrong' | 'correct' | 'revealed';

export type NavDir = 'left' | 'right' | 'up' | 'down';

export type CandidateSource = 'synonym' | 'gloss';

export interface Cursor {
  row: number;
  col: number;
}

export interface Cell {
  letter: string | null;
  mark: Mark;
  number: number | null;
  block: boolean;
}

export interface Clue {
  direction: Direction;
  number: number;
  text: string;
}

export interface Candidate {
  word: string;
  senseLabel: string | null;
  source: CandidateSource;
}

export interface ThesaurusResults {
  candidates: Candidate[];
  truncated: boolean;
  totalBeforeLimit: number;
}

export interface Thesaurus {
  open: boolean;
  query: string;
  status: string | null;
  entryLabel: string;
  length: number | null;
  pattern: string;
  results: ThesaurusResults | null;
}

export interface Notice {
  name: string;
  text: string;
}

export interface UiState {
  phase: Phase;
  seed: number;
  puzzleId: string;
  rows: number;
  cols: number;
  cursor: Cursor;
  direction: Direction;
  helped: boolean;
  autoAdvance: boolean;
  elapsedMs: number;
  cells: Cell[];
  clues: Clue[];
  thesaurus: Thesaurus;
  notices: Notice[];
}

export type ActionDto =
  | { type: 'newPuzzle'; seed?: number }
  | { type: 'navigate'; dir: NavDir }
  | { type: 'nextEntry' }
  | { type: 'prevEntry' }
  | { type: 'toggleDirection' }
  | { type: 'setCursor'; row: number; col: number }
  | { type: 'typeLetter'; letter: string }
  | { type: 'backspace' }
  | { type: 'delete' }
  | { type: 'checkLetter' }
  | { type: 'checkWord' }
  | { type: 'checkPuzzle' }
  | { type: 'revealLetter' }
  | { type: 'revealWord' }
  | { type: 'revealPuzzle' }
  | { type: 'thesaurusOpen' }
  | { type: 'thesaurusClose' }
  | { type: 'thesaurusQuery'; query: string }
  | { type: 'thesaurusPick'; word: string }
  | { type: 'thesaurusSetFilter'; name: string; value: boolean };
