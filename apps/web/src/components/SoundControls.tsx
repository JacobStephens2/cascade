import type { SoundSnapshot } from "../core/types";

type Scene = Omit<SoundSnapshot, "live">;

interface SoundControlsProps {
  sound: SoundSnapshot;
  liveWorks: boolean;
  /** A pointer or the focus has reached the switch. */
  onNearLive: () => void;
  onToggleLive: (live: boolean) => void;
  onScene: (scene: Scene) => void;
}

const SLIDERS: { key: keyof Scene; label: string }[] = [
  { key: "height", label: "Height" },
  { key: "distance", label: "Distance" },
  { key: "rain", label: "Rain" },
];

/** The switch between the recording and the live waterfall, and its scene. */
export function SoundControls({
  sound,
  liveWorks,
  onNearLive,
  onToggleLive,
  onScene,
}: SoundControlsProps) {
  const { live, ...scene } = sound;
  return (
    <section className="sound-controls" aria-label="Sound">
      <label
        className="sound-controls__switch"
        onPointerEnter={onNearLive}
        onFocus={onNearLive}
      >
        <span>
          <span className="sound-controls__name">Live waterfall</span>
          <span className="sound-controls__hint" id="live-hint">
            {live && !liveWorks
              ? "Not available here, so the recording plays."
              : "Made as you listen."}
          </span>
        </span>
        <input
          type="checkbox"
          role="switch"
          aria-label="Live waterfall"
          aria-describedby="live-hint"
          checked={live}
          onChange={(e) => onToggleLive(e.target.checked)}
        />
      </label>

      {live && liveWorks && (
        <div className="sound-controls__scene">
          {SLIDERS.map(({ key, label }) => (
            <div className="sound-controls__slider" key={key}>
              <label className="sound-controls__label" htmlFor={`scene-${key}`}>
                <span>{label}</span>
                <span className="sound-controls__value" aria-hidden>
                  {scene[key]}%
                </span>
              </label>
              <input
                id={`scene-${key}`}
                type="range"
                min={0}
                max={100}
                step={1}
                value={scene[key]}
                style={{ ["--pct" as string]: `${scene[key]}%` }}
                onChange={(e) =>
                  onScene({ ...scene, [key]: Number(e.target.value) })
                }
              />
            </div>
          ))}
        </div>
      )}
    </section>
  );
}
