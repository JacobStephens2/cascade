"""Sound statistics shared by the scorers. Everything is judged below 11 kHz, level-matched."""
import os
for v in ("OMP_NUM_THREADS", "OPENBLAS_NUM_THREADS", "MKL_NUM_THREADS"):
    os.environ.setdefault(v, "2")
import subprocess, hashlib, multiprocessing as mp
from concurrent.futures import ProcessPoolExecutor
import numpy as np
from scipy import signal

FS = 24000; CLIP = 5.0; NB = 28; VERSION = 8
_e = lambda f: 21.4 * np.log10(1 + .00437 * f); _ie = lambda v: (10 ** (v / 21.4) - 1) / .00437
CF_E = np.linspace(_e(60), _e(9800), NB); DE = CF_E[1] - CF_E[0]; CF = _ie(CF_E)
LO, HI = _ie(CF_E - DE), _ie(CF_E + DE)
MODE = [.5, 1, 2, 4, 8, 16, 32, 64, 128, 200]; NM = len(MODE) - 1
THIRD = 1000 * 2.0 ** (np.arange(-14, 11) / 3)
ENVFS = 800

def _mom(a, k, axis=-1):
    d = a - a.mean(axis, keepdims=True); d2 = d * d; v = d2.mean(axis) + 1e-30
    return (d2 * d).mean(axis) / v ** 1.5 if k == 3 else (d2 * d2).mean(axis) / v ** 2

def load(path, start=None, dur=None):
    cmd = ["ffmpeg", "-v", "error"] + (["-ss", str(start)] if start else []) + (["-t", str(dur)] if dur else [])
    cmd += ["-i", str(path), "-ac", "2", "-ar", "48000", "-f", "f32le", "-"]
    x = np.frombuffer(subprocess.run(cmd, capture_output=True, check=True).stdout, np.float32).reshape(-1, 2)
    return x

def codec_of(path):
    q = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "a:0", "-show_entries", "stream=codec_name,bit_rate,sample_rate:format=bit_rate", "-of", "default=nk=0:nw=1", str(path)], capture_output=True, text=True).stdout
    kv = [l.split("=", 1) for l in q.split() if "=" in l]; c = dict(kv[::-1])["codec_name"]; br = [int(v) for k, v in kv if k == "bit_rate" and v.isdigit()]
    return c, (br[0] if br else 128000), int(dict(kv)["sample_rate"])

def like_codec(x48, path, ext={"vorbis": ("libvorbis", "ogg"), "mp3": ("libmp3lame", "mp3"), "aac": ("aac", "adts"), "opus": ("libopus", "ogg")}):
    """Send x48 through the same kind of lossy file as `path`, so codec marks cannot give it away."""
    c, br, sr = codec_of(path)
    if c not in ext: return x48
    enc, fmt = ext[c]; sr = 48000 if c == "opus" else sr
    raw = ["-f", "f32le", "-ar", "48000", "-ac", "2"]; y = subprocess.run(["ffmpeg", "-v", "error"] + raw + ["-i", "-", "-ar", str(sr), "-c:a", enc, "-b:a", str(min(max(br, 32000), 320000)), "-f", fmt, "-"], input=x48.astype(np.float32).tobytes(), capture_output=True, check=True).stdout
    z = subprocess.run(["ffmpeg", "-v", "error", "-i", "-"] + raw + ["-"], input=y, capture_output=True, check=True).stdout
    return np.frombuffer(z, np.float32).reshape(-1, 2)

