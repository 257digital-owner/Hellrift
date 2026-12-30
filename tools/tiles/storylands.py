#!/usr/bin/env python3
"""The ground and walls of the five story lands, `python3 storylands.py [PREVIEW]`: sand, storm, marrow, library and mine.

Each starts from a sheet of the game's own stone, takes the colours of its painting, and gets walls and weather of its own:
drifted sand, sea foam, giant ribs, shelves of books, mine timbers and crystal. Relief and shine follow the paint."""
import cv2,numpy as np,os,sys
T=os.path.join(os.path.dirname(os.path.abspath(__file__)),'../../assets/tiles/')
N=1024; rng=np.random.default_rng(7)
def load(n): return [cv2.resize(cv2.imread(f'{T}{n}{k}.jpg'),(N,N),interpolation=cv2.INTER_CUBIC).astype(np.float32) for k in ('','.map','.glow')]
def noise(c,oct=4,sx=1,sy=1):
    o=np.zeros((N,N),np.float32); a=1.
    for k in range(oct):
        g=rng.random((c*2**k*sy,c*2**k*sx)).astype(np.float32); g=np.pad(g,2,'wrap'); b=cv2.resize(g,(int(N*g.shape[1]/(c*2**k*sx)),int(N*g.shape[0]/(c*2**k*sy))),interpolation=cv2.INTER_CUBIC); y,x=[(s-N)//2 for s in b.shape]; o+=b[y:y+N,x:x+N]*a; a*=.5
    return (o-o.min())/(o.max()-o.min())
lum=lambda c:c@np.array([.12,.58,.30],np.float32)
def tone(c,dark,mid,light,keep=.0):
    """Repaints by brightness, holding `keep` of the old colour. Colours are red, green, blue."""
    l=np.clip(lum(c)/255,0,1)[...,None]; d,m,h=[np.array(v[::-1],np.float32) for v in (dark,mid,light)]
    n=np.where(l<.45,d+(m-d)*(l/.45),m+(h-m)*((l-.45)/.55)); return n*(1-keep)+c*keep
def relief(c,k=1.,gloss=None,old=None):
    """Which way the paint faces, and how it shines: red across, green down, blue the shine."""
    l=cv2.GaussianBlur(lum(c).astype(np.float32),(0,0),1.6); gx=cv2.Sobel(l,cv2.CV_32F,1,0,scale=.125)*k; gy=cv2.Sobel(l,cv2.CV_32F,0,1,scale=.125)*k
    m=np.dstack([np.full((N,N),110.,np.float32) if gloss is None else gloss,127-np.clip(gy*3,-90,90),127-np.clip(gx*3,-90,90)]); return m
def over(base,paint,a): a=a[...,None] if a.ndim==2 else a; return base*(1-a)+paint*a
def bays(): return [(i*128,(i+1)*128) for i in range(8)]
def rect(c,x0,y0,x1,y1,col,edge=None,t=2):
    cv2.rectangle(c,(int(x0),int(y0)),(int(x1),int(y1)),col[::-1],-1,cv2.LINE_AA)
    if edge: cv2.rectangle(c,(int(x0),int(y0)),(int(x1),int(y1)),edge[::-1],t,cv2.LINE_AA)
def grain(c,mask,amt,sx=1,sy=1): g=noise(24,4,sx,sy)-.5; c+= (g*amt)[...,None]*mask[...,None]; return c
def shadebox(c,x0,y0,x1,y1,k=.55,w=10):
    """Darkness gathering inside an opening."""
    Y,X=np.mgrid[y0:y1,x0:x1].astype(np.float32); d=np.minimum(np.minimum(X-x0,x1-X),np.minimum((Y-y0)*.7,y1-Y)); c[y0:y1,x0:x1]*=(k+(1-k)*np.clip(d/w,0,1))[...,None]
def arch(x0,x1,y0,y1):
    m=np.zeros((N,N),np.uint8); w=x1-x0; cv2.rectangle(m,(x0,y0+w//2),(x1,y1),1,-1); 
    p=[]; R=w*.95
    for s in (0,1):
        cx=x0+R if s==0 else x1-R
        for t in np.linspace(0,1,14):
            a=np.arccos((R-w/2)/R)*t if s==0 else np.arccos((R-w/2)/R)*(1-t); p.append((cx-R*np.cos(a),y0+w//2-R*np.sin(a)) if s==0 else (cx+R*np.cos(a),y0+w//2-R*np.sin(a)))
    cv2.fillPoly(m,[np.int32(p+[(x1,y0+w//2+2),(x0,y0+w//2+2)])],1); return m
def frame(c,m,col,t=9):
    e=cv2.dilate(m,np.ones((2*t+1,2*t+1),np.uint8))-m; e[228:]=0; e=cv2.GaussianBlur(e.astype(np.float32),(0,0),1); g=noise(40,3)[...,None]; return over(c,np.array(col[::-1],np.float32)*(.72+.5*g),e),e
def save(n,c,m,g,wet=None):
    c=np.clip(c,0,255); cv2.imwrite(T+n+'.jpg',c.astype(np.uint8),[1,84]); cv2.imwrite(T+n+'.map.jpg',cv2.resize(np.clip(m,0,255).astype(np.uint8),(512,512),interpolation=cv2.INTER_AREA),[1,84]); cv2.imwrite(T+n+'.glow.jpg',cv2.resize(np.clip(g,0,255).astype(np.uint8),(512,512),interpolation=cv2.INTER_AREA),[1,86]); out.append((n,c.astype(np.uint8)))
out=[]; Y,X=np.mgrid[:N,:N].astype(np.float32); FL=np.clip((Y-256)/20,0,1); WALL=1-np.clip((Y-226)/3,0,1)
# ---------------------------------------------------------------- sand: sun-bleached blocks, dark arches, drifts over the flags
c,m,g=load('chalk'); h,hm,hg=load('hall'); c=tone(c,(44,30,20),(158,124,82),(226,192,140)); g*=0
wall=tone(load('heath')[0],(48,33,22),(150,116,76),(214,180,130)); b=noise(60,3); blocks=wall.copy(); blocks[:228]=np.array([96,138,176],np.float32)[None,None]*(.72+.5*b[:228,:,None])
for y in range(20,228,34):
    off=0 if (y//34)%2 else 32
    cv2.line(blocks,(0,y),(N,y),(34,50,68),3)
    for x in range(off,N,64): cv2.line(blocks,(x,y),(x,y+34),(34,50,68),3)
blocks=np.minimum(blocks,255); c[:228]=over(c,blocks,WALL)[:228]
for i,(x0,x1) in enumerate(bays()):
    if i%4 in (0,2):
        a=arch(x0+30,x1-30,44,228); c,e=frame(c,a,(206,170,118)); inside=np.array([14,20,30],np.float32)*(1+1.6*np.clip((Y-90)/140,0,1))[...,None]; c=over(c,inside,cv2.GaussianBlur(a.astype(np.float32),(0,0),.8)*(Y<229)); heap=np.clip((Y-(206-26*np.sin((X-x0-10)/108*np.pi)))/5,0,1)*a*(Y<229); c=over(c,np.array([112,164,208],np.float32)*(.8+.35*b[...,None]),heap)
    elif i%4==1:   # a worn sun disc
        for r,k in ((40,1.),(32,.72),(24,1.05),(9,.7)): cv2.circle(c,((x0+x1)//2,112),r,(int(118*k),int(166*k),int(208*k)),-1,cv2.LINE_AA)
        for a_ in range(16): t=a_*np.pi/8; cv2.line(c,(int((x0+x1)/2+42*np.cos(t)),int(112+42*np.sin(t))),(int((x0+x1)/2+54*np.cos(t)),int(112+54*np.sin(t))),(104,150,190),5,cv2.LINE_AA)
dune=noise(5,5); rip=.5+.5*np.sin((Y*.42+noise(6,3)*46)); sand=np.array([104,158,206],np.float32)*(.80+.20*rip+.16*(noise(120,2)-.5))[...,None]
gapm=np.clip((95-lum(c))/45,0,1)*FL; d=np.clip((dune-.56)*7,0,1)*FL; d=np.maximum(d,gapm*.86); d[768:]*=np.where(X[768:]<384,.25,.6); c=over(c,sand,d); c=grain(c,WALL,34)
save('sand',c,relief(c,1.15,np.clip(70+60*(1-d)*FL,0,255)),g)
# ---------------------------------------------------------------- storm: black sea slate, rain-wet, foam in the joints
c,m,g=load('coast'); q=tone(c,(8,12,16),(62,76,84),(150,170,176)); c=q; vein=np.clip(g.max(2)/255,0,1)[...,None]; c=over(c,np.array([255,150,190],np.float32),np.clip(vein*1.2,0,1)); g=g.max(2,keepdims=True)*np.array([1.,.62,.80],np.float32)
base=c.copy(); hh=tone(load('heath')[0],(8,12,15),(58,70,76),(140,156,160))
for i,(x0,x1) in enumerate(bays()):
    a=arch(x0+26,x1-26,40,228)
    if i%2==0:
        c,e=frame(c,a,(92,104,108)); sky=np.array([92,72,62],np.float32)*(1.25-.75*np.clip((Y-40)/150,0,1))[...,None]; sea=np.array([66,64,34],np.float32)*(.8+.7*(noise(30,3,1,3)>.62))[...,None]; ins=np.where(Y[...,None]>150,sea,sky); c=over(c,ins,cv2.GaussianBlur(a.astype(np.float32),(0,0),.8)*(Y<229))
        if i%4==0:
            p=[(x0+70,46)]; 
            for k in range(7): p.append((p[-1][0]+int(rng.integers(-11,12)),p[-1][1]+15))
            for w,co in ((7,(190,90,150)),(3,(255,225,245))): cv2.polylines(c,[np.int32(p)],False,co,w,cv2.LINE_AA); cv2.polylines(g,[np.int32(p)],False,co,w,cv2.LINE_AA)
    else:
        for y in range(40,200,4): cv2.line(c,(x0+20+int(6*np.sin(y*.09)),y),(x0+24+int(6*np.sin(y*.09)),y),(70,92,60),2)
wetm=np.clip((noise(7,4)-.5)*5,0,1)*FL; foam=np.clip((noise(26,4)-.70)*9,0,1)*np.clip((60-lum(c))/30,0,1)*FL; c=c*(1-.34*wetm[...,None]); c=over(c,np.array([196,200,186],np.float32),foam*.8)
save('storm',c,relief(c,1.,np.clip(118+118*wetm,0,255)),g)
# ---------------------------------------------------------------- marrow: cold bone and slate under grey moss
c,m,g=load('chalk'); keep=np.clip((lum(c)-150)/60,0,1)*WALL; c=over(tone(c,(10,13,18),(84,92,100),(188,194,192)),tone(c,(30,28,24),(150,142,122),(232,224,200)),keep); moss=np.clip((noise(9,5)-.60)*8,0,1)*np.clip((130-lum(c))/60,0,1); c=over(c,np.array([74,96,84],np.float32)*(.6+.8*noise(150,2))[...,None],moss*.75)
eye=np.clip(g.max(2)/255,0,1)[...,None]; c=over(c,np.array([235,150,245],np.float32),np.clip(cv2.GaussianBlur(eye[...,0],(0,0),2)*1.3,0,1)*WALL); g=g.max(2,keepdims=True)*np.array([1.,.55,.95],np.float32)*WALL[...,None]
for _ in range(26):    # splinters of bone set in the floor
    x,y=int(rng.integers(20,1000)),int(rng.integers(300,760)); a=rng.random()*3.14; l=rng.integers(16,40); p=(int(x+l*np.cos(a)),int(y+l*np.sin(a))); cv2.line(c,(x+2,y+3),(p[0]+2,p[1]+3),(18,16,14),9,cv2.LINE_AA); cv2.line(c,(x,y),p,(166,184,190),7,cv2.LINE_AA); cv2.line(c,(x,y-1),(p[0],p[1]-1),(206,220,224),3,cv2.LINE_AA); [cv2.circle(c,q_,6,(186,202,208),-1,cv2.LINE_AA) for q_ in ((x,y),p)]
save('marrow',c,relief(c,1.05,np.clip(92+30*noise(8,3),0,255)),g)
# ---------------------------------------------------------------- library: wet marble, and shelves to the ceiling
c,m,g=load('frost'); c=tone(c,(14,20,20),(116,128,122),(214,224,214)); vein=np.abs(noise(6,5)-.5); vein=np.clip((.018-vein)/.018,0,1)*FL; c=over(c,np.array([88,104,86],np.float32),vein*.6); g*=0
c[:228]=over(c,np.array([46,58,52],np.float32)*(.75+.5*noise(60,3))[...,None],WALL)[:228]
books=[(96,34,28),(34,58,44),(52,40,70),(110,78,36),(30,44,66),(78,60,44),(60,24,30),(44,66,58)]
for i,(x0,x1) in enumerate(bays()):
    if i%4==2:
        a=arch(x0+34,x1-34,46,228); c,e=frame(c,a,(134,146,136)); gl=np.array([92,190,84],np.float32)*(1.2-.6*np.clip((Y-60)/160,0,1))[...,None]*(.7+.5*noise(20,3))[...,None]; am=cv2.GaussianBlur(a.astype(np.float32),(0,0),.8)*(Y<229); c=over(c,gl,am)
        for x in range(x0+34,x1-33,15): cv2.line(c,(x,48),(x,227),(26,34,28),2)
        for y in range(70,228,26): cv2.line(c,(x0+34,y),(x1-34,y),(26,34,28),2)
        g=over(g,gl*.8,am*(lum(c)>70)); continue
    rect(c,x0+6,22,x1-6,227,(58,40,26),(98,72,44),4); rect(c,x0+13,32,x1-13,222,(10,9,8))
    for y in range(32,222,38):
        x=x0+14
        while x<x1-18:
            w=int(rng.integers(6,13)); hgt=int(rng.integers(22,33)); lean=int(rng.integers(-5,6)) if rng.random()<.16 else 0; co=np.array(books[rng.integers(8)])*(.75+.6*rng.random())
            if rng.random()>.10:
                p=np.int32([(x+lean,y+36-hgt),(x+w-1+lean,y+36-hgt),(x+w-1,y+35),(x,y+35)]); cv2.fillPoly(c,[p],[float(v) for v in co[::-1]],cv2.LINE_AA); cv2.line(c,(x+1+lean,y+37-hgt),(x+1,y+34),[float(min(255,v*1.5)) for v in co[::-1]],1,cv2.LINE_AA)
                for k in (.25,.75): yy=int(y+36-hgt*(1-k)); cv2.line(c,(x+1,yy),(x+w-2,yy),(58,132,170),1)
            x+=w+1
        rect(c,x0+10,y+35,x1-10,y+39,(92,66,40))
wetm=np.clip((noise(6,4)-.44)*5,0,1)*FL; c=c*(1-.26*wetm[...,None])
save('library',c,relief(c,1.,np.clip(128+122*wetm,0,255)*FL+70*(1-FL)),g)
# ---------------------------------------------------------------- mine: brown rock held up by timber, and the crystal in it
c,m,g=load('crater'); f=g.max(2)/255; c=over(tone(c,(16,11,8),(98,76,58),(178,148,118)),np.array([255,190,96],np.float32),np.clip(f*1.25,0,1)); g=g.max(2,keepdims=True)*np.array([1.,.72,.34],np.float32)
rock=noise(14,5); r=np.array([50,62,76],np.float32)*(.35+1.1*rock)[...,None]; cr=np.clip((.05-np.abs(noise(9,4)-.5))/.05,0,1); r*=1-.55*cr[...,None]; c[:228]=over(c,r,WALL)[:228]; g[:228]=0
wood=noise(8,4,1,10); wood2=noise(8,4,10,1)
def beam(x0,y0,x1,y1,w=9):
    a=np.zeros((N,N),np.float32); cv2.line(a,(x0,y0),(x1,y1),1.,w*2,cv2.LINE_AA); s=np.zeros((N,N),np.float32); cv2.line(s,(x0+5,y0+7),(x1+5,y1+7),1.,w*2+4,cv2.LINE_AA); global c; vert=abs(y1-y0)>abs(x1-x0); t=(wood if not vert else wood2)[...,None]; c=c*(1-.6*cv2.GaussianBlur(s,(0,0),3)*(Y<228))[...,None]; c=over(c,np.array([52,82,118],np.float32)*(.45+1.0*t),a*(Y<228))
def crystal(cx,by,n,s):
    for k in range(n):
        a=(k-(n-1)/2)*.34+rng.normal()*.06; l=s*(1-.22*abs(k-(n-1)/2))*(.85+.3*rng.random()); w=l*.17; d=np.array([np.sin(a),-np.cos(a)]); p=np.array([d[1],-d[0]]); b=np.array([cx+(k-(n-1)/2)*s*.16,by]); q=[b+p*w,b+d*l*.78+p*w,b+d*l,b+d*l*.78-p*w,b-p*w]
        cv2.fillPoly(c,[np.int32(q)],(214,142,48),cv2.LINE_AA); cv2.fillPoly(c,[np.int32([q[0],q[1],q[2],b+d*l*.78,b])],(255,214,132),cv2.LINE_AA); cv2.fillPoly(g,[np.int32(q)],(230,160,72),cv2.LINE_AA)
for i,(x0,x1) in enumerate(bays()):
    beam(x0+12,24,x0+12,228); beam(x0,34,x1,34,11)
    if i%4==1: crystal(x0+70,226,5,92)
    elif i%4==3: beam(x0+16,190,x1-8,60,7); crystal(x0+92,226,3,54)
    elif i%4==0: a=arch(x0+34,x1-18,70,228); c=over(c,np.array([10,8,8],np.float32)+0*c,cv2.GaussianBlur(a.astype(np.float32),(0,0),1)*(Y<229)); beam(x0+34,72,x0+34,228,6); beam(x1-18,72,x1-18,228,6); beam(x0+28,74,x1-12,74,8)
    else: beam(x0+16,60,x1-8,190,7)
dirt=np.clip((noise(6,5)-.50)*5,0,1)*FL; dirt[768:]*=.4; c=over(c,np.array([46,66,88],np.float32)*(.65+.6*noise(70,4))[...,None],dirt*.8)
save('mine',c,relief(c,1.1,np.clip(84+40*(1-dirt)*FL,0,255)),g)
if len(sys.argv)>1: cv2.imwrite(sys.argv[1],np.hstack([cv2.resize(o,(640,640),interpolation=cv2.INTER_AREA) for _,o in out]))
