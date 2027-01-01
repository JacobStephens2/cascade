"""What the fits share: measuring a recording's tone, movement and clicks,
turning them into a model, and playing a model through the Rust engine."""
import json
import os
import re
import subprocess

import numpy as np
from scipy import signal
from scipy.fft import irfft, rfft

HERE = os.path.dirname(os.path.abspath(__file__))
RATE = 48_000

# Movement bands, evenly spaced to the ear: the same as `band_hz` in model.rs.
BANDS = 24
_ear = lambda f: 21.4 * np.log10(1 + 0.00437 * f)
_steps = np.linspace(_ear(80), _ear(11_000), BANDS)
FRAME, HOP = 512, 128
FPS = RATE / HOP
HIGH_HZ = np.fft.rfftfreq(FRAME, 1 / RATE)[:128]
LOW_HZ = np.fft.rfftfreq(4096, 1 / RATE)[:78]

SPEED_HZ = np.array([0.3, 1.5, 6, 24, 90])
SPEEDS, PATTERNS = 5, 5
# Edges, in changes per second, of the ranges movement is measured in.
EDGES = np.r_[0, 0.25, 0.5, 1, 2, 4, 8, 11.3, 16, 22.6, 32, 45, 64, 90, 128, 187.6]
RANGES = len(EDGES) - 1
BLOCK = 8192

DROPLET_HZ = np.array([1400, 2100, 2850, 3600, 4500, 5500, 6500, 7500, 8500, 9500.0])
DROPLET_RATE = np.array([2, 4, 4, 6, 6, 8, 12, 15, 15, 15.0])
DROPLET_CYCLES = np.array([4.2, 4.2, 4.2, 4.2, 4.2, 3, 2, 2, 2, 2])
CLICK_EDGES = np.r_[1050, 1750, 2500, 3250, 4000, 5000, 6000, 7000, 8000, 9000, 10_000]
CLICK_SIZES = np.array([5, 6, 7, 8, 10, 12, 15, 20])
# Rate, milliseconds, spread, share for each splash band. The recording is
# empty above 11 kHz, so the last one was set from another recording. Refit it
# from one of our own.
SPLASHES = [[60, 30, 0.9, 0]] * 4 + [[75, 20, 0.7, 0]] * 3
SPLASHES += [[190, 4, 1.2, 0]] + [[12, 25, 1.2, 0.06]] * 3 + [[180, 1.7, 1.15, 0.45]]

_RAW = ["-f", "f32le", "-ar", str(RATE), "-ac", "2"]


def load(path):
    out = subprocess.run(["ffmpeg", "-v", "error", "-i", path, *_RAW, "-"], capture_output=True, check=True).stdout
    return np.frombuffer(out, np.float32).reshape(-1, 2)


def coded(x):
    """The sound after the same coder as the recording, so that both carry its
    marks and the fit does not mistake them for water."""
    args = ["ffmpeg", "-v", "error", *_RAW, "-i", "-", "-c:a", "libvorbis", "-b:a", "112000", "-f", "ogg", "-"]
    ogg = subprocess.run(args, input=np.asarray(x, "<f4").tobytes(), capture_output=True, check=True).stdout
    args = ["ffmpeg", "-v", "error", "-i", "-", *_RAW, "-"]
    return np.frombuffer(subprocess.run(args, input=ogg, capture_output=True, check=True).stdout, "<f4").reshape(-1, 2)


def render(model, seconds, seed, path, scene=(0.5, 1, 0), near=None):
    """Play a model (written to `path`) with the engine's `render` example, from
    as far away as the slider goes unless told otherwise."""
    save(model, path)
    root = os.path.join(HERE, "../../..")
    engine = os.path.join(os.environ.get("CARGO_TARGET_DIR", os.path.join(root, "target")), "release/examples/render")
    args = [engine, str(seconds), str(seed), *map(str, scene), "--model", path]
    args += ["--near", near] if near else []
    return np.frombuffer(subprocess.run(args, capture_output=True, check=True).stdout, "<f4").reshape(-1, 2)


# --- Tone -------------------------------------------------------------------


def cross(x, n=8192):
    """Power on each side and between them, by frequency."""
    f, a = signal.welch(x[:, 0], RATE, nperseg=n)
    _, b = signal.welch(x[:, 1], RATE, nperseg=n)
    _, c = signal.csd(x[:, 0], x[:, 1], RATE, nperseg=n)
    return f, a, b, c


