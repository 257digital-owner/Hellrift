"""Ground seen from close by: a square of laid stones and a square of soil, grass and chips of rock, both without seams.
Each holds light and dark (red) and which way the surface leans (green across, blue down)."""
import os
import numpy as np,cv2
N=512
def noise(rng,cells,oct_=1,soft=1.):
    out=np.zeros((N,N),np.float32); a=1.
    for o in range(oct_):
        c=min(cells*2**o,N); g=rng.rand(c,c).astype(np.float32); g=np.pad(g,3,mode='wrap'); s=N/c; big=cv2.resize(g,None,fx=s,fy=s,interpolation=cv2.INTER_CUBIC); m=int(round(3*s)); out+=a*(big[m:m+N,m:m+N]-.5); a*=.5
    return out
def wrap(f,img,*k): p=np.pad(img,64,mode='wrap'); return f(p,*k)[64:-64,64:-64]
blur=lambda i,s: wrap(lambda p:cv2.GaussianBlur(p,(0,0),s),i)
def stones(seed=5,rows=13):
    """Flagstones, set in rows that are not quite straight."""
    rng=np.random.RandomState(seed); pts=[]
    for r in range(rows):
        n=rng.randint(8,12); o=rng.rand()
        for i in range(n): pts.append(((i+o+rng.uniform(-.16,.16))*N/n%N,(r+.5+rng.uniform(-.20,.20))*N/rows))
    p=np.array(pts); y,x=np.mgrid[:N,:N].astype(np.float32); wx,wy=noise(rng,9,4)*15,noise(rng,9,4)*15; d1=np.full((N,N),1e9,np.float32); d2=d1.copy(); who=np.zeros((N,N),int)
    for i,(a,b) in enumerate(p):
        dx=np.abs(x+wx-a); dx=np.minimum(dx%N,N-dx%N); dy=np.abs(y+wy-b); dy=np.minimum(dy%N,N-dy%N); d=np.maximum(dx*.86,dy*1.18)*.55+np.hypot(dx*.9,dy*1.2)*.45
        n=d<d1; d2=np.where(n,d1,np.minimum(d2,d)); who=np.where(n,i,who); d1=np.where(n,d,d1)
    e=np.clip((d2-d1-.6-3.2*np.clip(noise(rng,14,3)+.12,0,1))/5.5,0,1); e=e*e*(3-2*e); tone=rng.uniform(-.17,.17,len(p))[who]; lean=rng.uniform(-1,1,(len(p),2))[who]; h=e*8+(lean[...,0]*(x%64-32)+lean[...,1]*(y%64-32))*.02*e+noise(rng,20,5)*13*e; crack=np.abs(noise(rng,9,4)); c=np.exp(-(crack/.012)**2)*(rng.rand(len(p))>.8)[who]; h-=c*5
    lum=.5+(e-.9)*.34+tone*e*.8+noise(rng,24,5)*.34+noise(rng,120,3)*.26-c*.12; return pack(lum,h,1.)
def soil(seed=11):
    rng=np.random.RandomState(seed); h=noise(rng,6,7)*34; lum=.5+noise(rng,10,6)*.42; y,x=np.mgrid[:N,:N]
    im=np.zeros((N,N),np.float32); hi=np.zeros((N,N),np.float32)      # chips of rock
    for _ in range(190):
        a,b=rng.randint(0,N,2); r=rng.uniform(2.5,11)*(1 if rng.rand()<.86 else 1.9); k=rng.randint(5,8); an=np.sort(rng.rand(k))*2*np.pi; q=np.c_[a+np.cos(an)*r*rng.uniform(.7,1.2,k),b+np.sin(an)*r*.8*rng.uniform(.7,1.2,k)]; t=rng.uniform(.10,.34)
        for ox in (-N,0,N):
            for oy in (-N,0,N):
                if -40<a+ox<N+40 and -40<b+oy<N+40: cv2.fillPoly(im,[np.int32((q+[ox,oy])*16)],t,cv2.LINE_AA,4); cv2.fillPoly(hi,[np.int32((q+[ox,oy])*16)],float(5+r*.7),cv2.LINE_AA,4)
    gr=np.zeros((N,N),np.float32)                                     # blades of grass, in tufts
    tuft=noise(rng,9,3)
    for _ in range(15000):
        a,b=rng.randint(0,N,2)
        if tuft[b,a]<.03: continue
        l=rng.uniform(5,14); t=rng.uniform(-.6,.6)-np.pi/2; q=(int(a+np.cos(t)*l),int(b+np.sin(t)*l)); v=rng.uniform(-.24,.36)
        cv2.line(gr,(a,b),q,v,1,cv2.LINE_AA)
    sh=np.roll(np.roll(im,2,0),2,1); lum=lum-.30*(sh>0.02)*(im<=.02)+im*.8*(1+noise(rng,60,3)*1.6)+gr; return pack(lum,h+blur(hi,.8)+gr*16,1.)
def pack(lum,h,k):
    lum=lum-blur(lum,60)+.5; hx=(np.roll(h,-1,1)-np.roll(h,1,1))*.10*k; hy=(np.roll(h,-1,0)-np.roll(h,1,0))*.10*k; return np.clip(np.dstack([lum,.5-hx,.5-hy]),0,1).astype(np.float32)
def sheet(): return np.hstack([stones(),soil()])
if __name__=='__main__':
    s=sheet(); cv2.imwrite(os.path.join(os.path.dirname(os.path.abspath(__file__)),'../../assets/fx/ground.jpg'),(s[...,::-1]*255).astype(np.uint8),[1,92])
