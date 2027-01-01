"""python fit.py RECORDING OUT [ROUNDS] [SECONDS]

First fit: tone, movement and clicks. Plays the engine, passes it through the
recording's own coder, compares, corrects, and goes round again."""
import sys

import numpy as np

import water as w

RECORDING, OUT = sys.argv[1], sys.argv[2]
ROUNDS = int(sys.argv[3]) if len(sys.argv) > 3 else 10
SECONDS = int(sys.argv[4]) if len(sys.argv) > 4 else 400

real = w.load(RECORDING)
tone = w.Tone(real)
real_moves, real_clicks = w.movement(real), w.clicks(real)

# Half the measured movement is only noise being noise.
moves = w.possible(0.5 * real_moves)
level = np.full(len(w.DROPLET_HZ), -35.0)
steep = np.full(len(level), 4.0)
model = tone.tables()

for k in range(ROUNDS + 1):
    model["surge"], model["sway"] = (w.patterns(m, r) for m, r in zip(moves, real_moves))
    model["splashes"] = np.array(w.SPLASHES, float)
    model["droplets"] = np.c_[w.DROPLET_HZ, w.DROPLET_RATE, w.DROPLET_CYCLES, level, steep]
    w.save(model, OUT)
    if k == ROUNDS:
        break
    raw = w.render(model, SECONDS, 40 + k, OUT)
    made = w.coded(raw)
    made_moves, made_clicks = w.movement(made), w.clicks(made)
    often = lambda c, a, b: np.log(c[:, a:b].sum(1) + 0.02)
    small = often(real_clicks, 1, 5) - often(made_clicks, 1, 5)
    large = often(real_clicks, 5, 8) - often(made_clicks, 5, 8)
    power = lambda m: np.trace(m, axis1=2, axis2=3)
    off = power(made_moves) / power(real_moves) - 1
    print(f"round {k}: movement off by {100 * abs(off).mean():.0f}%, clicks by {abs(small).mean():.2f}", flush=True)
    s = max(0.6 / (1 + 0.25 * k), 0.15)
    level += np.clip(1.5 * s * small, -2, 2)
    steep = np.clip(steep * np.exp(-np.clip(0.2 * s * (large - small), -0.2, 0.2)), 2, 9)
    tone.correct(model, raw)
    moves = w.possible(moves + 1.2 * s * (real_moves - made_moves))
