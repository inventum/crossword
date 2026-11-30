import type { ActionDto } from '../types';

/** Structural key event. The stub binds nothing. */
export interface KeyLike {
  key: string;
  ctrlKey: boolean;
  metaKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
  isComposing: boolean;
  repeat: boolean;
}

export function keyToAction(_event: KeyLike): ActionDto | null {
  return null;
}
