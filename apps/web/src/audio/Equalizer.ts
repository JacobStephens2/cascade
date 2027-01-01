/** One slider of the equalizer. */
export interface EqBand {
  name: string;
  hz: number;
  type: "lowshelf" | "peaking" | "highshelf";
}

/** From the boom of the fall to the hiss of its spray, a little over an
 * octave apart. The two ends move everything beyond them. */
export const EQ_BANDS: readonly EqBand[] = [
  { name: "Deep", hz: 80, type: "lowshelf" },
  { name: "Low", hz: 200, type: "peaking" },
  { name: "Body", hz: 500, type: "peaking" },
  { name: "Mid", hz: 1200, type: "peaking" },
  { name: "Bright", hz: 3000, type: "peaking" },
  { name: "Air", hz: 7000, type: "highshelf" },
];

/** Decibels each slider goes up and down. */
export const EQ_RANGE_DB = 12;

export const FLAT: readonly number[] = EQ_BANDS.map(() => 0);

/** Decibels for every band, whatever was stored or passed. */
export function eqGains(value: unknown): number[] {
  const given = Array.isArray(value) ? value : [];
  return FLAT.map((flat, i) => {
    const db = given[i];
    if (typeof db !== "number" || !Number.isFinite(db)) return flat;
    return Math.max(-EQ_RANGE_DB, Math.min(EQ_RANGE_DB, db));
  });
}

/** A row of filters that leads to `out`. */
export class Equalizer {
  private readonly ctx: AudioContext;
  private readonly filters: BiquadFilterNode[];

  constructor(ctx: AudioContext, out: AudioNode, gains: readonly number[]) {
    this.ctx = ctx;
    this.filters = EQ_BANDS.map((band, i) => {
      const filter = ctx.createBiquadFilter();
      filter.type = band.type;
      filter.frequency.value = band.hz;
      filter.Q.value = 1; // Shelves ignore it.
      filter.gain.value = gains[i];
      return filter;
    });
    this.filters.forEach((f, i) => f.connect(this.filters[i + 1] ?? out));
  }

  get input(): AudioNode {
    return this.filters[0];
  }

  /** Glide to new levels, so that a moving slider doesn't click. */
  set(gains: readonly number[]): void {
    this.filters.forEach((f, i) =>
      f.gain.setTargetAtTime(gains[i], this.ctx.currentTime, 0.03),
    );
  }
}

/** Loudest sample the limiter still tells apart. */
const REACH = 4;
/** Samples below this pass untouched. */
const KNEE = 0.8;

/** Bends what would crackle at full volume; leaves everything else alone. */
export function limitedLevel(x: number): number {
  const size = Math.abs(x);
  if (size <= KNEE) return x;
  const room = 1 - KNEE;
  return Math.sign(x) * (KNEE + room * Math.tanh((size - KNEE) / room));
}

/** A soft limiter that leads to `out`, for boosts at full volume. */
export function makeLimiter(ctx: AudioContext, out: AudioNode): AudioNode {
  const points = 8193;
  const curve = new Float32Array(points);
  for (let i = 0; i < points; i++) {
    curve[i] = limitedLevel(((2 * i) / (points - 1) - 1) * REACH);
  }
  // A shaper takes -1 to 1, so scale down what may be louder.
  const fit = ctx.createGain();
  fit.gain.value = 1 / REACH;
  const shaper = ctx.createWaveShaper();
  shaper.curve = curve;
  fit.connect(shaper).connect(out);
  return fit;
}
