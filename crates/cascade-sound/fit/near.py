"""python near.py FALLS.json OUT [ROUNDS]

The near end of the distance slider: heavy water in general, not one place.
The goals are middle values over many recordings of falls, rivers and torrents,
so no single recording is fitted. Least squares on tone, movement, how much
neighbouring octaves swell together, and peaks."""
import os

os.environ.setdefault("OMP_NUM_THREADS", "1")
import sys
from multiprocessing import Pool

import numpy as np
from scipy import ndimage, signal

import water as w

BASE, OUT = sys.argv[1], sys.argv[2]
ROUNDS = int(sys.argv[3]) if len(sys.argv) > 3 else 4
SECONDS = 60

EDGES = 88.4 * 2.0 ** np.arange(7)
OCTAVES = [*zip(EDGES, [*EDGES[1:], 10_500])]
SOS = [signal.butter(4, b, "band", fs=w.RATE, output="sos") for b in OCTAVES]

# Octaves from 88 Hz to 10.5 kHz: share of the energy in decibels. The bass is
# left fuller than the middle recording, for comfort.
TONE = np.array([-19, -11.5, -7.8, -6, -7, -9, -13.5])
# From 354 Hz up: spread of the level in decibels at 0.5-4 and 4-16 changes a
# second, peak height in decibels, and jumps of 6 dB a second.
SLOW = np.array([0.73, 0.56, 0.45, 0.40, 0.37])
MID = np.array([1.25, 0.95, 0.72, 0.61, 0.52])
PEAK = np.array([11.0, 10.9, 10.9, 11.3, 11.5])
JUMPS = np.array([0.30, 0.10, 0.07, 0.03, 0.02])
# Likeness of swells in neighbouring octaves, two apart, and neighbours faster
# than four a second.
SHARED = np.array([0.45, 0.32, 0.22])
# Likeness of left and right, set directly.
ALIKE_HZ = [60, 200, 400, 850, 1800, 3000, 10_000]
ALIKE = [0.94, 0.88, 0.80, 0.60, 0.45, 0.36, 0.33]
# How much each goal may be missed by.
SLACK = np.r_[SLOW * 0.08, MID * 0.06, np.full(5, 0.2), np.full(5, 0.7), [0.05, 0.05, 0.03]]

# Settings: movement at five points across the range and five speeds, shared
# part of it, reach of a swell in octaves, and splashes at the same points.
POINTS = np.log2(np.array([120, 500, 1000, 2000, 4000, 9000]))
MIDDLES = np.log2((np.exp(np.linspace(np.log(1 + 0.00437 * 80), np.log(1 + 0.00437 * 11_000), w.BANDS)) - 1) / 0.00437)
SPLASH_HZ = [250, 400, 630, 1000, 1500, 2200, 3200, 4500, 6000, 7700, 9800, 14000]
# An earlier answer; any sensible start ends close by.
START = np.log(
    np.concatenate(
        [
            # Movement in nepers, each speed across the points.
            [0.032, 0.042, 0.036, 0.042, 0.036, 0.048],
            [0.07, 0.032, 0.031, 0.038, 0.024, 0.033],
            [0.059, 0.055, 0.037, 0.035, 0.023, 0.031],
            [0.106, 0.212, 0.152, 0.065, 0.061, 0.053],
            [0.123, 0.18, 0.255, 0.091, 0.097, 0.075],
            # Reach of a swell, slow and fast.
            [9.01, 1.99],
            # Splashes from the second point on: share, how many a second, and
            # their spread in loudness.
            [0.052, 0.047, 0.044, 0.05, 0.042],
            [1.34, 1.82, 0.863, 0.703, 0.408],
            [1.5],
        ]
    )
)


