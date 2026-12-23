"""audio.py file: do cao do -> giay goc cua tieng tai tung moc 0.1s; in moc chuyen"""
import sys, subprocess, numpy as np
f=sys.argv[1]; sr=48000
a=np.frombuffer(subprocess.run(['ffmpeg','-v','error','-i',f,'-ac','1','-ar',str(sr),'-f','s16le','-'],capture_output=True).stdout,'<i2').astype(float)/32768
print('dai',len(a)/sr)
w=2400; last=None; o=[]
for i in range(0,len(a)-w,480):
    x=a[i:i+w]*np.hanning(w); sp=np.abs(np.fft.rfft(x,48000)); k=sp[250:1600].argmax()+250; s=(k-300)/20
    s=round(s) if abs(s-round(s))<.2 and sp.max()>5 else None
    if s!=last and s is not None: o.append((round((i+w/2)/sr,3),s)); last=s
print(o[:60])
