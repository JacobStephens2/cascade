"""python match.py RECORDING IN OUT [ROUNDS]

Last step for the far model: give it the tone of the recording as it plays,
coder's marks and all. The other steps leave those out, so that the near model
is open water; the far one is there to sound like the recording. So its sides
become alike above 6 kHz, and it ends at 11 kHz. IN may be the shipped
`falls.rs`. Needs no Vorbis coder, and takes under a minute."""
import os
import sys
from concurrent.futures import ThreadPoolExecutor

import numpy as np

import water as w

SEEDS, SECONDS = 6, 200
# Silence, as far as the engine is concerned.
FLOOR_DB = -125
# The usual difference between the ears above 6 kHz, as a share of the average.
PATCHES = 0.3


def tables(x):
    f, a, b, c = w.cross(x)
    # Evening out the likeness would blur the edge where the sides join.
    c = np.where(f < 5000, w.shared(f, c), c)
    return {name: w.rows(f, a, b, c, hz) for name, hz in (("low", w.LOW_HZ), ("high", w.HIGH_HZ))}


def main():
    recording, source, out = sys.argv[1:4]
    rounds = int(sys.argv[4]) if len(sys.argv) > 4 else 4
    model = w.from_rust(source) if source.endswith(".rs") else w.read(source)
    wanted = tables(w.load(recording))
    # What differs between the ears up there comes in short patches. Aim for how
    # much there usually is, not for the average.
    patchy = w.HIGH_HZ > 6100
    wanted["high"][patchy, 2] = 1 - PATCHES * (1 - wanted["high"][patchy, 2])
    top, joined = w.HIGH_HZ > 9000, w.HIGH_HZ > 5000
    model["high"][top, :2] = np.maximum(wanted["high"][top, :2], FLOOR_DB)
    model["high"][joined, 2:] = wanted["high"][joined, 2:]
    model["high"][w.HIGH_HZ > 11_000, 2:] = 0

    def made(job):
        k, seed = job
        path = f"{out}.{seed}"
        sound = tables(w.render(model, SECONDS, 1000 * k + seed, path))
        os.remove(path)
        return sound

    for k in range(rounds):
        with ThreadPoolExecutor(SEEDS) as pool:
            sounds = list(pool.map(made, [(k, seed) for seed in range(SEEDS)]))
        for name, hz in (("low", w.LOW_HZ), ("high", w.HIGH_HZ)):
            off = wanted[name] - np.mean([s[name] for s in sounds], 0)
            heard = (hz > 20) & (wanted[name][:, 0] > FLOOR_DB + 20)
            print(f"round {k}, {name}: {np.sqrt((off[heard, :2] ** 2).mean()):.2f} dB off", flush=True)
            off = np.clip(off, [-3, -3, -0.2, -0.2], [3, 3, 0.2, 0.2])
            off[~heard] = 0
            if name == "low":
                off[:, :2] = np.c_[w.smooth(off[:, 0]), w.smooth(off[:, 1])]
            model[name] += 0.7 * off
            size = np.hypot(model[name][:, 2], model[name][:, 3])
            model[name][:, 2:] *= np.minimum(1, 0.9995 / (size + 1e-9))[:, None]
    w.save(model, out)


if __name__ == "__main__":
    main()
