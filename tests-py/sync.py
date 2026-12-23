"""sync.py file W H : so moc doi giay cua tieng voi moc doi giay cua hinh (theo thoi gian ghi trong file)"""
import sys, subprocess, numpy as np, json
sys.path.insert(0,__import__('os').path.dirname(__import__('os').path.abspath(__file__))); from read import frames, code
f,W,H=sys.argv[1],int(sys.argv[2]),int(sys.argv[3]); fps=float(sys.argv[4]) if len(sys.argv)>4 else 30
s=max(8,W//64); v=[code(im,s,s,s) for im in frames(f,W,H)]
st=[float(x) for x in subprocess.run(['ffprobe','-v','error','-show_entries','stream=start_time','-of','csv=p=0',f],capture_output=True,text=True).stdout.split()]
sr=48000; a=np.frombuffer(subprocess.run(['ffmpeg','-v','error','-i',f,'-ac','1','-ar',str(sr),'-f','s16le','-'],capture_output=True).stdout,'<i2').astype(float)/32768
def tone(i,sec,w=960):
    x=a[i:i+w]; t=np.arange(len(x))/sr; return abs((x*np.exp(-2j*np.pi*(300+20*(sec%60))*t)).sum())
d=[]
for i in range(1,len(v)):
    if v[i]==v[i-1]+1 and v[i]%round(fps)==0:
        sec=v[i]//round(fps); c=int((st[0]+i/fps-st[1])*sr)
        # diem can bang giua hai cao do
        best=min(range(c-4800,c+4800,24),key=lambda m:-(tone(m-1920,sec-1,1920)+tone(m,sec,1920)))
        d.append((best-c)/sr*1000)
print('start',st,'lech tieng-hinh ms: tb %.1f min %.1f max %.1f n=%d'%(np.mean(d),min(d),max(d),len(d)))
