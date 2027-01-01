#!/usr/bin/env python3
"""Print the TARGETS.md numbers for your own files: python3 measure.py FILE_OR_DIR...  (first 60 s, left channel)"""
import sys,os,glob
HERE=os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0,os.path.join(HERE,".."))
import numpy as np, watermetrics as W
from scipy import signal,ndimage
FS=48000; B=[(88,177),(177,354),(354,707),(707,1414),(1414,2828),(2828,5657),(5657,10500)]; BN=['125','250','500','1k','2k','4k','8k']
SOS=[signal.butter(4,b,'band',fs=FS,output='sos') for b in B]
def meas(x):
    """x (n,2) 48 kHz"""
    x=x.astype(float); m=x[:,0]; n=len(m)//480*480; o={}; lev=[]
    f,P=signal.welch(m,FS,nperseg=4096); tot=P[(f>88)&(f<10500)].sum()
    for (lo,hi),nm,s in zip(B,BN,SOS):
        y=signal.sosfilt(s,m)[4800:]; k=len(y)//480; e=(y[:k*480].reshape(k,480)**2).mean(1)+1e-16; L=10*np.log10(e); d=L-ndimage.median_filter(L,301,mode='nearest'); lev.append(L)
        o['tone_'+nm]=10*np.log10(P[(f>=lo)&(f<hi)].sum()/tot+1e-12)
        F=np.fft.rfft(d-d.mean()); q=np.fft.rfftfreq(len(d),.01); r=lambda a,b:float(np.sqrt(2*(abs(F[(q>=a)&(q<b)])**2).sum())/len(d))
        o['slow_'+nm]=r(.5,4); o['mid_'+nm]=r(4,16); o['fast_'+nm]=r(16,50)
        for T in (6,10):
            ev=d>T; st=np.flatnonzero(ev[1:]&~ev[:-1]); o[f'ev{T}_'+nm]=len(st)/(len(d)*.01)
        hop=np.diff(L); o['asym_'+nm]=float((hop**3).mean()/(hop**2).mean()**1.5)
        a=abs(signal.hilbert(y[:FS*20])); o['crest_'+nm]=float(20*np.log10(np.quantile(a,.999)/np.median(a)))
    E=np.array(lev); sm=signal.sosfiltfilt(signal.butter(2,4,fs=100,output='sos'),E,axis=1); sm=sm-ndimage.uniform_filter1d(sm,401,axis=1); C=np.corrcoef(sm); C2=np.corrcoef(E-sm-E.mean(1,keepdims=True))
    o['share_next']=float(np.mean([C[i,i+1] for i in range(2,6)])); o['share_two']=float(np.mean([C[i,i+2] for i in range(2,5)])); o['sharefast_next']=float(np.mean([C2[i,i+1] for i in range(2,6)]))
    # pitched events: spectral lines 9+ dB over neighbours, lasting 3+ frames (11 ms hop, 43 ms window)
    f,t,Z=signal.stft(m,FS,nperseg=2048,noverlap=1536,boundary=None); D=10*np.log10(abs(Z)**2+1e-16); loc=ndimage.median_filter(D,(25,1)); slow=ndimage.median_filter(D-loc,(1,101)); X=(D-loc-slow)
    pk=(X>10)&(X>=ndimage.maximum_filter(X,(5,1))); lab,c=ndimage.label(pk,np.ones((3,3))); 
    if c:
        sl=ndimage.find_objects(lab); dur=np.array([s[1].stop-s[1].start for s in sl]); fr=np.array([f[(s[0].start+s[0].stop)//2] for s in sl])
        for nm,lo,hi in (('300-1k',300,1000),('1-3k',1000,3000),('3-8k',3000,8000)): o['pitch_'+nm]=float(((dur>=4)&(fr>=lo)&(fr<hi)).sum()/t[-1])
    return o
if __name__=='__main__':
    fs=[q for p in sys.argv[1:] for q in (sorted(glob.glob(p+'/*.wav')) if os.path.isdir(p) else [p])]; r=[meas(W.load(f,0,60)) for f in fs]
    print(f"{'':<15}"+''.join(f'{os.path.basename(f)[:9]:>10}' for f in fs))
    for k in r[0]: print(f'{k:<15}'+''.join(f'{q.get(k,0):>10.2f}' for q in r))
