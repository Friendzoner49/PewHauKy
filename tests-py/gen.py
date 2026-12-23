"""Tao video thu: moi khung co ma vach so thu tu khung; tieng doi cao do moi giay.
gen.py video out.mp4 W H FPSn FPSd SECS [codec args...]   |  gen.py chat out.mov W H FPS SECS boxw boxh [x y]"""
import sys, subprocess, numpy as np
N=20
def bars(img, n, x0, y0, s, on, off):
    for b in range(N):
        img[y0:y0+s, x0+b*s:x0+(b+1)*s] = on if (n>>b)&1 else off
if sys.argv[1]=='video':
    out,W,H,fn,fd,secs=sys.argv[2],*map(int,sys.argv[3:8]); extra=sys.argv[8:] or ['-c:v','libx264','-preset','ultrafast','-g','60','-bf','2','-b:v','3M']
    fps=fn/fd; n=int(secs*fps)
    sr=48000; t=np.arange(int(sr*secs)); sec=t//sr; f=300+20*(sec%60)
    a=(np.sin(2*np.pi*f*((t%sr)/sr))*0.3*32767).astype('<i2'); a.tofile(out+'.pcm')
    yy,xx=np.mgrid[0:H,0:W]; base=np.zeros((H*3//2,W),np.uint8); base[:H]=60+((xx//8+yy//8)%64); base[H:]=128
    rng=np.random.default_rng(1); base[H//2:H,:]=np.clip(base[H//2:H,:].astype(int)+rng.integers(-20,20,(H-H//2,W)),16,235)
    p=subprocess.Popen(['ffmpeg','-v','error','-y','-f','rawvideo','-pix_fmt','yuv420p','-s',f'{W}x{H}','-framerate',f'{fn}/{fd}','-i','-','-f','s16le','-ar',str(sr),'-ac','1','-i',out+'.pcm','-c:a','aac','-b:a','128k','-ac','2','-colorspace','bt709','-color_primaries','bt709','-color_trc','bt709','-color_range','tv',*extra,'-shortest',out],stdin=subprocess.PIPE)
    s=max(8,W//64)
    for i in range(n):
        bars(base,i,s,s,s,235,16)
        x=(i*7)%(W-80); im=base.copy(); im[H//2:H//2+60,x:x+80]=200; p.stdin.write(im.tobytes())
    p.stdin.close(); p.wait()
else:
    out,W,H,fps,secs,bw,bh=sys.argv[2],*map(int,sys.argv[3:9]); x,y=(map(int,sys.argv[9:11]) if len(sys.argv)>9 else (0,0))
    codec=sys.argv[11:] or ['-c:v','prores_ks','-profile:v','4444xq','-pix_fmt','yuva444p10le','-alpha_bits','16','-vendor','apl0','-qscale:v','2']
    p=subprocess.Popen(['ffmpeg','-v','error','-y','-f','rawvideo','-pix_fmt','rgba','-s',f'{W}x{H}','-framerate',str(fps),'-i','-',*codec,out],stdin=subprocess.PIPE)
    s=bw//(N+2)
    for i in range(secs*fps):
        im=np.zeros((H,W,4),np.uint8); b=im[y:y+bh,x:x+bw]; b[:]=(200,30,60,128); 
        bars(b,i//10*10 if '--hold' in sys.argv else i,s,s,s,(255,255,255,255),(0,0,0,255)); b[bh//2:,: ]=(40,220,90,255); p.stdin.write(im.tobytes())
    p.stdin.close(); p.wait()
