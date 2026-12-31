# Targets: what makes it water, not noise

Do these in order. Each table gives the middle value and the range that covers 8 in 10 recordings.

- **Open target**: 7 recordings of heavy water, used only to measure. They are not in this repository. Aim inside this range.
- **Check group**: 12 other heavy-water recordings, for confirmation only. They mostly agree; differences are noted.
- **Noise**: noise given the tone of each open recording. **v2** and **m**: the two earlier engines that were combined into this one, middle of the dry settings.
- Measure your own files with `python3 measure.py FILE_OR_DIR`.

## 1. Tone: far less bass, more top

This decides what the taggers hear. Share of energy per octave, dB:

| Octave band, Hz | **Open target** | Check group | Noise | The_Falls | v2 | m |
|---|---|---|---|---|---|---|
| 88-177 | -23 (-30 to -8) | -20 (-36 to -6) | -23 | -6 | -5 | -5 |
| 177-354 | -12 (-13 to -8) | -12 (-22 to -8) | -12 | -8 | -7 | -8 |
| 354-707 | -8 (-9 to -7) | -9 (-13 to -5) | -8 | -7 | -7 | -8 |
| 707-1,414 | -6 (-9 to -4) | -7 (-8 to -5) | -6 | -8 | -8 | -8 |
| 1,414-2,828 | -7 (-10 to -5) | -7 (-9 to -4) | -7 | -9 | -10 | -10 |
| 2,828-5,657 | -9 (-14 to -7) | -9 (-13 to -6) | -9 | -12 | -12 | -12 |
| 5,657-10,500 | -14 (-21 to -9) | -13 (-19 to -8) | -14 | -15 | -15 | -15 |

- Changing only the tone of The_Falls to the open middle moved the taggers from noise to water (0.13 against 0.74 became 0.49 against 0.10 on one). All 8 engine files tried (settings 1, 3, 5 and 8 of v2 and m) flipped too.
- Movement still counts: noise with the right tone reads as water in 63% of tagger readings, real water in 83%.
- The two lowest octaves vary by over 20 dB between recordings, and microphones or app makers may have cut them. A bassy waterfall is not wrong; the taggers just rarely call it water. Offer it as a setting.

## 2. Shared surges: the biggest gap in movement

When one octave swells, its neighbours swell with it. Correlation of band level, 0.25-4 changes a second, 354 Hz and up (0 = unrelated):

| Measure | **Open target** | Check group | Noise | The_Falls | v2 | m |
|---|---|---|---|---|---|---|
| Neighbouring octaves | 0.46 (0.23 to 0.94) | 0.42 (0.29 to 0.94) | 0.12 | 0.15 | 0.16 | 0.10 |
| Two octaves apart | 0.33 (0.11 to 0.92) | 0.23 (0.10 to 0.92) | 0.02 | 0.02 | 0.06 | -0.03 |
| Neighbouring octaves, faster than 4 a second | 0.20 (0.15 to 0.44) | 0.26 (0.16 to 0.80) | 0.10 | 0.13 | 0.11 | 0.09 |

Both engines sit near noise. Values near 0.9 may be whole-level changes in a recording, such as wind or fades, so aim for 0.3 to 0.5. Drive neighbouring bands from a common slow source that fades with distance in frequency.

## 3. Movement in each band

Spread of the band's level in dB. Noise already has some, so aim at the gap above it:

| Band and speed | **Open target** | Check group | Noise | The_Falls | v2 | m |
|---|---|---|---|---|---|---|
| 354-707 Hz, 0.5-4 a second | 0.69 (0.67 to 0.85) | 0.78 (0.63 to 0.97) | 0.58 | 0.64 | 0.67 | 0.63 |
| 354-707 Hz, 4-16 a second | 1.21 (1.11 to 1.44) | 1.30 (1.14 to 1.54) | 1.08 | 1.13 | 1.15 | 1.13 |
| 707-1,414 Hz, 0.5-4 a second | 0.54 (0.47 to 0.63) | 0.58 (0.51 to 0.77) | 0.42 | 0.45 | 0.54 | 0.46 |
| 707-1,414 Hz, 4-16 a second | 0.91 (0.79 to 0.97) | 1.01 (0.87 to 1.15) | 0.78 | 0.79 | 0.85 | 0.80 |
| 1,414-2,828 Hz, 0.5-4 a second | 0.42 (0.38 to 0.59) | 0.48 (0.38 to 0.69) | 0.31 | 0.36 | 0.40 | 0.36 |
| 1,414-2,828 Hz, 4-16 a second | 0.66 (0.58 to 0.86) | 0.79 (0.62 to 1.08) | 0.56 | 0.61 | 0.61 | 0.61 |
| 2,828-5,657 Hz, 0.5-4 a second | 0.40 (0.33 to 0.60) | 0.40 (0.35 to 0.61) | 0.23 | 0.29 | 0.35 | 0.29 |
| 2,828-5,657 Hz, 4-16 a second | 0.57 (0.44 to 0.87) | 0.67 (0.48 to 0.76) | 0.42 | 0.48 | 0.55 | 0.49 |
| 5,657-10,500 Hz, 0.5-4 a second | 0.38 (0.29 to 0.64) | 0.34 (0.29 to 0.63) | 0.18 | 0.27 | 0.36 | 0.31 |
| 5,657-10,500 Hz, 4-16 a second | 0.51 (0.38 to 0.97) | 0.53 (0.39 to 0.83) | 0.33 | 0.45 | 0.53 | 0.50 |

