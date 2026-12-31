"""Cheap controls, all from the public The_Falls.ogg: python make_controls.py"""
import os, sys, numpy as np, subprocess
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, os.path.join(HERE, "..")); import watermetrics as W
from scipy import signal
def save(p, x):
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", "48000", "-ac", "2", "-i", "-", p], input=np.clip(x, -1, 1).astype(np.float32).tobytes(), check=True)
if __name__ == "__main__":
    out = os.path.join(HERE, "controls"); os.makedirs(out, exist_ok=True); rng = np.random.default_rng(1); n = 48000 * 120
    x = W.load(os.path.join(HERE, "../../../../assets/The_Falls.ogg")).astype(np.float64); s = W.shaped(x, n, rng)
    save(out + "/shaped_noise.wav", s); save(out + "/white_noise.wav", rng.standard_normal((n, 2)) * .1)
    save(out + "/real_other_part.wav", x[400 * 48000:400 * 48000 + n])
    e = signal.sosfiltfilt(signal.butter(2, 20, fs=48000, output="sos"), (x[:n] ** 2).mean(1)); e = np.sqrt(np.maximum(e, 1e-12)); save(out + "/shaped_noise_real_envelope.wav", s * (e / e.mean())[:, None])