def measures(x):
    """The goals above, from one side of a sound."""
    m = x[:, 0].astype(float)
    f, p = signal.welch(m, w.RATE, nperseg=4096)
    tone = np.array([p[(f >= a) & (f < b)].sum() for a, b in OCTAVES])
    tone = 10 * np.log10(tone / tone.sum())
    levels, slow, mid, peak, jumps = [], [], [], [], []
    for sos in SOS[2:]:
        y = signal.sosfilt(sos, m)[4800:]
        level = 10 * np.log10((y[: len(y) // 480 * 480].reshape(-1, 480) ** 2).mean(1) + 1e-16)
        levels.append(level)
        d = level - ndimage.median_filter(level, 301, mode="nearest")
        power, speed = abs(np.fft.rfft(d - d.mean())) ** 2, np.fft.rfftfreq(len(d), 0.01)
        spread = lambda a, b: np.sqrt(2 * power[(speed >= a) & (speed < b)].sum()) / len(d)
        slow.append(spread(0.5, 4))
        mid.append(spread(4, 16))
        size = abs(signal.hilbert(y))
        peak.append(20 * np.log10(np.quantile(size, 0.999) / np.median(size)))
        over = d > 6
        jumps.append((over[1:] & ~over[:-1]).sum() / (len(d) * 0.01))
    levels = np.array(levels)
    calm = signal.sosfiltfilt(signal.butter(2, 4, fs=100, output="sos"), levels, axis=1)
    swell = calm - ndimage.uniform_filter1d(calm, 401, axis=1)
    c, quick = np.corrcoef(swell), np.corrcoef(levels - calm)
    shared = [np.diagonal(c, 1).mean(), np.diagonal(c, 2).mean(), np.diagonal(quick, 1).mean()]
    # Jumps on a scale where one more matters less when there are many.
    return tone, np.r_[slow, mid, peak, np.log(np.array(jumps) + 0.05), shared]


GOAL = np.r_[SLOW, MID, PEAK, np.log(JUMPS + 0.05), SHARED]


def build(base, tone, p):
    m = {k: v.copy() for k, v in base.items()}
    for name, hz in (("low", w.LOW_HZ), ("high", w.HIGH_HZ)):
        level = tone_at(tone, hz)
        alike = np.interp(np.log2(np.maximum(hz, 1)), np.log2(ALIKE_HZ), ALIKE)
        m[name] = np.c_[level, level, alike, 0 * alike]
    size = np.exp(p[:30].reshape(5, 6))
    gap = abs(MIDDLES[:, None] - MIDDLES)
    for s in range(w.SPEEDS):
        each = np.array(np.interp(MIDDLES, POINTS, size[s]))
        reach = np.exp(p[30] if s < 3 else p[31])
        cover = np.exp(-gap / reach) * np.outer(each, each)
        v, u = np.linalg.eigh(cover)
        # The strongest patterns, all pointing the same way, and what is left.
        joint = (u[:, -w.PATTERNS :] * np.sqrt(np.maximum(v[-w.PATTERNS :], 0)))[:, ::-1]
        joint *= np.where(joint.sum(0) < 0, -1, 1)
        alone = np.sqrt(np.maximum(np.diag(cover) - (joint**2).sum(1), 0))
        rows = np.c_[joint, alone]
        # Most of it is in both ears.
        m["surge"][s], m["sway"][s] = rows * 0.85**0.5, rows * 0.15**0.5
    at = np.clip(np.log2(SPLASH_HZ), POINTS[1], POINTS[-1])
    m["splashes"][:, 0] = np.clip(np.exp(np.interp(at, POINTS[1:], p[37:42])), 0.5, 200)
    m["splashes"][:, 1] = np.interp(np.log2(SPLASH_HZ), [8, 13], [22, 8])
    m["splashes"][:, 2] = np.clip(np.exp(p[42]), 0.3, 1.5)
    m["splashes"][:, 3] = np.minimum(np.exp(np.interp(at, POINTS[1:], p[32:37])), 0.4)
    # Droplets, no louder against the water than in the recording.
    was = np.interp(m["droplets"][:, 0], w.HIGH_HZ, base["high"][:, 0])
    m["droplets"][:, 3] += tone_at(tone, m["droplets"][:, 0]) - was - 4
    return m


def tone_at(tone, hz):
    """A smooth line through the octaves, falling away on either side."""
    at = np.log2(np.maximum(hz, 8))
    middle = np.log2(EDGES * 2**0.5)
    line = np.interp(at, middle, tone)
    knots = np.array([-0.4, 0, 0.4])
    line = np.mean([np.interp(at + k, middle, tone) for k in knots], 0)
    return line + 9 * np.minimum(at - middle[0], 0) - 8 * np.maximum(at - middle[-1], 0)


def play(job):
    base, tone, p, seed, name = job
    path = f"{OUT}.{name}"
    model = build(base, tone, p)
    x = w.render(model, SECONDS, seed, path, scene=(0.5, 0.45, 0), near=path)
    os.remove(path)
    return measures(x)


def main():
    base, p = w.read(BASE), START.copy()
    # Decibels per hertz for the wanted shares.
    width = np.array([b - a for a, b in OCTAVES])
    tone = TONE - 10 * np.log10(width) - 25
    with Pool(3) as pool:
        for k in range(ROUNDS + 1):
            seeds = [100 * i + k for i in range(1, 7)]
            now = pool.map(play, [(base, tone, p, s, f"seed{s}") for s in seeds], 1)
            tone += TONE - np.mean([t for t, _ in now], 0)
            got = np.mean([g for _, g in now], 0)
            error = (got - GOAL) / SLACK
            print(f"round {k}: {error @ error:.1f}", got.round(2).tolist(), flush=True)
            w.save(build(base, tone, p), OUT)
            if k == ROUNDS:
                break
            step = 0.25
            trials = [(base, tone, p + step * e, s, f"t{i}s{s}") for i, e in enumerate(np.eye(len(p))) for s in seeds[:2]]
            there = np.array([g for _, g in pool.imap(play, trials)]).reshape(len(p), 2, -1).mean(1)
            here = np.mean([g for _, g in now[:2]], 0)
            slope = ((there - here) / step / SLACK).T
            pull = slope.T @ error + 0.15 * (p - START)
            p -= np.clip(np.linalg.solve(slope.T @ slope + 2 * np.eye(len(p)), pull), -0.5, 0.5)


if __name__ == "__main__":
    main()
