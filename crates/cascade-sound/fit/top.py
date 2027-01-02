"""python top.py IN OUT

Calms the top of the far model, where refine.py leaves single droplets too
loud, lets every band flicker by itself, and moves one ear without the other.
In the recording the top swells together and is the same in both ears, so a
droplet or a flicker that differs between them is heard as a crackle. The
numbers were fitted to the sound as it leaves the engine: movement, peaks, and
how often bursts land in one ear and in both. Hardly touches anything below
4 kHz. Run once, before match.py; IN may be a `.rs` file."""
import sys

import numpy as np

import water as w

# Level and steepness of the droplets from 5.5 kHz up.
DROPLETS = [(-36.58, 9), (-35.64, 9), (-33.47, 9), (-37.89, 9), (-35.22, 9)]
# The whole top's shared swell at 6 and 24 changes a second, growing with pitch.
SWELL = {2: 0.065, 3: 0.1}
FROM = 17
GROWS = np.array([0.3, 0.6, 0.9, 1, 1, 1, 1])
# From here up the ears hear the same.
JOINED = 20
# All the movement of those bands, by speed.
MOVES = np.array(
    [
        [0.007, 0.007, 0.008, 0.009],
        [0.003, 0.004, 0.002, 0.001],
        [0.065, 0.081, 0.073, 0.106],
        [0.1, 0.1, 0.1, 0.101],
        [0.037, 0.042, 0.004, 0.004],
    ]
)


def main():
    source, out = sys.argv[1:3]
    m = w.from_rust(source) if source.endswith(".rs") else w.read(source)
    m["droplets"][5:, 3:5] = DROPLETS
    for way in ("surge", "sway"):
        m[way][0][FROM:] *= 0.55
    m["sway"][:, JOINED:] = 0
    m["surge"][:, JOINED:] = 0
    m["surge"][:, JOINED:, 5] = MOVES
    for speed, size in SWELL.items():
        bands = m["surge"][speed]
        # The last pattern becomes the swell; what it carried goes to each
        # band's own movement, so the amount of movement stays.
        bands[:, 5] = np.hypot(bands[:, 5], bands[:, 4])
        bands[:, 4] = 0
        bands[FROM:, 4] = size * GROWS
        own = MOVES[speed] ** 2 - bands[JOINED:, 4] ** 2
        bands[JOINED:, 5] = np.sqrt(np.maximum(own, 0.05 * MOVES[speed] ** 2))
    w.save(m, out)


if __name__ == "__main__":
    main()
