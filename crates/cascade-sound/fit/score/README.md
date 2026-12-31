# DEV scorer: how far is our made water from a real recording?

    python3 score.py --made DIR_OR_WAV [--real WAV] [--json out.json]

Give it 2 to 5 minutes of made sound, stereo, 44.1 or 48 kHz (only the first 5 minutes of each file are read). `--real` defaults to The_Falls.ogg; point it at any other recording you have. Expect 20 to 40 s on a quiet machine, up to 2 minutes when others are busy.

**Reading it**
- **Ratio**: the made-to-real distance divided by the real-to-real distance, for the same length of sound. 1.0 means as close as two parts of the same recording. "real 95%" is the highest ratio that real parts reach 19 times in 20, so a figure under it is not evidence of a fault.
- Ratios grow with length, because longer samples show smaller faults. Compare only runs with the same "compared in N s stretches".
- **Movement table**: made minus real in dB. Minus means too smooth. Columns are changes per second. `*` is a ratio over 2, `.` is not measured.
- **Worst single measures** tell you what to fix first.
- **Classifier**: how often 5 s clips are told apart, tested on time blocks it was not trained on. 50% is the goal. It is much harsher than the ratios: 100% can mean one small steady fault.

**What it measures**: third-octave tone; envelope movement 0.5-200 Hz in 28 bands; peakiness (skew, kurtosis, peaks); links between bands; left/right links; fast jumps; texture (attack against decay, links between movement rates). Loudness is matched first. Nothing above 11 kHz counts, because The_Falls has nothing above about 12.5 kHz.

**Codec marks**: OGG and MP3 leave holes and pumping in quiet high bands. Measures that the real file's own codec shifts are set aside, so do not copy that. `--all` puts them back.

**For scale** (120 s, against The_Falls)

| Sound | Overall ratio | Classifier |
|---|---|---|
| Another part of The_Falls | 0.91 | 43-46% |
| The_Falls with 20% of its energy swapped for shaped noise | 1.10 | 64-65% |
| The same with 50% swapped | 1.38 | 99-100% |
| Shaped noise only | 1.71 | 100% |
| First trial, with movement | 1.99 | 100% |

**Limits**: The_Falls is itself built from loops of 53 to 102 s, so its parts are more alike than fresh water would be, and 1.0 is a strict target. Matching this one file is not the same as sounding real: a test against other recordings, and then real listeners, have the last word. No score here has been checked against listeners.

`make_controls.py` builds `controls/`: another part of The_Falls (should pass) and shaped or white noise (should fail).

`TARGETS.md` lists the numbers to aim at, and `measure.py` prints them for your files.
