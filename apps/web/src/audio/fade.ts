const STEPS = 12;

/**
 * Levels on the way from `from` to `to` (0–1) along a quarter sine. Two
 * unrelated sounds crossing this way keep the same loudness throughout, where
 * straight lines would dip in the middle.
 */
export function equalPowerLevels(from: number, to: number): number[] {
  const angle = (level: number) => Math.asin(Math.min(1, Math.max(0, level)));
  const start = angle(from);
  const end = angle(to);
  return Array.from({ length: STEPS }, (_, i) =>
    Math.sin(start + ((end - start) * (i + 1)) / STEPS),
  );
}

/**
 * Move `param` through `levels` in straight lines, evenly spaced, replacing
 * whatever ramp is under way.
 */
export function rampThrough(
  param: AudioParam,
  now: number,
  levels: number[],
  fadeMs: number,
): void {
  const from = Number.isFinite(param.value) ? param.value : 0;
  // cancelScheduledValues + setValueAtTime guards against overlapping ramps.
  param.cancelScheduledValues(now);
  param.setValueAtTime(from, now);
  levels.forEach((level, i) => {
    const at = now + (fadeMs / 1000) * ((i + 1) / levels.length);
    param.linearRampToValueAtTime(level, at);
  });
}
