import { describe, expect, it } from 'vitest';
import { elapsedSince, formatElapsed } from './clock';

describe('formatElapsed', () => {
  it('formats 724000 ms as 12:04', () => {
    expect(formatElapsed(724000)).toBe('12:04');
  });

  it('uses total minutes and zero-pads seconds', () => {
    expect(formatElapsed(0)).toBe('0:00');
    expect(formatElapsed(999)).toBe('0:00');
    expect(formatElapsed(1000)).toBe('0:01');
    expect(formatElapsed(59999)).toBe('0:59');
    expect(formatElapsed(60000)).toBe('1:00');
    expect(formatElapsed(5_400_000)).toBe('90:00');
    expect(formatElapsed(Number.NaN)).toBe('0:00');
  });
});

describe('elapsedSince', () => {
  it('adds time since the payload only while playing', () => {
    expect(elapsedSince(724_000, 1_000, 3_000, true)).toBe(726_000);
    expect(elapsedSince(724_000, 1_000, 3_000, false)).toBe(724_000);
    expect(elapsedSince(724_000, 5_000, 1_000, true)).toBe(724_000);
  });
});
