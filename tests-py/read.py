"""read.py file W H [chatx chaty chats]: doc ma vach moi khung bang ffmpeg, in cac doan lien tuc"""
import sys, subprocess, numpy as np
N=20
def frames(f,W,H):
    p=subprocess.Popen(['ffmpeg','-v','error','-i',f,'-map','0:v','-fps_mode','passthrough','-pix_fmt','gray','-f','rawvideo','-'],stdout=subprocess.PIPE,bufsize=1<<24)
    while True:
        b=p.stdout.read(W*H)
        if len(b)<W*H: break
        yield np.frombuffer(b,np.uint8).reshape(H,W)
def code(im,x0,y0,s):
    n=0
    for b in range(N):
        c=im[int(y0+s*.3):int(y0+s*.7)+1, int(x0+b*s+s*.3):int(x0+b*s+s*.7)+1].mean()
        if c>125: n|=1<<b
    return n
def runs(v):
    o=[]
    for i,x in enumerate(v):
        if o and x==o[-1][1]+1: o[-1][1]=x
        else: o.append([x,x,i])
    return [(a,b,i) for a,b,i in o]
if __name__=='__main__':
    f,W,H=sys.argv[1],int(sys.argv[2]),int(sys.argv[3]); s=max(8,W//64)
    v=[];c=[]
    ch=list(map(float,sys.argv[4:7])) if len(sys.argv)>4 else None
    for im in frames(f,W,H):
        v.append(code(im,s,s,s))
        if ch: c.append(code(im,ch[0]+ch[2],ch[1]+ch[2],ch[2]))
    r=runs(v); print('khung',len(v),'doan',r[:20], '...' if len(r)>20 else '')
    if ch:
        d=[a-b for a,b in zip(v,c)]; print('lech video-chat', {x:d.count(x) for x in set(d)} if len(set(d))<12 else sorted(set(d))[:30])
