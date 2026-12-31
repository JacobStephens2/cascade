"""python refine.py RECORDING IN OUT [ROUNDS] [SECONDS]

Second fit: least squares on what the scorer measures (watermetrics.py), over
how strongly each part of the range moves at each speed, how loud and how rare
the droplets are, and the gusts of splashes in the top. The random numbers stay fixed within a round, so small
changes show. Needs about 80 plays a round."""
import os

os.environ.setdefault("OMP_NUM_THREADS", "1")
import sys
from multiprocessing import Pool

import numpy as np

import water as w
import watermetrics as wm

RECORDING, IN, OUT = sys.argv[1:4]
ROUNDS = int(sys.argv[4]) if len(sys.argv) > 4 else 4
SECONDS = int(sys.argv[5]) if len(sys.argv) > 5 else 100

# Bands the strengths are set at, with straight lines between.
NODES = np.array([0, 3, 6, 9, 12, 14.5, 17, 19, 21, 23])
SPREAD = np.array([np.interp(np.arange(w.BANDS), NODES, row) for row in np.eye(len(NODES))])
MOVES = len(NODES) * w.SPEEDS
KINDS = len(w.DROPLET_HZ)
GUSTS = slice(8, 11)  # splash bands at 6 to 10 kHz: rate, length, spread, share of each
SPLASH = MOVES + 2 * KINDS
SIZE = SPLASH + 3 + 3
STEP = 0.12

family = np.array([n[0] for n in wm.names()])
label = [n[1] for n in wm.names()]
# The recording is empty just under 11 kHz, which upsets one measure.
judged = np.array(["speckle" not in l or "11000" not in l for l in label])
judged &= np.isin(family, ["modulation", "peakiness", "transient", "crossband", "texture"])


def measures(x):
    return np.array([wm.feats(c) for c in wm.clips(wm.to24(x), 5.0)])


def build(base, p):
    m = {k: v.copy() for k, v in base.items()}
    gain = np.exp(p[:MOVES].reshape(w.SPEEDS, -1) @ SPREAD)[:, :, None]
    m["surge"], m["sway"] = m["surge"] * gain, m["sway"] * gain
    m["droplets"][:, 3] += 8.686 * p[MOVES : MOVES + KINDS]
    m["droplets"][:, 4] = np.clip(m["droplets"][:, 4] * np.exp(p[MOVES + KINDS : SPLASH]), 2, 9)
    gusts = m["splashes"][GUSTS]
    gusts[:, :3] = np.clip(gusts[:, :3] * np.exp(2 * p[SPLASH : SPLASH + 3]), [1, 3, 0.1], [400, 80, 1.6])
    gusts[:, 3] = np.minimum(gusts[:, 3] * np.exp(2 * p[SPLASH + 3 :]), 0.5)
    return m


def play(job):
    base, p, seed, name = job
    path = f"{OUT}.{name}"
    x = w.coded(w.render(build(base, p), SECONDS, seed, path))
    os.remove(path)
    return measures(x)


def main():
    base, p = w.read(IN), np.zeros(SIZE)
    real = w.load(RECORDING)
    tone, wanted = w.Tone(real), measures(real)
    minutes = np.array([wanted[i : i + 12].mean(0) for i in range(0, len(wanted) - 11, 12)])
    # Judge every measure against how much it changes from minute to minute.
    noise = 2 * minutes.var(0, ddof=1)
    for f in set(family):
        noise[family == f] = np.maximum(noise[family == f], 0.1 * np.median(noise[family == f]))
    use = judged & ~wm.codec_marks(RECORDING)
    each = np.array([(use & (family == f)).sum() for f in family])
    weight = 1 / np.sqrt(noise * np.maximum(each, 1))
    pitch = np.where(family == "spectrum")[0]

    def off(f):
        shift = ((f.mean(0) - wanted.mean(0)) * weight)[use]
        drift = np.log(f[:, pitch].std(0) / wanted[:, pitch].std(0))
        return np.r_[shift, drift / np.sqrt(len(pitch))]

    with Pool(3) as pool:
        for k in range(ROUNDS):
            seeds = [100 * i + k for i in range(1, 4)]
            now = pool.map(play, [(base, p, s, f"seed{s}") for s in seeds], 1)
            error = np.mean([off(f) for f in now], 0)
            print(f"round {k}: {error @ error:.3f}", flush=True)
            trials = [(base, p + STEP * e, seeds[0], f"trial{i}") for i, e in enumerate(np.eye(SIZE))]
            slope = np.array([(off(f) - off(now[0])) / STEP for f in pool.imap(play, trials)]).T
            pull = slope.T @ error + 0.001 * p
            move = np.linalg.solve(slope.T @ slope + 0.004 * np.eye(SIZE), pull)
            p -= np.clip(move, -0.35, 0.35)
            w.save(build(base, p), OUT)
            print("  gusts", build(base, p)["splashes"][GUSTS].round(3).tolist(), flush=True)
    # Movement and droplets leave a little on the tone: put it right.
    model = build(base, p)
    for seed in range(3):
        tone.correct(model, w.render(model, 600, seed, OUT))
    w.save(model, OUT)


if __name__ == "__main__":
    main()
