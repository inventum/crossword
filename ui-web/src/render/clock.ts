/** Toolbar clock. 724000 ms is 12:04. Minutes are not wrapped into hours. */

/** Formats a duration as m:ss. */
export function formatElapsed(ms: number): string {
  const whole = Number.isFinite(ms) ? Math.max(0, Math.floor(ms)) : 0;
  const totalSeconds = Math.floor(whole / 1000);
  const minutes = Math.floor(totalSeconds / 60);
  const seconds = totalSeconds % 60;
  return `${minutes}:${seconds.toString().padStart(2, '0')}`;
}

/**
 * Play clock shown from one payload.
 * While `playing` is true, adds the time since `baseAt`. A negative jump stays at the base.
 */
export function elapsedSince(baseMs: number, baseAt: number, now: number, playing: boolean): number {
  const base = Number.isFinite(baseMs) ? Math.max(0, baseMs) : 0;
  if (!playing) return base;
  const delta = Number.isFinite(now) && Number.isFinite(baseAt) ? Math.max(0, now - baseAt) : 0;
  return base + delta;
}