def average(f, v, hz):
    """`v` averaged over the bins that `hz` are the middles of."""
    total = np.r_[0, np.cumsum(v)] * f[1]
    edges = np.r_[f - f[1] / 2, f[-1] + f[1] / 2]
    half = hz[1] / 2
    return (np.interp(hz + half, edges, total) - np.interp(hz - half, edges, total)) / hz[1]


def smooth(db):
    """Even out the low table above 200 Hz, where the engine's bins are four
    rows wide and would otherwise pick up one row's luck."""
    kernel = np.array([1, 3, 5, 6, 5, 3, 1]) / 24
    even = np.convolve(np.pad(db, 3, mode="edge"), kernel, "valid")
    return np.where(LOW_HZ > 200, even, db)


def rows(f, a, b, c, hz):
    """One table: level left and right, and likeness as two parts."""
    a, b, c = (average(f, v, hz) + 1e-30 for v in (a, b, c))
    r = c / np.sqrt(a * b)
    return np.c_[10 * np.log10(a), 10 * np.log10(b), r.real, r.imag]


def shared(f, c):
    """Power between the ears, evened out above 1.2 kHz where it is faint."""
    width = np.hanning(43)
    return np.where(f < 1200, c, np.convolve(c, width / width.sum(), "same"))


class Tone:
    """The recording's tone, and what the engine lacks of it."""

    def __init__(self, x):
        self.f, self.a, self.b, c = cross(x)
        self.c = shared(self.f, c)

    def tables(self):
        """A first guess at the tables."""
        low, high = (rows(self.f, self.a, self.b, self.c, hz) for hz in (LOW_HZ, HIGH_HZ))
        # Above about 5 kHz the coder made both sides alike; real water is wide.
        high[:, 2:] /= 1 + np.exp((HIGH_HZ[:, None] - 5400) / 60)
        # The recording stops at 11 kHz. Carry on from where it does.
        end, past = (HIGH_HZ > 10_250) & (HIGH_HZ < 10_500), HIGH_HZ > 10_500
        high[past, :2] = high[end, :2].mean(0) - 0.4 * (HIGH_HZ[past, None] - 10_400) / 1000
        low[0], high[0] = low[1], high[1]
        low[:, :2] = np.c_[smooth(low[:, 0]), smooth(low[:, 1])]
        return dict(low=low, high=high)

    def correct(self, model, made, pace=0.8):
        """Move the tables towards the recording's tone, given how they sound:
        half way between how the sound leaves the engine and how the coder
        leaves it, since the coder shifts some levels by a few tenths."""
        for x in (made, coded(made)):
            f, a, b, c = cross(x)
            for name, hz in (("low", LOW_HZ), ("high", HIGH_HZ)):
                off = rows(self.f, self.a, self.b, self.c, hz) - rows(f, a, b, shared(f, c), hz)
                off = np.clip(off, [-5, -5, -0.2, -0.2], [5, 5, 0.2, 0.2])
                off[hz < 20] = 0
                off[hz > 4800, 2:] = 0
                if name == "low":
                    off[:, :2] = np.c_[smooth(off[:, 0]), smooth(off[:, 1])]
                else:
                    # The coder left a ragged edge from here up: match its
                    # level only.
                    top = (f > 8980) & (f < 11_310)
                    share = (self.a + self.b)[top].sum() / (a + b)[top].sum()
                    off[hz >= 9000, :2] = 10 * np.log10(share)
                model[name] += pace / 2 * off
        for table in (model["low"], model["high"]):
            size = np.hypot(table[:, 2], table[:, 3])
            table[:, 2:] *= np.minimum(1, 0.9995 / (size + 1e-9))[:, None]


# --- Movement ---------------------------------------------------------------


def loudness(x):
    """Log power of every band over time, for (both ears, side to side)."""
    window = np.sin(np.pi * (np.arange(FRAME) + 0.5) / FRAME) ** 2
    n = (len(x) - FRAME) // HOP
    ears = _ear(np.fft.rfftfreq(FRAME, 1 / RATE))
    share = np.clip(1 - abs(ears - _steps[:, None]) / (_steps[1] - _steps[0]), 0, 1)
    share[0][ears < _steps[0]] = 1
    share[-1][ears > _steps[-1]] = 1
    share = (share / share.sum(1, keepdims=True)).T
    sides = []
    for side in x.T:
        frames = np.lib.stride_tricks.sliding_window_view(side, FRAME)[::HOP][:n]
        usual, rows = None, []
        for s in range(0, n, 20_000):
            p = abs(rfft(frames[s : s + 20_000] * window, axis=1)) ** 2
            # Level the slope of the tone, or a band is all its loud edge.
            usual = p.mean(0) + 1e-20 if usual is None else usual
            rows.append((p / usual) @ share)
        sides.append(np.log(np.concatenate(rows).T + 1e-6).astype(np.float32))
    left, right = (v - v.mean(1, keepdims=True) for v in sides)
    return (left + right) / 2, (left - right) / 2