def shaped(x, n, rng, nper=8192):
    """Gaussian noise with x's long-term spectrum and left/right relation, nothing else."""
    x = x.astype(np.float64); f, L = signal.welch(x[:, 0], 48000, nperseg=nper); R = signal.welch(x[:, 1], 48000, nperseg=nper)[1]; C = signal.csd(x[:, 0], x[:, 1], 48000, nperseg=nper)[1]
    F = np.fft.rfftfreq(n, 1 / 48000); g = lambda v: np.interp(F, f, v.real) + (1j * np.interp(F, f, v.imag) if np.iscomplexobj(v) else 0)
    L, R, C = g(L), g(R), g(C); w = np.fft.rfft(rng.standard_normal((2, n)), axis=1); a = np.sqrt(L + 1e-30)
    y = np.fft.irfft([a * w[0], C / a * w[0] + np.sqrt(np.maximum(R - abs(C) ** 2 / (L + 1e-30), 0)) * w[1]], n, axis=1).T
    return (y * np.sqrt((x ** 2).mean() / (y ** 2).mean())).astype(np.float32)

def codec_marks(path, cache=None):
    """True for measures that the real file's own lossy codec shifts by over half a clip-to-clip spread.
    Found by re-encoding the real sound and shaped noise the same way. Those say 'was an MP3/OGG', not 'is water'."""
    st = os.stat(path); c = os.path.join(cache, "marks" + hashlib.md5(f"{os.path.abspath(path)}{st.st_size}{VERSION}".encode()).hexdigest() + ".npy") if cache else None
    if c and os.path.exists(c): return np.load(c)
    x = load(path, 0, 60); f = lambda y: np.array([feats(q) for q in clips(to24(y), 5)]); m = np.zeros(len(names()), bool)
    if codec_of(path)[0] in ("vorbis", "mp3", "aac", "opus") and len(x) > 48000 * 20:
        fr = f(x); sd = fr.std(0) + 1e-6
        for a, b in ((fr, f(like_codec(x, path))), (lambda s: (f(s), f(like_codec(s, path))))(shaped(x, len(x), np.random.default_rng(3)))):
            n = min(len(a), len(b)); m |= abs((b[:n] - a[:n]).mean(0)) / sd > .5
        m[[i for i, q in enumerate(names()) if q[0] == "spectrum"]] = False
    if c: os.makedirs(cache, exist_ok=True); np.save(c, m)
    return m

def to24(x48): return signal.resample_poly(x48, 1, 2, axis=0).astype(np.float32)

def high_energy(x48):
    f, P = signal.welch(x48[:48000 * 60].mean(1), 48000, nperseg=4096)
    return 10 * np.log10((P[f > 12500].sum() + 1e-20) / P.sum())

_n = int(FS * CLIP); _f = np.fft.rfftfreq(_n, 1 / FS)
_bands = []
for b in range(NB):
    i0, i1 = np.searchsorted(_f, [max(LO[b], 20), HI[b]]); w = np.cos(np.pi / 2 * (_e(_f[i0:i1]) - CF_E[b]) / DE)
    rate = next(r for r in (800, 1600, 3200, 6400) if r >= 1.4 * (HI[b] - LO[b]))
    _bands.append((i0, i1, w.astype(np.float32), rate))
_mf = None

def names():
    n = []
    n += [("spectrum", f"{c:.0f}Hz", int(np.argmin(abs(CF - c)))) for c in THIRD]
    n += [("modulation", f"{CF[b]:.0f}Hz/{MODE[m]}-{MODE[m+1]}Hz", b) for b in range(NB) for m in range(NM)]
    n += [("peakiness", f"{CF[b]:.0f}Hz {k}", b) for k in ("skew", "kurt", "peak", "skew20ms", "kurt20ms") for b in range(NB)]
    n += [("crossband", f"{CF[b]:.0f}~{CF[b+o]:.0f}Hz {k}", b) for k in ("fast", "slow") for o in (1, 2, 4, 8, 14) for b in range(NB - o)]
    n += [("stereo", f"{CF[b]:.0f}Hz {k}", b) for k in ("coherence", "balance", "envcorr") for b in range(NB)]
    n += [("transient", f"{TB[i]}-{TB[i+1]}Hz {k}", int(np.argmin(abs(CF - np.sqrt(TB[i] * TB[i + 1]))))) for w in ("3ms", "11ms", "43ms")
          for k in (f"flux{w}", f"jump{w}", f"fluxasym{w}", f"speckle{w}", f"tonal{w}") for i in range(len(TB) - 1) if _ok(w, i)]
    n += [("texture", f"{CF[b]:.0f}Hz {k}", b) for k in ("attack/decay", "modphase2-8", "modphase8-32", "modphase32-128") for b in range(NB)]
    n += [("texture", f"{CF[b]:.0f}~{CF[b+o]:.0f}Hz mod{lab}", b) for lab in ("2-8", "8-32", "32-128") for o in (2, 6) for b in range(NB - o)]
    return n

