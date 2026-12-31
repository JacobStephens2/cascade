"""20 blind pairs: recording vs engine, same loudness (A-weighted), same top end, same MP3 coding."""
import numpy as np,subprocess,json,os,sys,random,glob
from scipy import signal as S
R=sys.argv[1]; SEC=8; rng=random.Random(int(sys.argv[2]))
os.makedirs('clips',exist_ok=True)
for f in glob.glob('clips/*'): os.remove(f)
fr=np.fft.rfftfreq(48000*SEC,1/48000)
A=12194**2*fr**4/((fr**2+20.6**2)*np.sqrt((fr**2+107.7**2)*(fr**2+737.9**2))*(fr**2+12194**2))
aw=lambda x:np.sqrt((np.abs(np.fft.rfft(x,axis=0)*A[:,None])**2).mean())
lp=S.butter(8,11500,fs=48000,output='sos'); fade=np.minimum(1,np.minimum(np.arange(SEC*48000),np.arange(SEC*48000)[::-1])/2400)[:,None]
FALLS=np.frombuffer(subprocess.run(['ffmpeg','-v','error','-i','../../../assets/The_Falls.ogg','-f','f32le','-ar','48000','-ac','2','-'],capture_output=True,check=True).stdout,'<f4').reshape(-1,2)
ref=None; pairs=[]; names=[f'clips/{n:03d}.mp3' for n in rng.sample(range(100,999),40)]
def put(x,name):
    global ref
    x=S.sosfilt(lp,x,axis=0)[:SEC*48000]; v=aw(x); ref=ref or v; x=x*ref/v*fade
    subprocess.run(['ffmpeg','-v','error','-y','-f','f32le','-ar','48000','-ac','2','-i','-','-map_metadata','-1','-b:a','192k',name],input=x.astype('<f4').tobytes(),check=True)
for i in range(20):
    t=12+i*38; real=FALLS[48000*t:48000*(t+SEC)]
    made=np.frombuffer(subprocess.run([R,str(SEC),str(9000+i)],capture_output=True,check=True).stdout,'<f4').reshape(-1,2)
    put(real,names[2*i]); put(made,names[2*i+1]); w=rng.random()<.5
    pairs.append([names[2*i+1],names[2*i],1] if w else [names[2*i],names[2*i+1],0])
json.dump(pairs,open('pairs.json','w')); print(len(pairs),sum(os.path.getsize(f) for f in names)/1e6,'MB')
