"""python top.py IN OUT

Calms the top of the far model, where refine.py leaves droplets too loud and
too short, splashes that sputter, and movement in one ear without the other.
In the recording the top is smooth, nearly the same in both ears, and silent
above 11 kHz: a short droplet spills into that silence and is heard as a click
in the middle. The numbers were fitted to the sound as it leaves the engine, by
movement and peaks above 6 kHz. Hardly touches anything below 4 kHz. Run once,
before match.py; IN may be a `.rs` file."""
import sys

import numpy as np

import water as w

# The droplets from 5.5 kHz up: pitch, rate, cycles, level, steepness. Shorter
# ones, or a higher one, would spill past 11 kHz.
DROPLETS = [
    (5500, 8, 3, -36.58, 9),
    (6500, 12, 6, -44.48, 9),
    (7500, 15, 6, -36.78, 9),
    (8500, 15, 6, -41.83, 9),
    (8900, 15, 6, -39.16, 9),
]
# The first splash band without splashes.
DRY = 8
FROM = 17
# From here up the ears hear the same.
JOINED = 20
# All the movement of those bands, by speed.
MOVES = np.array(
    [
        [0.016, 0.016, 0.018, 0.020],
        [0.007, 0.009, 0.005, 0.002],
        [0.019, 0.060, 0.042, 0.104],
        [0.010, 0.010, 0.010, 0.010],
        [0.026, 0.029, 0.003, 0.003],
    ]
)
# Share of it that the whole top does together.
TOGETHER = 0.8


def main():
    source, out = sys.argv[1:3]
    m = w.from_rust(source) if source.endswith(".rs") else w.read(source)
    m["droplets"][5:] = DROPLETS
    m["splashes"][DRY:, 3] = 0
    for way in ("surge", "sway"):
        m[way][0][FROM:] *= 0.55
        m[way][:, JOINED:] = 0
    # The last pattern becomes the swell of the top.
    m["surge"][:, JOINED:, 4] = TOGETHER * MOVES
    m["surge"][:, JOINED:, 5] = np.sqrt(1 - TOGETHER**2) * MOVES
    w.save(m, out)


if __name__ == "__main__":
    main()
