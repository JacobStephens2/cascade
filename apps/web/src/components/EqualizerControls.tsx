import { EQ_BANDS, EQ_RANGE_DB } from "../audio/Equalizer";

interface EqualizerControlsProps {
  /** Decibels, one for each band. */
  gains: readonly number[];
  onChange: (gains: number[]) => void;
}

const pitch = (hz: number) => (hz < 1000 ? `${hz}` : `${hz / 1000}k`);
const decibels = (db: number) => (db > 0 ? `+${db}` : `${db}`.replace("-", "−"));
const percent = (db: number) => 50 + (50 * db) / EQ_RANGE_DB;

/** Sliders that shape the tone of the live waterfall, deep to airy. */
export function EqualizerControls({ gains, onChange }: EqualizerControlsProps) {
  const isFlat = gains.every((db) => db === 0);
  return (
    <div className="equalizer" role="group" aria-label="Equalizer">
      <div className="equalizer__head">
        <span className="sound-controls__label">Equalizer</span>
        <button
          type="button"
          className="equalizer__reset"
          disabled={isFlat}
          onClick={() => onChange(gains.map(() => 0))}
        >
          Reset
        </button>
      </div>
      <div className="equalizer__bands">
        {EQ_BANDS.map((band, i) => {
          const at = percent(gains[i]);
          return (
            <label className="equalizer__band" key={band.name}>
              <span className="equalizer__value" aria-hidden>
                {decibels(gains[i])}
              </span>
              <input
                type="range"
                min={-EQ_RANGE_DB}
                max={EQ_RANGE_DB}
                step={1}
                value={gains[i]}
                aria-label={`${band.name}, ${band.hz} hertz`}
                aria-valuetext={`${gains[i]} decibels`}
                aria-orientation="vertical"
                style={{
                  ["--from" as string]: `${Math.min(at, 50)}%`,
                  ["--to" as string]: `${Math.max(at, 50)}%`,
                }}
                onChange={(e) =>
                  onChange(
                    gains.map((db, j) => (j === i ? Number(e.target.value) : db)),
                  )
                }
              />
              <span className="equalizer__name" aria-hidden>
                {band.name}
              </span>
              <span className="equalizer__hz" aria-hidden>
                {pitch(band.hz)}
              </span>
            </label>
          );
        })}
      </div>
    </div>
  );
}