The gap is largest above 2,800 Hz. The judge puts about half of its weight on measures above 4,000 Hz; the biggest share of that is movement, mostly at 2-16 changes a second.

## 4. Splashes: small and rare

Peak height is the loudest thousandth of the band over its middle. A jump is a 10 ms burst 6 dB over the local middle:

| Measure | **Open target** | Check group | Noise | The_Falls | v2 | m |
|---|---|---|---|---|---|---|
| 354-707 Hz, peak height, dB | 10.6 (10.1 to 11.6) | 11.5 (10.3 to 12.7) | 9.9 | 10.2 | 10.1 | 10.0 |
| 707-1,414 Hz, peak height, dB | 10.5 (10.1 to 10.9) | 11.7 (10.4 to 12.9) | 9.9 | 10.1 | 10.1 | 10.2 |
| 1,414-2,828 Hz, peak height, dB | 10.5 (10.1 to 12.3) | 11.5 (10.8 to 13.6) | 10.0 | 10.1 | 10.1 | 10.2 |
| 2,828-5,657 Hz, peak height, dB | 11.0 (10.2 to 14.0) | 11.9 (10.6 to 12.8) | 10.0 | 10.3 | 10.3 | 10.3 |
| 5,657-10,500 Hz, peak height, dB | 11.3 (10.4 to 16.1) | 11.9 (10.5 to 16.0) | 9.9 | 10.5 | 10.4 | 11.9 |
| 354-707 Hz, jumps a second | 0.23 (0.06 to 1.00) | 0.40 (0.15 to 1.59) | 0.03 | 0.03 | 0.08 | 0.06 |
| 707-1,414 Hz, jumps a second | 0.04 (0.02 to 0.26) | 0.20 (0.02 to 0.68) | 0.00 | 0.00 | 0.00 | 0.00 |
| 1,414-2,828 Hz, jumps a second | 0.02 (0.00 to 0.29) | 0.15 (0.03 to 0.58) | 0.00 | 0.00 | 0.00 | 0.00 |
| 2,828-5,657 Hz, jumps a second | 0.03 (0.00 to 0.49) | 0.03 (0.00 to 0.18) | 0.00 | 0.00 | 0.00 | 0.00 |
| 5,657-10,500 Hz, jumps a second | 0.00 (0.00 to 0.98) | 0.02 (0.00 to 1.06) | 0.00 | 0.00 | 0.00 | 0.01 |

- Heavy water has a jump in a given band every few seconds to every minute, not many a second. Settings close to the water may go higher: open streams reach 2 to 6 a second.
- Bursts of 10 dB are rarer still: under 0.1 a second in every band of the open group's range.
- The check group has higher peaks from 354 to 2,828 Hz, so aim for the upper half of the open range there. Both engines are near noise.
- Settings 6 and 7 (rain) of v2 pass 15 dB peaks at 4 kHz. That is above heavy water and within what open streams do.

## 5. Pitched bubbles: not needed for heavy water

Clear tones 10 dB over their neighbours lasting 40 ms or more:

| Pitched lines a second | **Open target** | Check group | Noise | The_Falls | v2 | m |
|---|---|---|---|---|---|---|
| 300-1,000 Hz | 0.02 (0.00 to 0.06) | 0.03 (0.00 to 0.08) | 0.00 | 0.03 | 0.03 | 0.00 |
| 1,000-3,000 Hz | 0.00 (0.00 to 0.05) | 0.01 (0.00 to 0.07) | 0.00 | 0.07 | 0.01 | 0.00 |
| 3,000-8,000 Hz | 0.03 (0.03 to 0.11) | 0.06 (0.02 to 0.15) | 0.02 | 0.07 | 0.04 | 0.00 |

These are too rare to matter, and The_Falls has as many as the others. Shorter bubbles would not show here. They may matter for streams.

## How far to trust this

- Seven open recordings is a small group with unknown processing.
- The effect of tone was tested directly. Sections 2 to 5 are differences between real water and noise; no test yet shows that fixing each one lowers the judge's score.
- No listener has checked any of it. Passing the taggers is easy with tone alone, so it proves little.