def movement(x):
    """How bands move together: (both, side) x range of speeds x band x band."""
    window = np.hanning(BLOCK)
    window /= np.sqrt((window**2).mean())
    speed = np.fft.rfftfreq(BLOCK, 1 / FPS)
    out = []
    for level in loudness(x):
        blocks = level.shape[1] // (BLOCK // 2) - 1
        sums = np.zeros((RANGES, BANDS, BANDS))
        for k in range(blocks):
            at = k * BLOCK // 2
            f = rfft(level[:, at : at + BLOCK] * window, axis=1) / BLOCK
            for m in range(RANGES):
                s = (speed >= EDGES[m]) & (speed < EDGES[m + 1])
                s[0] = False
                sums[m] += np.real(f[:, s] @ f[:, s].conj().T) / s.sum() / blocks
        out.append(sums)
    return np.stack(out)


def _taper():
    # Bohman window over distance between bands: keeps a covariance possible.
    d = abs(_steps[:, None] - _steps) / 7
    return np.where(d < 1, (1 - d) * np.cos(np.pi * d) + np.sin(np.pi * d) / np.pi, 0)


def possible(moves):
    """The nearest movement that can exist: smooth over speed, bands far apart
    let go, no negative power."""
    d = moves.copy()
    d[:, 1:-1] = 0.25 * d[:, :-2] + 0.5 * d[:, 1:-1] + 0.25 * d[:, 2:]
    d *= _taper()
    d[:, :, -1] = d[:, :, -2]
    d[:, :, :, -1] = d[:, :, :, -2]
    for m in d.reshape(-1, BANDS, BANDS):
        v, u = np.linalg.eigh((m + m.T) / 2)
        m[:] = (u * np.maximum(v, 0)) @ u.T
    return d


def _speed_shapes():
    """Power each of the engine's five speeds has in each measured range."""
    speed = np.fft.rfftfreq(BLOCK, 1 / FPS)
    shapes = np.zeros((RANGES, SPEEDS))
    for s, corner in enumerate(SPEED_HZ):
        a = np.exp(-2 * np.pi * corner / FPS)
        p = (1 - a * a) / abs(1 - a * np.exp(-2j * np.pi * speed / FPS)) ** 2 / BLOCK
        for m in range(RANGES):
            k = (speed >= EDGES[m]) & (speed < EDGES[m + 1])
            k[0] = False
            shapes[m, s] = p[k].mean()
    return shapes


def patterns(moves, real, rounds=1500):
    """Split movement into a few patterns per speed, plus what each band does
    alone (accelerated projected gradient)."""
    weight = 1 / np.sqrt(np.trace(real, axis1=1, axis2=2) * np.trace(moves, axis1=1, axis2=2).clip(1e-12))
    h = _speed_shapes() * weight[:, None]
    goal = moves * weight[:, None, None]
    scale = h.max(0)
    h = h / scale
    step = 1 / (2 * np.linalg.eigvalsh(h.T @ h).max())
    i = np.arange(BANDS)

    def few(m):
        v, u = np.linalg.eigh((m + m.T) / 2)
        v = np.maximum(v, 0)
        v[:-PATTERNS] = 0
        return (u * v) @ u.T

    joint, alone = np.zeros((SPEEDS, BANDS, BANDS)), np.zeros((SPEEDS, BANDS))
    zj, za, t = joint, alone, 1.0
    for _ in range(rounds):
        m = zj.copy()
        m[:, i, i] += za
        g = np.einsum("ms,mij->sij", h, np.einsum("ms,sij->mij", h, m) - goal)
        nj = np.array([few(z - step * d) for z, d in zip(zj, g)])
        na = np.maximum(za - step * g[:, i, i], 0)
        u = (1 + np.sqrt(1 + 4 * t * t)) / 2
        zj, za = nj + (t - 1) / u * (nj - joint), na + (t - 1) / u * (na - alone)
        joint, alone, t = nj, na, u
    out = np.zeros((SPEEDS, BANDS, PATTERNS + 1))
    for s in range(SPEEDS):
        v, u = np.linalg.eigh(joint[s] / scale[s])
        out[s, :, :PATTERNS] = (u[:, -PATTERNS:] * np.sqrt(np.maximum(v[-PATTERNS:], 0)))[:, ::-1]
        out[s, :, PATTERNS] = np.sqrt(alone[s] / scale[s])
    return out


