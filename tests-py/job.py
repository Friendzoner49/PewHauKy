"""tao file viec xuat. job.py ra.json out enc smart WxH fps  [clip.mp4 'a-b,c-d' [chat.mov x y w offset]]..."""
import sys, json, subprocess, os
exe=os.environ.get('PEW',os.path.expanduser('~/pewhauky/target/release/pewhauky'))
def info(p): return json.loads(subprocess.run([exe,'--info',p],capture_output=True,text=True).stdout.splitlines()[0])['Ok']
def mk(path,out,enc,smart,size,fps,clips,kbps=5000,q='fast',container='mp4',ffmpeg='/usr/local/bin/ffmpeg'):
    W,H=map(int,size.split('x')); fn,fd=(map(int,fps.split('/')) if '/' in fps else (int(fps),1))
    cs=[]
    for c in clips:
        i=info(c['p']); keeps=[(round(a*1e6),round(b*1e6)) for a,b in c.get('k',[(0,i['dur']/1e6)])]
        cs.append(dict(path=os.path.abspath(c['p']),info=i,keeps=keeps,chats=[dict(path=os.path.abspath(h['p']),info=info(h['p']),offset=round(h.get('off',0)*1e6),x=h['x'],y=h['y'],w=h['w'],opacity=h.get('op',1.0),on=True) for h in c.get('chat',[])]))
    json.dump(dict(clips=cs,out=os.path.abspath(out),container=container,enc=dict(name=enc,w=W,h=H,fps=[fn,fd],kbps=kbps,max_kbps=kbps*3//2,quality=q,ffmpeg=ffmpeg,m709=True),smart=smart,audio_kbps=384,fallback=[]),open(path,'w'))
def run(*a,**k):
    mk('/tmp/j.json',*a,**k); r=subprocess.run([exe,'--export','/tmp/j.json'],capture_output=True,text=True); l=r.stdout.strip().splitlines()
    print(os.path.basename(a[0]), l[-1] if l else r.stderr[-500:])
