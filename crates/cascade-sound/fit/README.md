# Fitting the waterfall

These scripts make the engine's two models: the far one, `src/falls.rs`, from
`assets/The_Falls.ogg`, and the near one, `src/water.rs`, from middle values
over many recordings of heavy water. They need Python with numpy and scipy,
and `ffmpeg` with Vorbis on the path.

```sh
cargo build --release -p cascade-sound --example render
cd crates/cascade-sound/fit
REC=../../../assets/The_Falls.ogg
python fit.py $REC first.json                # a few minutes
python refine.py $REC first.json falls.json  # about 20 minutes
python near.py falls.json near.json          # a few minutes
python top.py falls.json top.json            # at once
python match.py $REC top.json far.json       # under a minute
python - <<END
import water
water.to_rust(water.read("far.json"), "FALLS", "Fitted to \`assets/The_Falls.ogg\`.", "../src/falls.rs")
water.to_rust(water.read("near.json"), "WATER", "Heavy water in general, set by \`fit/near.py\`.", "../src/water.rs")
END
cargo test --release -p cascade-sound
```

- `fit.py` measures the tone, how bands move together and how often single
  clicks stand out. It then plays the engine, compares, corrects and repeats.
- `refine.py` starts from there and works by least squares on the measures in
  `watermetrics.py`: movement by band and speed, peaks, transients, and how
  bands move together.
- `near.py` holds the goals for heavy water in general, as plain numbers, and
  fits the near model to them. Change the numbers to change the water.
- `top.py` calms the far model above 5 kHz, which sounded tinny turned up:
  quieter droplets, a top that swells together, and the same sound in both
  ears, because a droplet in only one crackled.
- `match.py` gives the far model the tone of the recording as it plays. The
  live waterfall starts there: height 50, distance 100, no rain.
- `water.py` holds what they share.

Things worth knowing:

- The recording is a coded file, so made sound goes through the same coder
  before any comparison. The coder's marks then cancel out and stay out of the
  model. Tone is set half way between the two.
- The recording is nearly empty above 11 kHz and nearly mono above 7 kHz.
  Both are the coder's doing. Up to `match.py` the model carries on gently
  above 10.5 kHz and stays wide; `match.py` then follows the recording in the
  far model only. The highest splash band can't be fitted from this recording: the
  numbers were set from another one, and should be refitted from our own.
- The level from 9 to 10.5 kHz follows the recording, so it includes some of
  the coder's roll-off.
- `score/` measures any made sound: `score.py` against one recording, and
  `measure.py` against the goals for real water in `TARGETS.md`.
- Runs are repeatable, but starting again lands near the shipped numbers, not
  on them: those were refined over several passes.
