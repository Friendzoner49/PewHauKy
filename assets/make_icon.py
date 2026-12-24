"""Draws the logo: python3 assets/make_icon.py <output folder>. Needs Pillow."""
from PIL import Image, ImageDraw
import sys
BG=(0x12,0x5f,0xd6); WH=(255,255,255); YE=(0xff,0xc8,0x1e); WIN=(0xbf,0xd9,0xfb)
def shapes(kind):
    """toa do trong o 256x256; kind: 'full' (>=48), 's' (24-32), 'xs' (16)"""
    s=[('rr',(0,0,256,256),50,BG)]
    if kind=='full':
        bolt=[(160,12),(82,138),(124,138),(96,244),(176,110),(133,110),(180,12)]
        top,bot,dy,gap=68,188,11,9
        L,R=20,236
        for side in (0,1):
            d=-dy if side==0 else dy
            x0,x1=(L,128) if side==0 else (128,R)
            s.append(('half',side,(x0,top+d,x1,bot+d),12))
            for k in range(3):
                cx=(L+14+k*31) if side==0 else (R-14-18-k*31)
                for cy in (top+d+11,bot+d-11-15): s.append(('rr',(cx,cy,cx+18,cy+15),4,BG,side))
            w=(L+14,top+d+37,x1,bot+d-37) if side==0 else (x0,top+d+37,R-14,bot+d-37)
            s.append(('rr',w,5,WIN,side))
    elif kind=='s':
        bolt=[(164,8),(70,142),(122,142),(88,248),(188,106),(136,106),(190,8)]
        top,bot,dy,gap=62,194,12,14
        L,R=14,242
        for side in (0,1):
            d=-dy if side==0 else dy
            x0,x1=(L,128) if side==0 else (128,R)
            s.append(('half',side,(x0,top+d,x1,bot+d),12))
            for k in range(2):
                cx=(L+16+k*44) if side==0 else (R-16-26-k*44)
                for cy in (top+d+16,bot+d-16-26): s.append(('rr',(cx,cy,cx+26,cy+26),3,BG,side))
    else:
        bolt=[(168,0),(64,144),(120,144),(88,256),(196,104),(140,104),(200,0)]
        top,bot,dy,gap=48,208,0,16
        L,R=16,240
        for side in (0,1):
            x0,x1=(L,128) if side==0 else (128,R)
            s.append(('half',side,(x0,top,x1,bot),0))
            cx=L+16 if side==0 else R-16-32
            for cy in (top+16,bot-48): s.append(('rr',(cx,cy,cx+32,cy+32),0,BG,side))
    # bo lo phim cham vao vien tia set
    m=Image.new('L',(256,256),0); e=ImageDraw.Draw(m); e.polygon(bolt,fill=255); e.line(bolt+bolt[:2],fill=255,width=2*gap+4,joint='curve')
    s=[x for x in s if not(kind=='full' and x[0]=='rr' and len(x)==5 and x[3]==BG and m.crop(x[1]).getbbox())]
    return s,bolt,gap
def draw(px,kind,ss=8):
    n=px*ss; k=n/256
    S,bolt,gap=shapes(kind)
    im=Image.new('RGBA',(n,n),(0,0,0,0)); d=ImageDraw.Draw(im)
    sc=lambda b:tuple(v*k for v in b)
    # duong giua tia set chia hai nua
    f=lambda c:c+(255,)
    d.rounded_rectangle((0,0,n-1,n-1),50*k,fill=f(BG))
    for x in S[1:]:
        if x[0]=='half': d.rounded_rectangle(sc(x[2]),x[3]*k,fill=f(WH)); xx=128*k; b=sc(x[2]); d.rectangle((b[2]-20*k,b[1],b[2],b[3]) if x[1]==0 else (b[0],b[1],b[0]+20*k,b[3]),fill=f(WH))
        else: d.rounded_rectangle(sc(x[1]),x[2]*k,fill=f(x[3]))
    P=[(a*k,b*k) for a,b in bolt]
    w=2*gap*k
    d.line(P+[P[0],P[1]],fill=f(BG),width=int(w),joint='curve'); d.polygon(P,fill=f(BG)); d.polygon(P,fill=f(YE))
    m=Image.new('L',(n,n),0); ImageDraw.Draw(m).rounded_rectangle((0,0,n-1,n-1),50*k,fill=255); im.putalpha(m)
    return im.resize((px,px),Image.LANCZOS)
def svg():
    S,bolt,gap=shapes('full'); h=lambda c:'#%02x%02x%02x'%c
    o=['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" role="img" aria-label="PewHauKy">',f'<clipPath id="o"><rect width="256" height="256" rx="50"/></clipPath><g clip-path="url(#o)"><rect width="256" height="256" fill="{h(BG)}"/>']
    for x in S[1:]:
        if x[0]=='half':
            a,b,c,e=x[2]; o.append(f'<rect x="{a}" y="{b}" width="{c-a}" height="{e-b}" rx="{x[3]}" fill="#fff"/>'); q=c-20 if x[1]==0 else a; o.append(f'<rect x="{q}" y="{b}" width="20" height="{e-b}" fill="#fff"/>')
        else:
            a,b,c,e=x[1]; o.append(f'<rect x="{a}" y="{b}" width="{c-a}" height="{e-b}" rx="{x[2]}" fill="{h(x[3])}"/>')
    p=' '.join(f'{a},{b}' for a,b in bolt)
    o.append(f'<polygon points="{p}" fill="{h(BG)}" stroke="{h(BG)}" stroke-width="{2*gap}" stroke-linejoin="round"/><polygon points="{p}" fill="{h(YE)}"/></g></svg>')
    return '\n'.join(o)+'\n'
kind=lambda p:'xs' if p<20 else 's' if p<=36 else 'full'
sz=[16,20,24,32,40,48,64,128,256]
# hinh nho hon o vuong 15%, chua vien trong suot quanh logo; so le chon sao cho van nam dung giua
def fit(p):
    w=round(p*.85); w+=(p-w)%2; i=draw(w,kind(w)); o=Image.new('RGBA',(p,p),(0,0,0,0)); o.paste(i,((p-w)//2,)*2); return o
ims={p:fit(p) for p in sz}
out=sys.argv[1]
draw(512,'full',4).save(out+'/logo.png'); ims[256].save(out+'/icon.png'); open(out+'/logo.svg','w').write(svg())
ims[256].save(out+'/icon.ico',sizes=[(p,p) for p in sz],append_images=[ims[p] for p in sz[:-1]])
