#!/usr/bin/env python3
"""How far is made water from a real recording? See README.md."""
import sys, os
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, os.path.join(HERE, ".."))
import argparse, glob, json, warnings, numpy as np
warnings.filterwarnings("ignore")
import watermetrics as W
from sklearn.linear_model import LogisticRegression
from sklearn.ensemble import ExtraTreesClassifier
from sklearn.preprocessing import StandardScaler
from sklearn.pipeline import make_pipeline
AUD = (".wav", ".ogg", ".mp3", ".flac", ".opus", ".m4a")

def gather(p):
    return sorted(q for q in glob.glob(os.path.join(p, "*")) if q.lower().endswith(AUD)) if os.path.isdir(p) else [p]

def groups(F, t, G):
    """means over consecutive non-overlapping G-second stretches (non-overlapping 5 s clips inside)"""
    k = int(round(G / W.CLIP)); idx = np.where(np.isclose(t % W.CLIP, 0))[0]; n = len(idx) // k
    return np.array([F[idx[i * k:(i + 1) * k]].mean(0) for i in range(n)])

def c2st(A, B, ta, tb, cols, K=5):
    """balanced accuracy, cross-validated in contiguous time blocks (first part vs. first part, ...)"""
    ba = np.minimum((np.arange(len(A)) * K // len(A)), K - 1); bb = np.minimum((np.arange(len(B)) * K // len(B)), K - 1); acc = []
    for k in range(K):
        def split(F, t, b):
            te = b == k; lo, hi = t[te].min() - W.CLIP + .01, t[te].max() + W.CLIP - .01; return F[(t < lo + .0) | (t > hi)], F[te]
        a1, a2 = split(A, ta, ba); b1, b2 = split(B, tb, bb); X = np.r_[a1, b1][:, cols]; y = np.r_[np.zeros(len(a1)), np.ones(len(b1))]
        if min(len(a1), len(b1)) < 3: return [np.nan, np.nan]
        r = []
        for m in (make_pipeline(StandardScaler(), LogisticRegression(C=.003, class_weight="balanced", max_iter=300)),
                  ExtraTreesClassifier(150, class_weight="balanced", min_samples_leaf=2, max_features=.1, n_jobs=2, random_state=0)):
            m.fit(X, y); pa, pb = m.predict_proba(a2[:, cols])[:, 1], m.predict_proba(b2[:, cols])[:, 1]
            r.append(((pa < .5).mean() + (pb >= .5).mean()) / 2)
        acc.append(r)
    return np.mean(acc, 0)

def cell(d, q): return f"{'.':>8}  " if np.isnan(d).all() else f"{np.nanmean(d):>+8.1f}{'*' if np.sqrt(np.nanmean(q)) > 2 else ' '} "

def main():
    ap = argparse.ArgumentParser(); ap.add_argument("--made", required=True); ap.add_argument("--real", default=os.path.join(HERE, "../../../../assets/The_Falls.ogg"))
    ap.add_argument("--all", action="store_true", help="also use measures that the real file's lossy codec disturbs"); ap.add_argument("--json"); ap.add_argument("--worst", type=int, default=12); a = ap.parse_args()
    N = W.names(); fam = np.array([n[0] for n in N]); band = np.array([n[2] for n in N]); lab = [n[1] for n in N]
    cache = os.path.join(HERE, ".cache"); RF, Rt, Rhf = W.featfile(a.real, cache)
    ok = np.ones(len(fam), bool) if a.all else ~W.codec_marks(a.real, cache); allN = len(ok)
    RF = RF[:, ok]; fam, band, lab = fam[ok], band[ok], [l for l, k in zip(lab, ok) if k]; mcell = ok[[i for i, n in enumerate(N) if n[0] == "modulation"]]
    MF, Mt, off = [], [], 0.0; Mhf = []
    for p in gather(a.made):
        F, t, h = W.featfile(p, None, dur=300)
        if not len(F): print("skipped (under 5 s):", p); continue
        MF.append(F); Mt.append(t + off); off += np.ceil(t[-1] + 2 * W.CLIP); off = np.ceil(off / 5) * 5; Mhf.append(h)
    if not MF: sys.exit("no usable audio")
    MF, Mt = np.concatenate(MF)[:, ok], np.concatenate(Mt); secs = len(np.where(np.isclose(Mt % W.CLIP, 0))[0]) * W.CLIP
    G = min(60.0, secs, Rt[-1] / 4 // 5 * 5); g_r, g_m = groups(RF, Rt, G), groups(MF, Mt, G)
    i, j = np.triu_indices(len(g_r), 1); rr2 = ((g_r[i] - g_r[j]) ** 2).mean(0)
    fl = np.array([np.median(rr2[fam == f]) for f in fam]) * .1; rr2 = np.maximum(rr2, fl) + 1e-12
    mr2 = ((g_m[:, None] - g_r[None]) ** 2).mean((0, 1)); q = mr2 / rr2; diff = g_m.mean(0) - g_r.mean(0)
    pair = np.array([[np.sqrt((((g_r[x] - g_r[y]) ** 2) / rr2)[fam == f].mean()) for x, y in zip(i, j)] for f in dict.fromkeys(fam)])
    print(f"made: {a.made} ({secs:.0f} s used)   real: {os.path.basename(a.real)}   compared in {G:.0f} s stretches" + (f"; {allN - ok.sum()} of {allN} measures set aside (codec marks)" if not ok.all() else ""))
    print(f"\n{'measure':<12}{'ratio':>7}{'real 95%':>10}   worst bands (ratio)"); fams = {}
    for k, f in enumerate(dict.fromkeys(fam)):
        s = fam == f; fams[f] = float(np.sqrt(q[s].mean())); pb = [(np.sqrt(q[s & (band == b)].mean()), b) for b in range(W.NB) if (s & (band == b)).any()]
        print(f"{f:<12}{fams[f]:>7.2f}{np.quantile(pair[k], .95):>10.2f}   " + ", ".join(f"{W.CF[b]:.0f}Hz {v:.1f}" for v, b in sorted(pb, reverse=True)[:4]))
    overall = float(np.exp(np.mean(np.log(list(fams.values())))))
    print(f"\nOVERALL ratio {overall:.2f}   (1.0 = as close as two parts of the same real recording)")
    s = fam == "modulation"; Q = np.full(W.NB * W.NM, np.nan); D = Q.copy(); Q[mcell] = q[s]; D[mcell] = diff[s]; Q, D = Q.reshape(W.NB, W.NM), D.reshape(W.NB, W.NM)
    print("\nMovement, made minus real in dB (- = too smooth), by band and changes per second; * = ratio over 2")
    print(" " * 14 + "".join(f"{W.MODE[m]:>5}-{W.MODE[m+1]:<4}" for m in range(W.NM)))
    for x, y in ((0, 5), (5, 10), (10, 15), (15, 20), (20, 24), (24, 28)):
        print(f"{W.CF[x]:>5.0f}-{W.CF[y-1]:<5.0f}Hz " + "".join(cell(D[x:y, m], Q[x:y, m]) for m in range(W.NM)))
    print("\nWorst single measures (made minus real, in the measure's own unit):")
    for x in np.argsort(-q)[:a.worst]: print(f"  {fam[x]:<11}{lab[x]:<30} ratio {np.sqrt(q[x]):5.1f}   real {g_r[:, x].mean():+8.2f}  made {g_m[:, x].mean():+8.2f}")
    res = {"overall": overall, "families": fams, "seconds": secs, "stretch": G}
    if secs >= 20:
        al = np.arange(len(fam)); ns = np.where(~np.isin(fam, ["spectrum", "stereo"]))[0]
        print("\nClassifier, 5 s clips, share told apart correctly (50% = cannot tell, 100% = always)")
        sub = np.unique(np.linspace(0, len(RF) - 1, min(len(RF), max(60, int(1.5 * len(MF))))).astype(int)); R2, T2 = RF[sub], Rt[sub]
        h = len(RF) // 2; n = len(MF)
        for nm, c in (("everything", al), ("without tone or stereo", ns)):
            v = c2st(R2, MF, T2, Mt, c); r = []; nn = min(n, len(RF) // 3); nn = 5 * int(np.ceil(nn / 5)) if nn > 15 else nn
            cf = os.path.join(cache, f"base_{W.VERSION}_{os.path.basename(a.real)}_{len(RF)}_{nn}_{len(c)}.npy")
            if os.path.exists(cf): r = [np.load(cf)]
            else:
                for st in np.linspace(0, len(RF) - nn, 3).astype(int):
                    m = np.zeros(len(RF), bool); m[st:st + nn] = True; near = (Rt > Rt[st] - 5) & (Rt < Rt[st + nn - 1] + 5)
                    rest = np.where(~near)[0]; rest = rest[np.unique(np.linspace(0, len(rest) - 1, min(len(rest), max(60, 2 * nn))).astype(int))]; r.append(c2st(RF[rest], RF[m], Rt[rest], Rt[m], c))
                np.save(cf, np.mean(r, 0))
            r = np.mean(r, 0); print(f"  {nm:<24} linear {v[0]*100:3.0f}%  trees {v[1]*100:3.0f}%    (real vs real: {r[0]*100:3.0f}% {r[1]*100:3.0f}%)")
            res["c2st " + nm] = [float(z) for z in v]
        if secs < 60: print("  Under 60 s of made sound: the classifier figure is rough. Give it 2-5 minutes.")
    if np.mean(Mhf) > -60 or Rhf > -60: print(f"\nNot scored: share above 12.5 kHz, made {np.mean(Mhf):.0f} dB, real {Rhf:.0f} dB.")
    if a.json: json.dump(res, open(a.json, "w"), indent=1)

if __name__ == "__main__": main()