# --- Clicks -----------------------------------------------------------------


def clicks(x):
    """How often each droplet band jumps past 5 to 20 times its usual power."""
    window = np.hanning(192)
    f = np.fft.rfftfreq(192, 1 / RATE)
    total = 0
    for side in x.T:
        frames = np.lib.stride_tricks.sliding_window_view(side, 192)[::48]
        rows = []
        for s in range(0, len(frames), 40_000):
            p = abs(rfft(frames[s : s + 40_000] * window, axis=1)) ** 2
            rows.append([p[:, (f >= a) & (f < b)].sum(1) for a, b in zip(CLICK_EDGES[:-1], CLICK_EDGES[1:])])
        p = np.concatenate(rows, 1)
        total = total + p / np.median(p, 1, keepdims=True) / 2
    mid = total[:, 1:-1]
    peak = (mid > total[:, :-2]) & (mid >= total[:, 2:])
    seconds = len(x) / RATE
    return np.array([[(m[p] > t).sum() / seconds for t in CLICK_SIZES] for m, p in zip(mid, peak)])


# --- Model files ------------------------------------------------------------


def save(model, path):
    with open(path, "w") as f:
        json.dump({k: np.round(v, 4).ravel().tolist() for k, v in model.items()}, f)


def read(path):
    with open(path) as f:
        flat = json.load(f)
    shape = dict(low=(-1, 4), high=(-1, 4), splashes=(-1, 4), droplets=(-1, 5))
    return {k: np.array(v, float).reshape(shape.get(k, (SPEEDS, BANDS, PATTERNS + 1))) for k, v in flat.items()}


def from_rust(path):
    """The model in a file that `to_rust` wrote."""
    with open(path) as f:
        text = f.read().split("= Model {")[1]
    model = {}
    for part in re.split(r"\n    (?=\w+: \[)", text)[1:]:
        name, body = part.split(":", 1)
        rows = re.findall(r"\{(.*)\}|^ {12}\[(.*)\]", body, re.M)
        numbers = [re.findall(r"-?\d+\.?\d*(?:e-?\d+)?", a or b) for a, b in rows]
        model[name] = np.array(numbers, float)
        if name in ("surge", "sway"):
            model[name] = model[name].reshape(SPEEDS, BANDS, PATTERNS + 1)
    return model


def to_rust(model, name, note, path):
    """Write a model as the constant `name`, with a line saying where it is from."""
    num = lambda v, n=3: repr(round(float(v), n) + 0.0)
    out = [f"/// {note}", "#[rustfmt::skip]", f"pub const {name}: Model = Model {{"]
    for k in ("low", "high"):
        out.append(f"    {k}: [")
        for l, r, x, y in model[k]:
            out.append(f"        Tone {{ left_db: {num(l, 2)}, right_db: {num(r, 2)}, alike: [{num(x)}, {num(y)}] }},")
        out.append("    ],")
    for k in ("surge", "sway"):
        out.append(f"    {k}: [")
        for speed in model[k]:
            rows = ["            [" + ", ".join(num(v, 4) for v in row) + "]," for row in speed]
            out += ["        [", *rows, "        ],"]
        out.append("    ],")
    out.append("    splashes: [")
    for a, b, c, d in model["splashes"]:
        out.append(f"        Splash {{ rate: {num(a, 1)}, decay_ms: {num(b, 2)}, spread: {num(c)}, share: {num(d)} }},")
    out += ["    ],", "    droplets: ["]
    for hz, rate, cycles, level, steep in model["droplets"]:
        out.append(
            f"        Droplet {{ hz: {num(hz)}, rate: {num(rate, 2)}, cycles: {num(cycles, 2)}, "
            f"level_db: {num(level, 2)}, steep: {num(steep, 2)} }},"
        )
    out += ["    ],", "};", ""]
    with open(path, "w") as f:
        f.write("\n".join(out))