TB = [100, 300, 800, 2000, 4500, 11000]
_W = {"3ms": 64, "11ms": 256, "43ms": 1024}
def _ok(w, i): return (TB[i + 1] - TB[i]) * _W[w] / FS >= 3

def feats(clip):
    """clip: (120000,2) at 24 kHz -> flat vector ordered as names()."""
    clip = clip - clip.mean(0); X = np.fft.rfft(clip.T.astype(np.float32), axis=1)
    P = (abs(X) ** 2).mean(0); keep = (_f > 60) & (_f < 11000); tot = P[keep].sum() + 1e-30
    out = [10 * np.log10(np.array([P[(_f >= c * 2 ** (-1 / 6)) & (_f < c * 2 ** (1 / 6))].sum() for c in THIRD]) / tot + 1e-9)]
    mod = np.zeros((NB, NM)); mom = np.zeros((5, NB)); st = np.zeros((3, NB)); E = np.zeros((2, NB, int(ENVFS * CLIP))); asym = np.zeros(NB)
    for b, (i0, i1, w, rate) in enumerate(_bands):
        m = int(rate * CLIP); Z = np.zeros((2, m), np.complex64); Z[:, :i1 - i0] = X[:, i0:i1] * w; z = np.fft.ifft(Z, axis=1)
        a = abs(z); a /= a.mean(1, keepdims=True) + 1e-20; cut = int(.04 * rate); ac = a[:, cut:-cut]
        mom[0, b] = _mom(ac, 3).mean(); mom[1, b] = np.log(_mom(ac, 4)).mean()
        mom[2, b] = 20 * np.log10(np.quantile(ac, .999, axis=1) / np.median(ac, axis=1)).mean()
        g = ac[:, :ac.shape[1] // (rate // 50) * (rate // 50)].reshape(2, -1, rate // 50); g = np.sqrt((g ** 2).mean(2))
        mom[3, b] = _mom(g, 3).mean(); mom[4, b] = np.log(_mom(g, 4)).mean()
        c = (z[0] * z[1].conj()).mean(); p = (abs(z) ** 2).mean(1) + 1e-30
        st[0, b] = c.real / np.sqrt(p[0] * p[1]); st[1, b] = 10 * np.log10(p[0] / p[1]); st[2, b] = np.corrcoef(ac)[0, 1] if p.min() > 1e-25 else 1
        E[:, b] = a.reshape(2, int(ENVFS * CLIP), -1).mean(2)
    F = np.fft.rfft(E - E.mean(2, keepdims=True), axis=2); fr = np.fft.rfftfreq(E.shape[2], 1 / ENVFS); M = abs(F) ** 2
    for m in range(NM): mod[:, m] = 10 * np.log10(M[:, :, (fr >= MODE[m]) & (fr < MODE[m + 1])].sum(2).mean(0) + 1e-9)
    out += [mod.ravel(), mom.ravel()]
    ds = E[:, :, 40:-40]; e10 = ds.reshape(2, NB, -1, 8).mean(3) ** .6
    sl = np.where(fr < 6, F, 0); es = np.fft.irfft(sl, E.shape[2], axis=2)[:, :, ::20]
    for e in (e10, es):
        C = (np.corrcoef(e[0]) + np.corrcoef(e[1])) / 2
        out += [np.diagonal(C, o) for o in (1, 2, 4, 8, 14)]
    out.append(st.ravel())
    tr = []
    for w, n in _W.items():
        hop = n // 2; win = np.hanning(n).astype(np.float32)
        fm = np.lib.stride_tricks.sliding_window_view(clip[:, 0], n)[::hop] * win
        S = abs(np.fft.rfft(fm, axis=1)) ** 2 + 1e-14; ff = np.fft.rfftfreq(n, 1 / FS); rows = []
        for i in range(len(TB) - 1):
            if not _ok(w, i): continue
            s = S[:, (ff >= TB[i]) & (ff < TB[i + 1])]; s = s / s.mean(0); l = np.log(s); be = 10 * np.log10(s.mean(1)); d = be[2:] - be[:-2]
            r = s / s.mean(1, keepdims=True)
            rows.append((abs(d).mean(), np.log((np.maximum(d, 0) ** 4).mean() / (d ** 2).mean() ** 2 + 1e-9), _mom(d, 3), l.std(), np.log((r ** 2).mean(1)).mean()))
        tr.append(np.array(rows).T.ravel())
    out += tr
    de = np.diff(e10, axis=2); asym = _mom(de, 3).mean(0)
    B = []
    for lo, hi in ((2, 8), (8, 32), (32, 128)):
        G = np.where((fr >= lo) & (fr < hi), F, 0); B.append(np.fft.ifft(np.pad(G, ((0, 0), (0, 0), (0, E.shape[2] - G.shape[2]))), axis=2))
    ph = []
    for lo in (2, 8, 32):   # phase link between a modulation octave and the next one up (McDermott-Simoncelli C2)
        q = [np.fft.ifft(np.pad(np.where((fr >= a) & (fr < 2 * a), F, 0), ((0, 0), (0, 0), (0, E.shape[2] - F.shape[2]))), axis=2) for a in (lo, 2 * lo)]
        ph.append((np.real((q[0] ** 2 / (abs(q[0]) + 1e-12) * q[1].conj()).mean(2)) / (q[0].std(2) * q[1].std(2) + 1e-12)).mean(0))
    out += [asym] + ph
    for z in B:
        z = z / (np.sqrt((abs(z) ** 2).mean(2, keepdims=True)) + 1e-12)
        for o in (2, 6): out.append(np.real((z[:, :-o] * z[:, o:].conj()).mean(2)).mean(0))
    return np.nan_to_num(np.concatenate(out)).astype(np.float32)

def clips(x24, hop=2.5):
    h = int(hop * FS); return [x24[s:s + _n] for s in range(0, len(x24) - _n + 1, h)]

def featfile(path, cache=None, hop=2.5, start=None, dur=None, like=None, rms=.1):
    """-> features (clips, dims), start times (s), high-frequency info."""
    st = os.stat(path); key = hashlib.md5(f"{os.path.abspath(path)}{st.st_size}{st.st_mtime_ns}{VERSION}{hop}{start}{dur}{like}".encode()).hexdigest()
    c = os.path.join(cache, key + ".npz") if cache else None
    if c and os.path.exists(c): d = np.load(c); return d["F"], d["t"], float(d["hf"])
    x = load(path, start, dur); hf = high_energy(x)
    if like: x = like_codec(x * (rms / (np.sqrt((x ** 2).mean()) + 1e-12)), like)
    y = to24(x); cl = clips(y, hop)
    if len(cl) > 8:
        with ProcessPoolExecutor(2, mp_context=mp.get_context("fork")) as ex: F = np.array(list(ex.map(feats, cl, chunksize=4)))
    else: F = np.array([feats(q) for q in cl])
    t = np.arange(len(cl)) * hop
    if c: os.makedirs(cache, exist_ok=True); np.savez(c, F=F, t=t, hf=hf)
    return F, t, hf
