"""python top.py IN OUT

Calms the top of the far model, where refine.py leaves single droplets too
loud and lets every band flicker by itself: turned up, that sounds tinny. In
the recording the whole top swells together. Judged by the scorer's measures
above 4.7 kHz, on the sound as it leaves the engine. Hardly touches
anything below 4 kHz. Run once, before match.py; IN may be a `.rs` file."""
import sys

import numpy as np

import water as w

# Droplets from 5.5 kHz up.
HIGH = slice(5, 10)
# The whole top's shared swell at 6 and 24 changes a second, growing with pitch.
SWELL = {2: 0.05, 3: 0.1}
FROM = 17
GROWS = np.array([0.3, 0.6, 0.9, 1, 1, 1, 1])


def main():
    source, out = sys.argv[1:3]
    m = w.from_rust(source) if source.endswith(".rs") else w.read(source)
    m["droplets"][HIGH, 3] -= 2.6
    m["droplets"][HIGH, 4] = np.clip(m["droplets"][HIGH, 4] * 1.35, 2, 9)
    for way in ("surge", "sway"):
        m[way][0][FROM:] *= 0.55
    for speed, size in SWELL.items():
        bands = m["surge"][speed]
        # The last pattern becomes the swell; what it carried goes to each
        # band's own movement, so the amount of movement stays.
        bands[:, 5] = np.hypot(bands[:, 5], bands[:, 4])
        bands[:, 4] = 0
        bands[FROM:, 4] = size * GROWS
    w.save(m, out)


if __name__ == "__main__":
    main()
