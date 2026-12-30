# Turns a sheet with a front, a side and a back view into a jointed, textured model.
import cv2,numpy as np,sys,json,struct,ctypes,os
from scipy.spatial import Delaunay
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
import cut as C
import carve,quilt,cloth
L=ctypes.CDLL(os.path.dirname(os.path.abspath(__file__))+'/help.so'); fp=lambda a:a.ctypes.data_as(ctypes.c_void_p)
def raster(uv,at,tri,W,H,zi=-1,out=None,zb=None):
    uv=np.ascontiguousarray(uv,np.float32);at=np.ascontiguousarray(at,np.float32);tri=np.ascontiguousarray(tri,np.int32);n=at.shape[1]
    out=np.zeros((H,W,n),np.float32) if out is None else out; zb=np.full((H,W),-1e9,np.float32) if zb is None else zb
    L.raster(fp(uv),fp(at),n,fp(tri),len(tri),fp(out),fp(zb),W,H,zi); return out,zb
def thick(d): d=np.ascontiguousarray(d,np.float32); r=np.zeros_like(d); L.thick(fp(d),fp(r),d.shape[1],d.shape[0]); return r
JN=['body','chest','head','arm_l','arm_r','forearm_l','forearm_r','held_l','held_r','leg_l','leg_r','shin_l','shin_r','cape','skirt','tail']+[f'limb{i}' for i in range(8)]; J={n:i for i,n in enumerate(JN)}
blur=lambda a,s:cv2.GaussianBlur(a,(0,0),s)
def bleed(c,ok):
    w=ok.astype(np.float32); acc=c.astype(np.float32)*w[...,None]; out=acc.copy(); ow=w.copy()
    for k in range(0,9):
        s=1.2*2**k; 
        if s>max(c.shape[:2]): break
        f=max(1,min(int(s/3),min(c.shape[:2]))); a=cv2.resize(acc,None,fx=1/f,fy=1/f,interpolation=cv2.INTER_AREA) if f>1 else acc; b=cv2.resize(w,(a.shape[1],a.shape[0]),interpolation=cv2.INTER_AREA) if f>1 else w
        g=blur(a,s/f); gw=blur(b,s/f); g=cv2.resize(g,(c.shape[1],c.shape[0])); gw=cv2.resize(gw,(c.shape[1],c.shape[0])); m=(ow<.5)&(gw>2e-3); out[m]=g[m]/gw[m][:,None]; ow[m]=1
    out[ow<.5]=out[ow>=.5].mean(0) if (ow>=.5).any() else 0
    return out
def caps(sh,bones,grow=1.0,pad=0):
    m=np.zeros(sh,np.uint8); b=[(q[0],q[1],q[2]*grow+pad) for q in bones]
    if len(b)==1: cv2.circle(m,(int(b[0][0]),int(b[0][1])),int(b[0][2]),1,-1)
    for p,q in zip(b,b[1:]):
        n=max(2,int(np.hypot(p[0]-q[0],p[1]-q[1])/2))
        for t in np.linspace(0,1,n): cv2.circle(m,(int(round(p[0]+(q[0]-p[0])*t)),int(round(p[1]+(q[1]-p[1])*t))),max(1,int(p[2]+(q[2]-p[2])*t)),1,-1)
    return m
def along(P,bones):  # nearest place on a chain: (chain position, signed offset across, distance)
    P=np.asarray(P,float); best=np.full(len(P),1e18); T=np.zeros(len(P)); O=np.zeros(len(P))
    b=np.array([q[:2] for q in bones],float)
    if len(b)==1: d=P-b[0]; return np.zeros(len(P)),d[:,0],np.hypot(*d.T)
    for i in range(len(b)-1):
        d=b[i+1]-b[i]; l=np.hypot(*d)+1e-9; d=d/l; r=P-b[i]; t=(r@d)/l; lo=-9 if i==0 else 0; hi=9 if i==len(b)-2 else 1; tc=np.clip(t,lo,hi); e=r-tc[:,None]*l*d; ds=np.hypot(*e.T); o=r[:,0]*-d[1]+r[:,1]*d[0]; k=ds<best-1e-6; best[k]=ds[k]; T[k]=i+tc[k]; O[k]=o[k]
    return T,O,best
def onto(T,O,bones,sgn,rs):  # the same place on another view's chain
    b=np.array([q[:2] for q in bones],float); i=np.clip(np.floor(T).astype(int),0,max(len(b)-2,0)); f=T-i
    if len(b)==1: return b[0]+np.c_[O*sgn*rs,np.zeros(len(O))]
    d=b[i+1]-b[i]; l=np.hypot(*d.T)+1e-9; n=np.c_[-d[:,1],d[:,0]]/l[:,None]; return b[i]+d*f[:,None]+n*(O*sgn*rs)[:,None]
def lerpchain(T,v):
    v=np.asarray(v,float); i=np.clip(np.floor(T).astype(int),0,max(len(v)-2,0)); f=np.clip(T-i,0,1) if len(v)>1 else 0; return v[i]+(v[np.minimum(i+1,len(v)-1)]-v[i])*f
def sample(im,p): return np.concatenate([cv2.remap(im,q[:,0].astype(np.float32)[None],q[:,1].astype(np.float32)[None],cv2.INTER_LINEAR,borderMode=cv2.BORDER_REPLICATE)[0] for q in np.array_split(p,len(p)//30000+1)])
def views(n):
    P=f'/tmp/art/{n}.npz'
    if os.path.exists(P): z=np.load(P); return z['im'],z['m']
    im=cv2.imread(f'/tmp/art/{n}.png'); M=np.zeros((3,)+im.shape[:2],np.uint8)
    for v,((c,m),(x0,y0,x1,y1)) in enumerate(zip(C.cut(n),C.B[n])): M[v,y0:y0+m.shape[0],x0:x0+m.shape[1]]=m
    np.savez(P,im=im,m=M); return im,M
def other(n): return n[:-1]+{'l':'r','r':'l'}[n[-1]] if n[-2:] in('_l','_r') else n
def smooth(e): return e*e*(3-2*e)
class Model:
    relief_,least_,most_=0.,4.,1.
    def __init__(s,n,spec):
        s.n=n; s.sp=spec; s.im,s.M=views(n); s.sh=s.im.shape[:2]; s.fx,s.g=spec['f']; s.sx,s.sg,s.sk,s.sd=spec['s']; s.bx,s.bg,s.bk=spec['b']; s.flip=spec.get('bflip',False); s.out=[]; s.charts=[]; s.worth={}
        for v,ps in spec.get('erase',{}).items():
            for p in ps: cv2.fillPoly(s.M['fsb'.index(v)],[np.array(p)],0)
        for v,ps in spec.get('fill',{}).items():
            for p in ps: cv2.fillPoly(s.M['fsb'.index(v)],[np.array(p)],1)
        for v,cs in spec.get('fc',{}).items():
            for ch in cs: s.M['fsb'.index(v)]|=caps(s.sh,ch)
        hl=spec.get('halo',0)
        if hl:
            g=s.im.max(2).astype(np.float32)
            for v in range(3):
                m=s.M[v]
                for _ in range(hl): e=cv2.erode(m,np.ones((3,3),np.uint8)); ring=(m>0)&(e==0); m=np.where(ring&(g<spec.get('hl',70)),0,m).astype(np.uint8)
                s.M[v]=cv2.morphologyEx(m,cv2.MORPH_OPEN,np.ones((3,3),np.uint8))
        F=s.im.astype(np.float32); s.col=[bleed(F,cv2.erode(s.M[v],np.ones((3,3)),iterations=2)>0) for v in range(3)]
        Y,X=np.mgrid[:s.sh[0],:s.sh[1]]; s.XY=(X,Y); s.sp=dict(spec,pivots=dict(spec['pivots']))
        for p in spec['parts']:
            if 'drop' in p: k='shin_'+p['leg']; q=s.sp['pivots'][k]; s.sp['pivots'][k]=(q[0],q[1]+s.fallen(p,np.array([q[1]],float))[0])+tuple(q[2:])
    def stood(s,V,N=None):
        """Out of the painting and onto the ground: `pitch` undoes how far down the painter looked (the angle,
        and how high the ground then lies), `turn` faces the figure the way it walks."""
        V=np.array(V,float); N=None if N is None else np.array(N,float)
        if 'pitch' in s.sp:
            t,base=s.sp['pitch']; c,k=np.cos(np.radians(t)),np.sin(np.radians(t)); V=np.c_[V[:,0],(V[:,1]+V[:,2]*k)/c-base,V[:,2]]
            if N is not None: N=np.c_[N[:,0],N[:,1]*c,N[:,2]-N[:,1]*k]; N/=np.linalg.norm(N,axis=1,keepdims=True)+1e-9
        if 'turn' in s.sp:
            c,k=np.cos(np.radians(s.sp['turn'])),np.sin(np.radians(s.sp['turn'])); f=lambda a:np.c_[a[:,0]*c+a[:,2]*k,a[:,1],-a[:,0]*k+a[:,2]*c]; V=f(V); N=None if N is None else f(N)
        return V,N
    def tube(s,p):
        """A limb laid along places in space (x, height, z, half its width), in the paint of a limb in the picture
        (`paint`: x, y, half its width). With `mjoint` there is another on the other side."""
        c=np.array(p['tube'],float); o=np.array(p['paint'],float); R,S=p.get('rings',(14,8)) if s.sp.get('dens',1)>.9 else (30,14)
        def spine(a,t):
            d=np.r_[0,np.cumsum(np.linalg.norm(np.diff(a[:,:3 if a.shape[1]>3 else 2],axis=0),axis=1))]; return np.stack([np.interp(t*d[-1],d,a[:,i]) for i in range(a.shape[1])],1),d[-1]
        wide=max(24,int(o[:,2].max()*2)); tall=int(spine(o,np.array([1.]))[1])+2; t=np.linspace(0,1,tall); q,_=spine(o,t); e=np.gradient(q[:,:2],axis=0); e=blur(e.astype(np.float32),6) if tall>30 else e; e/=np.linalg.norm(e,axis=1,keepdims=True)+1e-9; u=np.linspace(-1,1,wide)
        xs=(q[:,:1]-e[:,1:]*u*q[:,2:]*.94).astype(np.float32); ys=(q[:,1:2]+e[:,:1]*u*q[:,2:]*.94).astype(np.float32); own=cv2.erode(np.max([q for q in s.M if q is not None],0) if p.get('anywhere') else s.M[0],np.ones((3,3),np.uint8),iterations=1).astype(np.float32)
        img=cv2.remap(s.im.astype(np.float32),xs,ys,cv2.INTER_LINEAR); ok=(cv2.remap(own,xs,ys,cv2.INTER_LINEAR)>.9).astype(np.uint8); g=bleed(img,ok); rows=np.arange(tall,dtype=np.float32); img=quilt.fill(g,ok,np.ones_like(ok),[(g,ok,rows)],rows,600.)
        if p.get('uniq'): img=np.hstack([img,img[:,::-1]])  # every side with paint of its own
        k=len(s.charts); s.charts.append((img*p.get('lum',1.),np.ones(img.shape[:2],np.uint8)))
        t=np.linspace(0,1,R); q,_=spine(c,t); P,r=q[:,:3],q[:,3]; d=np.gradient(P,axis=0); d/=np.linalg.norm(d,axis=1,keepdims=True)+1e-9; up=np.array([0.,1.,0.]); a=np.cross(d,np.where(np.abs(d[:,1:2])>.97,np.array([[0.,0.,1.]]),up[None])); a/=np.linalg.norm(a,axis=1,keepdims=True)+1e-9; b=np.cross(a,d)
        r=r*np.where(t<.04,.5,1.); th=np.linspace(0,2*np.pi,S+1); cs,sn=np.cos(th),np.sin(th)
        lump=1.
        if p.get('rough'):    # knocked about, like rock
            g=np.random.default_rng(17); q=sum(cv2.resize(np.tile(g.random((n,m)).astype(np.float32)-.5,(1,1)),(S,R),interpolation=cv2.INTER_CUBIC)*w for n,m,w in ((5,6,1.),(9,11,.7),(16,18,.4))); q=np.c_[q,q[:,:1]]; lump=1+p['rough']*q*np.clip(np.sin(np.pi*np.linspace(0,1,R))*2.5,0,1)[:,None]*np.clip(.25-1.25*sn*np.sign(b[:,2].sum() or 1.),0,1)[None]
        dirs=a[:,None]*cs[None,:,None]+b[:,None]*sn[None,:,None]; V=(P[:,None]+dirs*(r[:,None]*lump*np.ones((1,S+1)))[...,None]).reshape(-1,3); N=dirs.reshape(-1,3); uu=np.abs(((th/np.pi+.5)%2)-1)*(wide-1) if not p.get('uniq') else th/(2*np.pi)*(2*wide-1); uv=np.c_[np.tile(uu,R),np.repeat(t*(tall-1),S+1)]
        i=np.arange(R*(S+1)).reshape(R,S+1); z=np.stack([i[:-1,:-1],i[:-1,1:],i[1:,1:],i[1:,:-1]],-1).reshape(-1,4); T=np.concatenate([z[:,[0,1,2]],z[:,[0,2,3]]]); f=np.cross(V[T[:,1]]-V[T[:,0]],V[T[:,2]]-V[T[:,0]])
        if (f*N[T].mean(1)).sum()<0: T=T[:,::-1]
        one=lambda j:[(np.full(len(V),J[j]),np.ones(len(V)))]
        s.out.append((p['name'],V,N,uv,k,T,one(p['joint']),p.get('glow',0)))
        if 'mjoint' in p: s.out.append((p['name'],V*[-1,1,1],N*[-1,1,1],uv,k,T[:,::-1],one(p['mjoint']),p.get('glow',0)))
    def disc(s,p):
        """A hat's brim: a round leaf, `disc` = its middle in the picture (x, y) and forwards (z), its radius and that of the
        hole; `lean` how much it rises to the right and towards the back, `sag` how far the rim hangs. Woven from `of`."""
        x,y,z,r1,r0=p['disc']; rx,rz=p.get('lean',(0.,0.)); n=int(r1*2)+8; Y,X=np.mgrid[:n,:n].astype(np.float32)-n/2; q=np.hypot(X,Y); ok=((q<r1+3)).astype(np.uint8)
        src=[]
        for g in p['of']:
            b=cv2.boundingRect(np.array(g)); t=np.zeros(s.sh,np.uint8); cv2.fillPoly(t,[np.array(g)],1); t&=cv2.erode(s.M[0],np.ones((3,3),np.uint8),iterations=2); k=(slice(b[1],b[1]+b[3]),slice(b[0],b[0]+b[2])); src.append((s.im[k].astype(np.float32),t[k],np.arange(b[1],b[1]+b[3],dtype=np.float32)))
        mean=np.mean([a[k>0].mean(0) for a,k,_ in src],0); no=np.zeros_like(ok); img=quilt.fill(np.full((n,n,3),mean,np.float32),no,ok,src,np.arange(n,dtype=np.float32),0.)
        img=img*(1+.10*np.cos(np.arctan2(Y,X)*9)[...,None]*np.clip(q/r1,0,1)[...,None]); ring=np.clip(1-np.abs(q-r1+4)/4,0,1)[...,None]; img=img*(1-ring*.35)
        c=len(s.charts); s.charts.append((np.clip(img*p.get('lum',1.),0,255),ok)); R,S=(5,28) if s.sp.get('dens',1)>.9 else (8,44); th=np.linspace(0,2*np.pi,S,endpoint=False); rs=np.linspace(r0,r1,R); ha=np.radians(p['visor']) if 'visor' in p else None; th=th if ha is None else np.linspace(np.pi/2-ha,np.pi/2+ha,S)   # `visor`: only so far to either side of straight ahead, coming to nothing there
        V=[];U=[]
        for side in (1,-1):
            for r in rs:
                rr_=r if ha is None else r0+(r-r0)*np.clip(np.cos((th-np.pi/2)/ha*np.pi/2),0,1)**.55
                a,b=rr_*np.cos(th)*p.get('wide',1.),rr_*np.sin(th); k=((rr_-r0)/(r1-r0)); up=-p.get('sag',10)*k**2+p.get('wave',4)*k*np.sin(th*3+.6)+side*2.2*(1-k**4)
                V+=list(np.c_[x+a-s.fx,s.g-y+up+rx*a-rz*b,z+b]); U+=list(np.c_[a+n/2,b+n/2])
        V=np.array(V);U=np.array(U); T=[]
        for o in (0,1):
            for i in range(R-1):
                for j in range(S if ha is None else S-1):
                    a=o*R*S+i*S+j; b=o*R*S+i*S+(j+1)%S; d=a+S; e=b+S; T+=[(a,b,e),(a,e,d)] if o==0 else [(a,e,b),(a,d,e)]
        T=np.array(T); f=np.cross(V[T[:,1]]-V[T[:,0]],V[T[:,2]]-V[T[:,0]])
        if f[:len(T)//2,1].sum()<0: T=T[:,::-1]; f=-f
        N=np.zeros_like(V); [np.add.at(N,T[:,i],f) for i in range(3)]; N/=np.linalg.norm(N,axis=1,keepdims=True)+1e-9
        s.out.append((p['name'],V,N,U,c,T,[(np.full(len(V),J[p['joint']]),np.ones(len(V)))],0))
    def cap(s,p):
        """A cap, round on top. `dome`: its middle in the picture (x) and in the side view (z), half its width and depth, where
        its rim lies and its top (y). Painted from whichever view sees each place most squarely."""
        q=p['dome']; S,R=((26,8),(44,13))[s.sp.get('dens',1)<1]; W,H_=640,200; h=q['y0']-q['top']
        def place(t,f):   # f: 0 at the rim, 1 at the top
            a=f*np.pi/2; g=np.clip(np.cos(a),0,1)**.80; return np.stack([q['x']-s.fx+q['rx']*g*np.sin(t),s.g-q['y0']+h*np.sin(a),s.side_of(q['z'])+q['rz']*g*np.cos(t)],-1)
        tt,ff=np.meshgrid((np.arange(W)+.5)/W*2*np.pi-np.pi,1-(np.arange(H_)+.5)/H_); X=place(tt,np.clip(ff*.93,0,1)); c,sn=np.cos(tt),np.sin(tt)
        at=[np.stack([X[...,0]+s.fx,s.g-X[...,1]],-1),np.stack([s.zto(X[...,2]),s.ys(s.g-X[...,1])],-1),np.stack([s.xb(X[...,0]+s.fx),s.yb(s.g-X[...,1])],-1)]; w=[np.clip((c-.30)/.4,0,1),np.clip((np.abs(sn)-.45)/.4,0,1),np.clip((-c-.30)/.4,0,1)]; img=np.zeros(tt.shape+(3,),np.float32); tot=np.zeros(tt.shape,np.float32)
        for v,(a,k) in enumerate(zip(at,w)):
            a=a.astype(np.float32); m=s.M[v].copy()
            for g in p.get('not',{}).get('fsb'[v],[]): cv2.fillPoly(m,[np.array(g)],0)
            ok=cv2.remap(cv2.erode(m,np.ones((5,5),np.uint8)).astype(np.float32),a[...,0],a[...,1],cv2.INTER_LINEAR); k=(k*ok).astype(np.float32); img+=cv2.remap(s.im.astype(np.float32),a[...,0],a[...,1],cv2.INTER_CUBIC)*k[...,None]; tot+=k
        img=bleed(img/np.maximum(tot,1e-3)[...,None],tot>.3); ch=len(s.charts); s.charts.append((np.clip(img*p.get('lum',1.),0,255),np.ones(img.shape[:2],np.uint8)))
        th=np.linspace(-np.pi,np.pi,S+1); f=np.linspace(0,1,R); T_,F_=np.meshgrid(th,f); V=place(T_,F_).reshape(-1,3); mid=np.array([q['x']-s.fx,s.g-q['y0']-h*.2,s.side_of(q['z'])]); N=(V-mid)/np.array([q['rx'],h,q['rz']])**2; N/=np.linalg.norm(N,axis=1,keepdims=True)+1e-9
        i=np.arange(R*(S+1)).reshape(R,S+1); z=np.stack([i[:-1,:-1],i[:-1,1:],i[1:,1:],i[1:,:-1]],-1).reshape(-1,4); T=np.concatenate([z[:,[0,1,2]],z[:,[0,2,3]]]); fn=np.cross(V[T[:,1]]-V[T[:,0]],V[T[:,2]]-V[T[:,0]])
        if (fn*N[T].mean(1)).sum()<0: T=T[:,::-1]
        uv=np.c_[((T_+np.pi)/(2*np.pi)*(W-1)).ravel(),((1-F_)*(H_-1)).ravel()]; s.out.append((p['name'],V,N,uv,ch,T,[(np.full(len(V),J[p['joint']]),np.ones(len(V)))],0))
    def crown(s,p):
        """A crown goes all the way round. `ring`: its middle in the picture (x) and in the side view (z), half its width and depth,
        the lower and upper edge of the band, and its points: (degrees from the front, how high, half their width). It is
        painted from whichever view sees each place most squarely."""
        q=p['ring']; n=180 if s.sp.get('dens',1)<1 else 120; th=np.linspace(-np.pi,np.pi,n+1); R=(6,9)[s.sp.get('dens',1)<1]; W=720; y0,y1=q['y0'],q['y1']; r=(q['rx']+q['rz'])/2
        extra=np.concatenate([np.radians(a)+np.array([-1,-.55,0,.55,1])*w/r for a,_,w in q['spikes']]); th=np.unique(np.round(np.r_[th,(extra+np.pi)%(2*np.pi)-np.pi],4))
        th=th[np.r_[True,np.diff(th)>.004]]; n=len(th)-1
        def high(t):
            h=np.full(t.shape,float(y1))
            for a,top,w in q['spikes']:
                d=np.abs((t-np.radians(a)+np.pi)%(2*np.pi)-np.pi)*r/w; h=np.minimum(h,np.where(d<1,y1+(top-y1)*np.clip((1-d)/.45,0,1)**.8,y1))
            return h
        def place(t,y,k=0.):
            rx,rz=q['rx']-k,q['rz']-k; f=(y0-y)/40.; g=1+.035*f
            return np.stack([q['x']-s.fx+rx*g*np.sin(t),s.g-y-q.get('lean',0)*np.cos(t),s.side_of(q['z'])+rz*g*np.cos(t)],-1)
        top_=min(a[1] for a in q['spikes'])-2; H_=int((y0-top_)*2); tt,yy=np.meshgrid((np.arange(W)+.5)/W*2*np.pi-np.pi,top_+(np.arange(H_)+.5)/2); X=place(tt,yy); c,sn=np.cos(tt),np.sin(tt)
        at=[np.stack([X[...,0]+s.fx,s.g-X[...,1]],-1),np.stack([s.zto(X[...,2]),s.ys(s.g-X[...,1])],-1),np.stack([s.xb(X[...,0]+s.fx),s.yb(s.g-X[...,1])],-1)]
        w=[np.clip((c-.45)/.3,0,1),np.clip((np.abs(sn)-.5)/.3,0,1),np.clip((-c-.45)/.3,0,1)]; img=np.zeros(tt.shape+(3,),np.float32); tot=np.zeros(tt.shape,np.float32)
        for v,(a,k) in enumerate(zip(at,w)):
            a=a.astype(np.float32); ok=cv2.remap(cv2.erode(s.M[v],np.ones((3,3),np.uint8)).astype(np.float32),a[...,0],a[...,1],cv2.INTER_LINEAR); g=cv2.remap(s.im.astype(np.float32),a[...,0],a[...,1],cv2.INTER_CUBIC); gold=np.clip((g[...,2]-g[...,0]-18)/20,0,1); k=(k*ok*np.maximum(gold,.02)).astype(np.float32); img+=g*k[...,None]; tot+=k
        ok=tot>.35; img=bleed(img/np.maximum(tot,1e-3)[...,None],ok); ch=len(s.charts); s.charts.append((np.clip(img*p.get('lum',1.),0,255),np.ones(img.shape[:2],np.uint8))); s.charts.append((np.clip(img*.5,0,255),np.ones(img.shape[:2],np.uint8)))
        h=high(th); f=np.linspace(0,1,R); T_=np.repeat(th[None],R,0); Y_=y0+(h[None]-y0)*f[:,None]; k=np.full_like(T_,0.); k[-1]=q['thick']*.5; k[0]=q['thick']*.3
        i=np.arange(R*(n+1)).reshape(R,n+1); z=np.stack([i[:-1,:-1],i[:-1,1:],i[1:,1:],i[1:,:-1]],-1).reshape(-1,4); T=np.concatenate([z[:,[0,1,2]],z[:,[0,2,3]]]); uv=np.c_[((T_+np.pi)/(2*np.pi)*W-.5).ravel(),((Y_-top_)*2-.5).ravel()]; uv=np.clip(uv,[0,0],[W-1,H_-1])
        for j,(kk,sg) in enumerate(((k,1),(np.where(k>0,q['thick']*.5,q['thick']),-1))):
            V=place(T_,Y_,kk).reshape(-1,3); N=np.stack([np.sin(T_)/q['rx'],0*T_,np.cos(T_)/q['rz']],-1).reshape(-1,3)*sg; N/=np.linalg.norm(N,axis=1,keepdims=True); t=T.copy(); fn=np.cross(V[t[:,1]]-V[t[:,0]],V[t[:,2]]-V[t[:,0]])
            if (fn*N[t].mean(1)).sum()<0: t=t[:,::-1]
            s.out.append((p['name'],V,N,uv,ch+j,t,[(np.full(len(V),J[p['joint']]),np.ones(len(V)))],0))
    def fallen(s,p,y):  # how much lower a leg's places lie than they are painted
        a,b=p['bones'][0][1],p['bones'][-1][1]; return p['drop']*np.clip((y-a)/(b-a),0,1)
    def side_of(s,x_side): return (s.sx-np.asarray(x_side,float))*s.sd*s.sk   # side x -> z
    def zto(s,z): return s.sx-z/(s.sk*s.sd)
    def ys(s,y): return s.sg-(s.g-y)/s.sk
    def yb(s,y): return s.bg-(s.g-y)/s.bk
    def xb(s,x): return s.bx+(x-s.fx)/s.bk*(1 if s.flip else -1)
    def shape(s,p,view='f'):
        m=np.zeros(s.sh,np.uint8)
        for k in (['bones'] if view=='f' else [view]):
            for ch in ([p[k]] if k in p and isinstance(p[k][0],tuple) else p.get(k,[])): m|=caps(s.sh,ch)
        if view=='f' and 'poly' in p: cv2.fillPoly(m,[np.array(q) for q in (p['poly'] if isinstance(p['poly'][0],list) else [p['poly']])],1)
        if view!='f' and view+'poly' in p: cv2.fillPoly(m,[np.array(p[view+'poly'])],1)
        return m
    def build(s):
        sp=s.sp; claimed=np.zeros(s.sh,np.uint8); parts=sp['parts']; regs=[]; body=None
        shine=np.zeros(s.sh,np.uint8); backclaim=np.zeros(s.sh,np.uint8); sideclaim=np.zeros(s.sh,np.uint8); s.cover=np.zeros(s.sh,np.uint8); s.cloaks=[]
        for p in parts:
            if p['name']=='body': body=p; regs.append(None); continue
            if 'tube' in p or 'disc' in p or 'ring' in p or 'dome' in p:
                if 'hides' in p: t=np.zeros(s.sh,np.uint8); cv2.fillPoly(t,[np.array(p['hides'])],1); claimed|=t
                regs.append(None); continue
            if p.get('base')=='b':
                r=s.shape(p,'b')&s.M[2]; p['vis']=r.copy(); regs.append(r)
                if p.get('glow'): shine|=cv2.dilate(r,np.ones((19,19)))
                elif 'z' in p and r.sum()>9000:  # a cloak: what it hides behind, and beside, is not the body's own
                    s.cover|=r; d=np.array(p['z'],float); s.cloaks.append(d); at=np.interp(s.XY[1],d[:,0],d[:,1]); X_=s.XY[0]; row=(s.XY[1]>=d[0,0]-10)&(s.XY[1]<=d[-1,0]+40)
                    sideclaim|=(row&((X_>=at-12) if s.sd>0 else (X_<=at+12))).astype(np.uint8)
                continue
            if p.get('blind') and 'cloth' in p and 'z' in p: s.cloaks.append(np.array(p['z'],float))
            if p.get('blind'): r=s.shape(p); p['vis']=np.zeros(s.sh,np.uint8); regs.append(cloth.tatter(r,p['cloth'].get('seed',3),p.get('tears',.6)) if 'cloth' in p and p.get('tears',.6)>0 else r); continue  # wholly behind the rest, as seen from the front
            sh=s.shape(p); r=sh&s.M[0]
            if p.get('whole'):
                own=r&(1-claimed)
                if p.get('behind'):  # a cloak: the body in front of it keeps its own paint
                    t=np.zeros(s.sh,np.uint8); cv2.fillPoly(t,[np.array(next(q for q in parts if q['name']=='body')['within'])],1); own&=1-t
                    if 'z' in p: s.cloaks.append(np.array(p['z'],float))
                p['vis']=own; claimed|=own; regs.append(sh); continue
            if 'visy' in p:
                lo=s.XY[1]>p['visy']; r=np.where(lo,r,caps(s.sh,p['bones'],p.get('thin',.8))).astype(np.uint8); own=(sh&s.M[0]&lo).astype(np.uint8)
            elif p.get('full'): own=r.copy(); r=(r|((caps(s.sh,p['bones'],.95) if 'bones' in p else sh)&cv2.dilate(claimed,np.ones((5,5))))).astype(np.uint8)
            else: own=r.copy()
            for q in p.get('cut',[]): t=np.zeros(s.sh,np.uint8); cv2.fillPoly(t,[np.array(q)],1); r&=1-t; own&=1-t
            if 'under' in p: r=(r|caps(s.sh,p['under'])).astype(np.uint8)  # what runs on behind the rest, out of sight
            p['vis']=own&(1-claimed); claimed|=cv2.dilate(own,np.ones((13,13))) if p.get('glow') else own; regs.append(r)
            if not p.get('inside'):
                backclaim|=s.shape(p,'b'); 
            sideclaim|=s.shape(p,'s')
        core=np.zeros(s.sh,np.uint8)
        if body:
            for q in body.get('core',[]): cv2.fillPoly(core,[np.array(q)],1)
            if 'head' in sp['pivots'] and 'neck' in sp:
                hx,hy=sp['pivots']['head'][:2]; w=sp['neck']; cv2.fillPoly(core,[np.array([(hx-w,hy-60),(hx+w,hy-60),(hx+w*2,hy+40),(hx-w*2,hy+40)])],1)
            rem=s.M[0]&(1-claimed); 
            for q in body.get('cut',[]): t=np.zeros(s.sh,np.uint8); cv2.fillPoly(t,[np.array(q)],1); rem&=1-t
            if 'within' in body: t=np.zeros(s.sh,np.uint8); cv2.fillPoly(t,[np.array(body['within'])],1); rem&=t
            rem=cv2.morphologyEx(rem,cv2.MORPH_OPEN,np.ones((5,5),np.uint8)); r=rem|(core&cv2.morphologyEx(s.M[0]|core,cv2.MORPH_CLOSE,np.ones((9,9),np.uint8)))
            for q in body.get('open',[]): t=np.zeros(s.sh,np.uint8); cv2.fillPoly(t,[np.array(q)],1); r&=1-t
            nn,lb,st,_=cv2.connectedComponentsWithStats(r); keep=[i for i in range(1,nn) if st[i,4]>.15*st[1:,4].max()]; r=np.isin(lb,keep).astype(np.uint8)
            body['vis']=r&(1-claimed)&s.M[0]; regs[parts.index(body)]=r
            bb=s.M[2]&(1-backclaim)
            for q in body.get('bcore',[]): t=np.zeros(s.sh,np.uint8); cv2.fillPoly(t,[np.array(q)],1); bb|=t
            bb&=1-shine; s.bb=cv2.morphologyEx(bb,cv2.MORPH_OPEN,np.ones((7,7),np.uint8))
        s.sidevis=blur((s.M[1]&(1-sideclaim)).astype(np.float32),3)
        for p,r in zip(parts,regs):
            if 'tube' in p: s.tube(p)
            elif 'disc' in p: s.disc(p)
            elif 'ring' in p: s.crown(p)
            elif 'dome' in p: s.cap(p)
            else:
                k=len(s.out); s.part(p,r)
                for i in range(k,len(s.out)): m=s.out[i]; V,N=s.stood(m[1],m[2]); s.out[i]=(m[0],V,N)+m[3:]
        s.nod(); s.dome(); s.nape(); s.pack()
    def joint_at(s,n):
        ps=s.sp['pivots']; return np.array(ps[n][1],float) if ps[n][0]=='at' else s.stood([[ps[n][0]-s.fx,s.g-ps[n][1],s.side_of(ps[n][2]) if len(ps[n])>2 else 0.]])[0][0]
    def nod(s):
        """Chin up by `nod` degrees: the game is seen from above, and a head painted from its own height would hide its face there."""
        if 'head' not in s.sp['pivots']: return
        p=s.joint_at('head'); up=np.array([0,s.sp.get('lift',0),0]) if np.isscalar(s.sp.get('lift',0)) else np.array(s.sp['lift'],float); tip={q['name']:q['tip'] for q in s.sp['parts'] if 'tip' in q}
        for i,m in enumerate(s.out):
            a=np.radians(s.sp.get('nod',0)+tip.get(m[0],0)); M=np.array([[1,0,0],[0,np.cos(a),np.sin(a)],[0,-np.sin(a),np.cos(a)]])
            if not a and not up.any(): continue
            w=sum(np.where(j==J['head'],b,0.) for j,b in m[6])[:,None]
            if w.max()<=0: continue
            V=m[1]+w*((m[1]-p)@M.T+p-m[1]+up); N=m[2]+w*(m[2]@M.T-m[2]); N/=np.linalg.norm(N,axis=1,keepdims=True)+1e-9; s.out[i]=(m[0],V,N)+m[3:]
    def dome(s):
        """A bald head is round: what two outlines leave as a ridge along the top is smoothed over."""
        n=s.sp.get('dome')
        if not n: return
        ids=[i for i,m in enumerate(s.out) if m[0]==n]; V=np.concatenate([s.out[i][1] for i in ids]); lo,hi=V[:,1].min(),V[:,1].max(); up=V[V[:,1]>(lo+hi)/2]; c=np.array([(up[:,0].min()+up[:,0].max())/2,lo+(hi-lo)*.56,(up[:,2].min()+up[:,2].max())/2]); d=V-c; r=np.linalg.norm(d,axis=1)+1e-6; d=d/r[:,None]
        _,one=np.unique(np.round(V*2).astype(int),axis=0,return_index=True); one=one[V[one,1]>c[1]-.12*(hi-lo)]; at=0
        for i in ids:
            v=s.out[i][1]; q=v-c; l=np.linalg.norm(q,axis=1)+1e-6; e=q/l[:,None]; w=np.exp(16*(e@d[one].T-1)); to=(w*r[one]).sum(1)/w.sum(1); k=np.clip((v[:,1]-c[1])/((hi-lo)*.16),0,1); k=(k*k*(3-2*k))[:,None]; new=c+e*to[:,None]; nn=s.out[i][2]*(1-.8*k)+e*.8*k; nn/=np.linalg.norm(nn,axis=1,keepdims=True)+1e-9; s.out[i]=(s.out[i][0],v+(new-v)*k,nn)+s.out[i][3:]
    def nape(s):
        """A thick neck between a stooping head and the back behind it, for figures whose sheet leaves a gap there."""
        q=s.sp.get('nape')
        if not q: return
        on=lambda j:np.concatenate([m[1][sum(np.where(a==J[j],b,0.) for a,b in m[6])>.5] for m in s.out]+[np.zeros((0,3))]); H,C=on('head'),np.concatenate([on('chest'),on('body')]); p=s.joint_at('head'); c=lambda a,n:float(np.percentile(a,n))
        if len(H)<20 or len(C)<20: return
        x,w=c(H[:,0],50),(c(H[:,0],85)-c(H[:,0],15))/2; back,front=c(H[:,2],15),c(H[:,2],85); near=C[np.abs(C[:,0]-p[0])<max(w,40)]; near=C if len(near)<20 else near; top=c(near[:,1],95); up=near[near[:,1]>top-90]; zc=(c(up[:,2],20)+c(up[:,2],70))/2
        x0,y0,x1,y1=q.get('from') or s.sp['skin']; k=q.get('wide',1.); mid=c(H[:,1],45)
        s.tube(dict(name='nape',joint='chest',uniq=True,anywhere=True,rings=(12,14),rough=.22,paint=[((x0+x1)/2,y0,(x1-x0)/2),((x0+x1)/2,y1,(x1-x0)/2)],tube=[(p[0],top-110,zc,w*1.25*k),(p[0]*.7+x*.3,top-10,zc*.8+back*.2,w*1.10*k),(p[0]*.3+x*.7,(top+mid)/2+10,zc*.35+(back*.6+front*.4)*.65,w*.90*k),(x,max(mid,top),back*.55+front*.45,w*.55*k)]))
    def mesh2d(s,r,dt,R,dens,more=None):
        pts=[]; k=dt/np.maximum(R,1)
        for lv,sp in ((None,10),(.16,13),(.45,19),(.80,26)):
            mk=r if lv is None else ((k>lv)&(R>(7 if lv<.3 else 5 if lv>.5 else 11))).astype(np.uint8)
            up=cv2.resize(blur(mk.astype(np.float32),.9 if lv is None else 2.0),None,fx=2,fy=2)>.5
            cs,_=cv2.findContours(up.astype(np.uint8),cv2.RETR_CCOMP,cv2.CHAIN_APPROX_NONE)
            for c in cs:
                c=(c[:,0].astype(float)-.5)/2
                if len(c)<(14 if lv is None else 24): continue
                step=sp*dens*2
                if lv is None:
                    a=cv2.approxPolyDP((c*2).astype(np.int32)[:,None],1.8*dens,True)[:,0]/2.; q=[]
                    for i in range(len(a)):
                        d=a[(i+1)%len(a)]-a[i]; m=max(1,int(np.ceil(np.hypot(*d)/(sp*dens*1.6)))); q+=[a[i]+d*t/m for t in range(m)]
                    pts+=q
                else: pts+=list(c[::max(2,int(step))])
        if more is not None and len(more):  # places the surface has to follow, wherever nothing else lies close
            q=more[(sample(dt,more)>3.5)]; o=np.array(pts); pts=list(o[[i for i in range(len(o)) if np.hypot(*(q-o[i]).T).min()>3.0 or dt[int(min(max(o[i][1],0),dt.shape[0]-1)),int(min(max(o[i][0],0),dt.shape[1]-1))]<3.5]] if len(q) else o)+list(q)
        pts=np.array(pts); pts=pts[np.unique(np.round(pts*2).astype(int),axis=0,return_index=True)[1]]; tri=Delaunay(pts).simplices
        c=pts[tri].mean(1); rr=blur(r.astype(np.float32),.8); ok=sample(rr,c)>.45
        for t in ((.5,.5,0),(0,.5,.5),(.5,0,.5)): ok&=sample(rr,np.einsum('ijk,j->ik',pts[tri],np.array(t)))>.32
        tri=tri[ok]; u,inv=np.unique(tri,return_inverse=True); pts=pts[u]; tri=inv.reshape(-1,3); a=pts[tri]; e1,e2=a[:,1]-a[:,0],a[:,2]-a[:,0]; fl=e1[:,0]*e2[:,1]-e1[:,1]*e2[:,0]<0; tri[fl]=tri[fl][:,::-1]
        e=np.sort(np.concatenate([tri[:,[0,1]],tri[:,[1,2]],tri[:,[2,0]]]),1); ue,cn=np.unique(e,axis=0,return_counts=True); rim=np.zeros(len(pts),bool); rim[ue[cn==1].ravel()]=True
        return pts,tri,rim
    def part(s,p,r):
        n=p['name']; base=p.get('base','f'); r=(blur(r.astype(np.float32),1.0)>.5).astype(np.uint8)
        nn,lb,st,_=cv2.connectedComponentsWithStats(r); 
        if nn>1: r=np.isin(lb,[i for i in range(1,nn) if st[i,4]>max(60,.02*st[1:,4].max())]).astype(np.uint8)
        x0,y0,w,h=cv2.boundingRect(r); pad=6; x0-=pad;y0-=pad;x1=x0+w+2*pad;y1=y0+h+2*pad; sl=(slice(max(y0,0),y1),slice(max(x0,0),x1)); x0=max(x0,0);y0=max(y0,0); rr=r[sl]
        dt=cv2.distanceTransform(rr,cv2.DIST_L2,5); R=np.maximum(blur(thick(dt),2.0),1); dens=p.get('dens',1.0)*s.sp.get('dens',1.0)
        X,Y=s.XY[0][sl].astype(float),s.XY[1][sl].astype(float); k=np.clip(dt/R,0,1); e=np.sqrt(np.clip(1-(1-k)**2,0,1)); chain=p.get('bones') if p.get('bones') and isinstance(p['bones'][0],tuple) else None
        yy=Y if base=='f' else s.g-(s.bg-Y)*s.bk
        if 'depth' in p:   # front and back edge from the side view
            d=np.array(p['depth'],float); yq=s.ys(yy); zf=s.side_of(np.interp(yq,d[:,0],d[:,1])); zb=s.side_of(np.interp(yq,d[:,0],d[:,2]))
            if n=='body':  # nobody's back comes through their cloak
                for c in s.cloaks: zb=np.where((yq>c[0,0]-6)&(yq<c[-1,0]+6),np.maximum(zb,np.minimum(s.side_of(np.interp(yq,c[:,0],c[:,1]))+20,zf-30)),zb)
            lim=R*p.get('fat',1.6); mid=(zf+zb)/2; half=np.minimum((zf-zb)/2,lim)
            z0=mid; Hf=Hb=half*e
        else:
            if chain is not None and len(chain[0])>3: T,_,_=along(np.c_[X.ravel(),Y.ravel()],chain); z0=s.side_of(lerpchain(T,[q[3] for q in chain])).reshape(X.shape)
            elif 'plane' in p: xc,yc,zc,kx,ky=p['plane']; z0=zc+kx*(X-xc)+ky*(Y-yc)  # a brim: a flat thing lying back from the painter
            elif 'z' in p: d=np.array(p['z'],float); z0=s.side_of(np.interp(s.ys(yy),d[:,0],d[:,1]))
            else: z0=np.zeros(X.shape)
            Hf=Hb=np.minimum(R*e*p.get('round',.95),p.get('max',1e9)*e)
            if 'bow' in p: z0=z0+p['bow']*(1-((X-X.mean())/(w/2))**2)
        def shown(polys):  # stretches of the front view to weave from: [x0,y0,x1,y1] or outlines
            out=[]
            for q in polys:
                q=[(q[0],q[1]),(q[2],q[1]),(q[2],q[3]),(q[0],q[3])] if not isinstance(q[0],(tuple,list)) else q; bx=cv2.boundingRect(np.array(q)); t=np.zeros(s.sh,np.uint8); cv2.fillPoly(t,[np.array(q)],1); t&=cv2.erode(s.M[0],np.ones((3,3),np.uint8),iterations=2); z=(slice(bx[1],bx[1]+bx[3]),slice(bx[0],bx[0]+bx[2])); out.append((s.im[z].astype(np.float32),t[z],np.arange(bx[1],bx[1]+bx[3],dtype=np.float32)))
            return out
        hung=None
        if 'cloth' in p:
            k_=dict(p['cloth']); src=shown(k_.pop('of')); deep=k_.pop('deep',7.)
            if 'trim' in k_: q=k_['trim']; k_['trim']=(np.median(np.concatenate([a[b>0] for a,b,_ in shown([q[0]])]),0) if isinstance(q[0][0],(tuple,list)) else q[0],q[1],q[2],q[3]-y0)
            hung,waves=cloth.hang(rr,src,**k_); z0=z0+(waves*deep if n!='body' else 0)
        W=blur(rr.astype(np.float32),2.5)+1e-3; sm=lambda a:np.where(rr>0,blur((a*rr).astype(np.float32),2.5)/W,a); Hf=sm(Hf)*np.minimum(dt/3,1); Hb=sm(Hb)*np.minimum(dt/3,1); z0=blur(z0.astype(np.float32),3)
        more=None
        if 'feat' in p: fz,more=carve.features(X,Y,p['feat']); Hf=Hf+fz*np.clip(dt/9,0,1); more=more-[x0,y0]; more=more[(more[:,0]>1)&(more[:,1]>1)&(more[:,0]<rr.shape[1]-2)&(more[:,1]<rr.shape[0]-2)]
        pts,tri,rim=s.mesh2d(rr,dt,R,dens,more); H=sample(Hf.astype(np.float32),pts); Hbk=sample(Hb.astype(np.float32),pts); Z0=sample(z0,pts); H[rim]=0;Hbk[rim]=0
        gf=(Hf if 'feat' in p else sm(Hf)).astype(np.float32); gx=cv2.Sobel(gf,cv2.CV_32F,1,0,scale=.125); gy=cv2.Sobel(gf,cv2.CV_32F,0,1,scale=.125); bx_=cv2.Sobel(sm(Hb).astype(np.float32),cv2.CV_32F,1,0,scale=.125); by_=cv2.Sobel(sm(Hb).astype(np.float32),cv2.CV_32F,0,1,scale=.125); mx=cv2.Sobel(z0,cv2.CV_32F,1,0,scale=.125); my=cv2.Sobel(z0,cv2.CV_32F,0,1,scale=.125)
        wx=pts[:,0]+x0; wy=pts[:,1]+y0
        if base=='f': PX=wx-s.fx; PY=s.g-wy; mirror=1.
        else: PX=(wx-s.bx)*s.bk*(1 if s.flip else -1); PY=(s.bg-wy)*s.bk; mirror=(1. if s.flip else -1.)
        m=len(pts); PY0=PY
        if 'drop' in p: PY=PY-s.fallen(p,wy)
        def nrm(sg):
            a=sample(gx if sg>0 else bx_,pts);b=sample(gy if sg>0 else by_,pts);c=sample(mx,pts);d=sample(my,pts); q=np.c_[-(c+sg*a)*sg*mirror,(d+sg*b)*sg,np.full(m,1.)*sg]; q[:,0]*=1; q=np.c_[-(c+sg*a)*mirror*sg,(d+sg*b)*sg,np.full(m,sg)]; q/=np.linalg.norm(q,axis=1,keepdims=True); return q
        V=np.concatenate([np.c_[PX,PY,Z0+H],np.c_[PX,PY,Z0-Hbk]]); Nf,Nb=nrm(1.),nrm(-1.)
        rm=np.where(rim)[0]; av=Nf[rm]+Nb[rm]; av[:,2]*=.3; av/=np.linalg.norm(av,axis=1,keepdims=True)+1e-9; Nf[rm]=av; Nb[rm]=av; N=np.concatenate([Nf,Nb])
        idx=np.arange(m)+m; idx[rm]=rm; T1=tri.copy(); T2=idx[tri][:,::-1]
        # image y runs down, so a triangle that is anticlockwise in the picture is clockwise in space
        if mirror>0: T1=T1[:,::-1]; T2=T2[:,::-1]
        # ---- colours
        vis=p['vis'][sl]>0; vis&=cv2.erode(rr,np.ones((3,3)),iterations=1)>0
        FC=s.im[sl].astype(np.float32); ok=vis&(cv2.erode((s.M[0 if base=='f' else 2][sl]>0).astype(np.uint8),np.ones((3,3)),iterations=2)>0) if min(w,h)>16 else vis
        if 'twin' in p and base=='f':
            q=next(a for a in s.sp['parts'] if a['name']==p['twin']); To,O,_=along(np.c_[X.ravel(),Y.ravel()],chain); at=onto(To,O,q['bones'],-1,1.); alt=sample(s.im.astype(np.float32),at).reshape(FC.shape); av_=sample((q['vis']>0).astype(np.float32),at).reshape(X.shape)>.9; use=(~ok)&av_; FC=np.where(use[...,None],alt,FC); ok=ok|use
        elif n=='body' and p.get('mirror',True):
            at=np.c_[2*s.fx-X.ravel(),Y.ravel()]; alt=sample(s.im.astype(np.float32),at).reshape(FC.shape); av_=sample((p['vis']>0).astype(np.float32),at).reshape(X.shape)>.9; use=(~ok)&av_&(rr>0); FC=np.where(use[...,None],alt,FC); ok=ok|use
        # Where the sheet hides the trunk behind an arm, patch it with its own skin, not a smear.
        def skin(px,py):
            sx0,sy0,sx1,sy1=s.sp['skin']; patch=s.im[sy0:sy1,sx0:sx1].astype(np.float32)
            return cv2.remap(patch,(px-s.fx).astype(np.float32),(py-s.g).astype(np.float32),cv2.INTER_LINEAR,borderMode=cv2.BORDER_REFLECT)
        if 'skin' in s.sp and n=='body' and base=='f' and not s.sp.get('skinside'):
            hide=blur((~ok).astype(np.float32),3)[...,None]; FC=FC*(1-hide)+skin(X,Y)*hide; ok=rr>0
        front=bleed(FC,ok); rows=(Y[:,0] if base=='f' else s.g-(s.bg-Y[:,0])*s.bk).astype(np.float32); plain=p.get('glow') or s.sp.get('plain') or p.get('plain')
        like=shown(p['like']) if 'like' in p else []; near=p.get('near',900.)
        if not plain and base=='f': front=quilt.fill(front,ok,rr,([(FC,ok,rows)] if ok.sum()>500 or not like else [])+like,rows,near)
        okf=(ok>0).astype(np.uint8); okb=None
        if base=='f':
            if hung is not None:  # cloth of its own, that takes on the front's colours as it comes round to them
                k_=0. if p.get('blind') else 1-smooth(np.clip((dt-3)/p.get('fade',16),0,1)); back=hung*(1-np.asarray(k_)[...,None])+front*np.asarray(k_)[...,None]; okb=rr>0
            elif 'wrap' in p and not plain:  # one view only: what is behind is woven from the same stuff, and meets the front at the edge
                edge=(dt<p.get('edge',2 if n in('head','face','skull') else 5))&(rr>0)&(not p.get('blind')); src=shown(p['wrap']); mean=np.mean([a[k>0].mean(0) for a,k,_ in src if (k>0).any()],0)
                back=quilt.fill(bleed(front,edge) if edge.any() else np.full(front.shape,mean,np.float32),edge,rr,src,rows,p.get('wnear',0.))*p.get('backlum',.92); okb=rr>0
            elif 'b' in p and chain is not None and isinstance(p['b'][0],tuple):
                To,O,_=along(np.c_[X.ravel(),Y.ravel()],chain); rs=p.get('brs',np.mean([q[2] for q in p['b']])/np.mean([q[2] for q in chain])); at=onto(To,O,p['b'],1 if s.flip else -1,rs); back=sample(s.col[2],at).reshape(FC.shape); okb=(sample((cv2.erode(s.M[2]&(1-s.cover) if 'leg' in p else s.M[2],np.ones((3,3)),iterations=2)>0).astype(np.float32),at).reshape(X.shape)>.9)&(rr>0)
            elif (n in('body','head') or p.get('brow')) and s.M[2].any():
                bm=s.bb if n=='body' else (s.shape(p,'b')&s.M[2]); B=s.yb(Y[:,0]); full=np.zeros(s.sh,np.uint8); full[sl]=rr
                def halves(mk,ys_,c):  # how far the outline reaches to either side of the middle, without its raggedness
                    l=np.full(len(ys_),np.nan); q=l.copy()
                    for i,y in enumerate(ys_):
                        y=int(round(y))
                        if 0<=y<mk.shape[0]:
                            t=np.where(mk[y])[0]
                            if len(t)>4: l[i],q[i]=c-t[0],t[-1]-c
                    g=~np.isnan(l); i=np.arange(len(l)); f=lambda a:np.maximum(cv2.GaussianBlur(np.interp(i,i[g],a[g]).astype(np.float32)[:,None],(1,0) if 0 else (1,2*int(min(180,len(a)))//2*2+1),70 if n=='body' else 18,borderType=cv2.BORDER_REPLICATE).ravel(),6)
                    return f(l),f(q)
                xc=X[full[sl]>0].mean() if n!='body' else s.fx; bc_=np.where(bm)[1].mean() if n!='body' else s.bx
                fl,fr=halves(full,Y[:,0],xc); bl,br=halves(bm,B,bc_); sg=1 if s.flip else -1; bl,br=(bl,br) if s.flip else (br,bl)
                rl=np.minimum(bl/fl,1.6)[:,None]; rr2=np.minimum(br/fr,1.6)[:,None]; dx=X-xc; at=np.c_[(bc_+sg*np.where(dx<0,dx*rl,dx*rr2)).ravel(),np.repeat(B,X.shape[1])]
                bc=bleed(s.im.astype(np.float32),(cv2.erode(bm&s.M[2],np.ones((3,3)),iterations=2)>0)); back=sample(bc,at).reshape(FC.shape); own=bm&s.M[2]
                if n=='body': own=own&(1-s.cover)
                okb=(sample((cv2.erode(own,np.ones((3,3)),iterations=2)>0).astype(np.float32),at).reshape(X.shape)>.9)&(rr>0)
            else: back=front*p.get('backlum',.8)
            if okb is not None and not plain and 'wrap' not in p and hung is None:
                got=[(back,okb,rows)] if okb.sum()>500 else []; back=quilt.fill(back,okb,rr,got+([(front,okf,rows)] if n not in('head','face','skull') else [])+like,rows,near) if got or like else back
            if p.get('blind'): front=back*.55
        else: back=front; front=back*.45
        am=p.get('relief',s.relief_*(.55 if n in('head','face','skull') else 1.)) if not p.get('glow') else 0
        if am:  # what the painter lit stands proud and what he darkened lies deep
            fx_=[]
            for q_,on in ((front,not p.get('blind') and base=='f'),(back,True)):
                rl=carve.relief(q_,rr,R,am,s.least_) if on else np.zeros(rr.shape,np.float32); rl*=np.clip(dt/7,0,1).astype(np.float32); fx_.append((rl,cv2.Sobel(rl,cv2.CV_32F,1,0,scale=.125),cv2.Sobel(rl,cv2.CV_32F,0,1,scale=.125)))
            for (rl,ax,ay),sl_,sg in ((fx_[0],slice(0,m),1.),(fx_[1],slice(m,2*m),-1.)):
                V[sl_,2]+=sg*np.where(rim,0,sample(rl,pts)); q_=N[sl_]/np.maximum(np.abs(N[sl_,2:3]),.35); q_[:,0]-=sample(ax,pts)*mirror*1.25; q_[:,1]+=sample(ay,pts)*1.25; N[sl_]=q_/np.linalg.norm(q_,axis=1,keepdims=True)
        cb=len(s.charts); s.charts+= [(front,rr),(back,rr)]
        if base=='b' or p.get('blind'): s.worth[cb]=.45
        UV=np.concatenate([pts,pts]); chart=np.r_[np.full(len(T1),0),np.full(len(T2),1)]; T=np.concatenate([T1,T2]) if base=='f' else np.concatenate([T1,T2])
        ch=[T1,T2]; uvs=[pts,pts]; own=[cb,cb+1]
        fat=(H+Hbk).max()
        if base=='f' and fat>34 and not p.get('noside'):
            fn=np.cross(V[T[:,1]]-V[T[:,0]],V[T[:,2]]-V[T[:,0]]); fn/=np.linalg.norm(fn,axis=1,keepdims=True)+1e-9; zmn,zmx=V[:,2].min()-3,V[:,2].max()+3; ww=int(zmx-zmn)+1; hh=rr.shape[0]
            for sg in (1,-1):
                vn=N[T].mean(1); q=(vn[:,0]*sg>.70); t=T[q]
                if len(t)==0: continue
                V0=np.c_[V[:,0],np.r_[PY0,PY0],V[:,2]]; uv=np.c_[(zmx-V[:,2]) if 1 else 0,(s.g-V0[:,1])-y0]; big=raster(uv,np.c_[V0,N,np.r_[pts,pts]],t,ww,hh)[0]; hit=np.abs(big).sum(2)>0
                px=big[...,6].ravel(),big[...,7].ravel(); fcol=sample(front,np.c_[px]).reshape(hh,ww,3); bcol=sample(back,np.c_[px]).reshape(hh,ww,3); wf=np.clip((big[...,5]+.3)/.6,0,1)[...,None]; base_c=fcol*wf+bcol*(1-wf)
                sxy=np.c_[s.zto(big[...,2]).ravel(),s.ys(s.g-big[...,1]).ravel()]
                if 's' in p and chain is not None and isinstance(p['s'][0],tuple):
                    To,O,_=along(np.c_[(big[...,0]+s.fx).ravel()*0+lerpchain(along(np.c_[(big[...,0]+s.fx).ravel(),(s.g-big[...,1]).ravel()],chain)[0],[a[0] for a in chain]),(s.g-big[...,1]).ravel()],chain); zc=lerpchain(To,[a[3] for a in chain]); off=(s.zto(big[...,2]).ravel()-zc); bs=np.array([a[0] for a in p['s']],float); by=np.array([a[1] for a in p['s']],float); sxy=np.c_[lerpchain(To,bs)+off*p.get('srs',1.),lerpchain(To,by)]; sw=sample((s.M[1]).astype(np.float32),sxy).reshape(hh,ww)
                else: sw=sample(s.sidevis if n=='body' else s.M[1].astype(np.float32),sxy).reshape(hh,ww)
                sc=sample(s.col[1],sxy).reshape(hh,ww,3); ws=(smooth(np.clip((np.abs(big[...,3])-p.get('sidefrom',.72))/.22,0,1))*np.clip(sw*1.6-.6,0,1)*p.get('sidew',1.) if (sg>0 or not p.get('leftonly')) else np.zeros((hh,ww)))[...,None]; 
                if 'skin' in s.sp and n=='body':
                    wk=smooth(np.clip((np.abs(big[...,3])-.45)/.3,0,1))[...,None]*(1-ws); tile=skin(big[...,2].astype(np.float32)+s.fx,s.g-big[...,1].astype(np.float32))
                    base_c=(base_c*(1-ws-wk)+tile*wk)/np.maximum(1-ws,1e-6)
                c=base_c*(1-ws)+sc*ws; nx_=np.abs(big[...,3]); sure=(ws[...,0]>.55)|((nx_<p.get('turn',.80))&(ws[...,0]<.25)&(np.abs(big[...,5])>.35)); sure&=cv2.erode(hit.astype(np.uint8),np.ones((3,3),np.uint8))>0; c=bleed(c,hit)
                if not plain:
                    ry=(np.arange(hh)+y0).astype(np.float32); face=n in('head','face','skull') and not p.get('facewrap'); src=[(c,sure,ry)] if sure.sum()>400 and not (face and 'wrap' in p) else []
                    if not face: src+=[(front,cv2.erode(okf,np.ones((3,3),np.uint8)),rows)]+([(back,okb.astype(np.uint8),rows)] if okb is not None else [])
                    elif 'wrap' in p: src+=shown(p.get('cheek2' if sg>0 and 'cheek2' in p else 'cheek',[])+p['wrap'])
                    src+=like
                    if src: c=quilt.fill(c,sure,hit,src,ry,near)
                s.charts.append((c,hit.astype(np.uint8))); ch=[c_ if i>1 else c_ for i,c_ in enumerate(ch)]
                kt={tuple(sorted(a)) for a in t.tolist()}; ch=[np.array([a for a in c_.tolist() if tuple(sorted(a)) not in kt],int).reshape(-1,3) if i<2 else c_ for i,c_ in enumerate(ch)]; ch.append(t); uvs.append(uv); own.append(len(s.charts)-1)
        # ---- joints
        WT=s.weights(p,V,np.r_[wx,wx],np.r_[s.g-PY0,s.g-PY0],chain)
        for i,(t,uv,o) in enumerate(zip(ch,uvs,own)):
            if len(t)==0: continue
            u,inv=np.unique(t,return_inverse=True); q=uv[u%m] if len(uv)==m else uv[u]; w_=[(a[u],b[u]) for a,b in WT]; s.out.append((n,V[u],N[u],q,o,inv.reshape(-1,3),w_,p.get('glow',0)))
            if 'mjoint' in p: s.out.append((n,V[u]*[-1,1,1],N[u]*[-1,1,1],q,o,inv.reshape(-1,3)[:,::-1],[(np.array([J[other(JN[i])] for i in a]) if p['mjoint']=='*' else np.where(a==J[p['joint']],J[p['mjoint']],a),b) for a,b in w_],p.get('glow',0)))
    def weights(s,p,V,X,Y,chain):
        n=p['name']; one=lambda j:[(np.full(len(V),J[j]),np.ones(len(V)))]; sp=s.sp
        if n=='body':
            wa,band=sp['waist']; hipy=sp['hip']; hem=sp['hem']; a=smooth(np.clip((wa+band-Y)/(2*band),0,1)); sw=p.get('swish',.55)*np.clip((Y-hipy)/(hem-hipy),0,1); lr=smooth(np.clip((X-s.fx)/(p.get('split',90))+.5,0,1)); sk=1-a
            return [(np.full(len(V),J['chest']),a),(np.full(len(V),J['body']),sk*(1-sw)),(np.full(len(V),J['leg_l']),sk*sw*lr),(np.full(len(V),J['leg_r']),sk*sw*(1-lr))]
        if 'arm' in p or 'leg' in p:
            sd='lr'[0 if p.get('arm',p.get('leg'))=='l' else 1]; A,B,root=('arm_','forearm_','chest') if 'arm' in p else ('leg_','shin_','body'); T,_,_=along(np.c_[X,Y],chain); e=p.get('elbow',1); w=p.get('soft',.28); b=smooth(np.clip((T-e+w)/(2*w),0,1)); r=.55*(1-smooth(np.clip((T+.1)/.45,0,1)))
            return [(np.full(len(V),J[A+sd]),(1-b)*(1-r)),(np.full(len(V),J[B+sd]),b*(1-r)),(np.full(len(V),J[root]),r)]
        if 'sway' in p:
            j,root,y0,y1=p['sway']; b=smooth(np.clip((Y-y0)/(y1-y0),0,1)); return [(np.full(len(V),J[j]),b),(np.full(len(V),J[root]),1-b)]
        if 'swayt' in p:
            j,root=p['swayt']; T,_,_=along(np.c_[X,Y],chain); b=smooth(np.clip(T/.9,0,1)); return [(np.full(len(V),J[j]),b),(np.full(len(V),J[root]),1-b)]
        return one(p['joint'])
    def polish(s,t,mask,i): return t
    def pack(s,AW=None):
        AW=AW or s.sp.get('wide',768); use={}
        for m in s.out: q=use.setdefault(m[4],[1e9,1e9,-1e9,-1e9]); u=m[3]; q[:]=min(q[0],u[:,0].min()),min(q[1],u[:,1].min()),max(q[2],u[:,0].max()),max(q[3],u[:,1].max())
        ids=sorted(use); org={}; cut={}
        for i in ids:
            c,mk=s.charts[i]; x0,y0,x1,y1=use[i]; x0,y0=max(int(x0)-2,0),max(int(y0)-2,0); x1,y1=min(int(np.ceil(x1))+3,c.shape[1]),min(int(np.ceil(y1))+3,c.shape[0]); org[i]=(x0,y0); cut[i]=(c[y0:y1,x0:x1],mk[y0:y1,x0:x1])
        size=lambda i,k:(max(3,int(cut[i][0].shape[1]*k)),max(3,int(cut[i][0].shape[0]*k)))
        lo,hi=.1,s.most_
        for _ in range(12):
            k=(lo+hi)/2; ok=carve.lay([(a+5,b+5) for a,b in (size(i,k) for i in ids)],AW) is not None; lo,hi=(k,hi) if ok else (lo,k)
        k=lo; at=carve.lay([(a+5,b+5) for a,b in (size(i,k) for i in ids)],AW); pos={i:(at[j][0]+2,at[j][1]+2) for j,i in enumerate(ids)}; tex=np.zeros((AW,AW,3),np.float32); s.where=pos
        for i,(px,py) in pos.items():
            c,mk=cut[i]; w,h=size(i,k); t=s.polish(cv2.resize(c,(w,h),interpolation=cv2.INTER_AREA if k<1 else cv2.INTER_CUBIC),cv2.resize(mk,(w,h),interpolation=cv2.INTER_NEAREST),i); t=cv2.copyMakeBorder(t,2,2,2,2,cv2.BORDER_REPLICATE); y0,x0=py-2,px-2; q=tex[y0:y0+h+4,x0:x0+w+4]; q[:]=t[:q.shape[0],:q.shape[1]]
        s.k=k; s.tex=np.clip(tex,0,255).astype(np.uint8); s.mesh=[]
        for n,V,N,uv,o,t,WT,glow in s.out:
            c=cut[o][0]; w,h=size(o,k); kx,ky=w/c.shape[1],h/c.shape[0]; U=(np.c_[(uv[:,0]-org[o][0]+.5)*kx,(uv[:,1]-org[o][1]+.5)*ky]+pos[o])/AW; s.mesh.append((n,V,N,U,t,WT,glow))
        s.tone()
    def tone(s):  # the sheets are painted for a dark page; lift them for a dark dungeon
        g=s.sp.get('gamma',.80); f=(s.tex/255.)**g; l=f.mean(2,keepdims=True); f=l+(f-l)*s.sp.get('sat',1.08); s.tex=np.clip(f*255,0,255).astype(np.uint8)
    def save(s,path,tall):
        U=(s.g-s.sp['top'])/1.9; ps=s.sp['pivots']; P3=lambda n:(np.array(ps[n][1],float) if ps[n][0]=='at' else s.stood([[ps[n][0]-s.fx,s.g-ps[n][1],s.side_of(ps[n][2]) if len(ps[n])>2 else 0.]])[0][0])/U
        buf=b'';bv=[];acc=[]
        def push(a,t=0):
            nonlocal buf; bv.append({'buffer':0,'byteOffset':len(buf),'byteLength':a.nbytes,**({'target':t} if t else {})}); buf+=a.tobytes(); buf+=b'\0'*(-len(buf)%4); return len(bv)-1
        jn=[n for n in JN if n in ps]; ji={J[n]:i for i,n in enumerate(jn)}; par={'chest':'body','head':'chest','arm_l':'chest','arm_r':'chest','forearm_l':'arm_l','forearm_r':'arm_r','held_l':'forearm_l','held_r':'forearm_r','leg_l':'body','leg_r':'body','shin_l':'leg_l','shin_r':'leg_r','cape':'chest','skirt':'body','tail':'body'}
        par.update({q[k][0]:q[k][1] for q in s.sp.get('parts',[]) for k in ('sway','swayt') if k in q and q[k][0].startswith('limb') and q[k][1] in ps})   # loose cloth and hair hang from what carries them
        nodes=[{'name':s.n,'children':[]}]; at={}
        for n in jn: at[n]=len(nodes); nodes.append({'name':n})
        for n in jn:
            pr=par.get(n,'body') if n!='body' else None; o=P3(n)-(P3(pr) if pr else 0); nodes[at[n]]['translation']=[float(v) for v in o]; (nodes[at[pr]] if pr else nodes[0]).setdefault('children',[]).append(at[n])
        ibm=np.array([np.r_[np.eye(4)[:3].ravel(),0,0,0,1].reshape(4,4) for _ in jn],np.float32)
        for i,n in enumerate(jn): ibm[i][3,:3]=-P3(n)
        prims=[]; tri=pt=0; groups={}
        for m in s.mesh: groups.setdefault(m[6]>0,[]).append(m)
        for gl,ms in groups.items():
            Vs,Ns,Us,Ts,Js,Ws=[],[],[],[],[],[]; o=0
            for n,V,N,uv,t,WT,_ in ms:
                w=np.stack([b for a,b in WT],1); j=np.stack([a for a,b in WT],1); 
                if w.shape[1]<4: w=np.pad(w,((0,0),(0,4-w.shape[1]))); j=np.pad(j,((0,0),(0,4-j.shape[1])),constant_values=J['body'])
                od=np.argsort(-w,1)[:,:4]; w=np.take_along_axis(w,od,1); j=np.take_along_axis(j,od,1); w[:,3]=0; w[w<.03]=0; w/=w.sum(1,keepdims=True); j=np.where(w>0,np.vectorize(lambda a:ji.get(a,0))(j),0)
                Vs.append(V/U);Ns.append(N);Us.append(uv);Ts.append(t+o);Js.append(j);Ws.append(w); o+=len(V)
            V,N,uv,T,Jn,W=map(np.concatenate,(Vs,Ns,Us,Ts,Js,Ws)); tri+=len(T); pt+=len(V); i=len(acc); assert len(V)<65536
            acc+=[{'bufferView':push(V.astype('<f4'),34962),'componentType':5126,'count':len(V),'type':'VEC3','min':[float(v) for v in V.astype('<f4').min(0)],'max':[float(v) for v in V.astype('<f4').max(0)]},{'bufferView':push(N.astype('<f4'),34962),'componentType':5126,'count':len(V),'type':'VEC3'},{'bufferView':push(uv.astype('<f4'),34962),'componentType':5126,'count':len(V),'type':'VEC2'},{'bufferView':push(Jn.astype('u1'),34962),'componentType':5121,'count':len(V),'type':'VEC4'},{'bufferView':push(W.astype('<f4'),34962),'componentType':5126,'count':len(V),'type':'VEC4'},{'bufferView':push(T.astype('<u2').ravel(),34963),'componentType':5123,'count':T.size,'type':'SCALAR'}]
            prims.append({'attributes':{'POSITION':i,'NORMAL':i+1,'TEXCOORD_0':i+2,'JOINTS_0':i+3,'WEIGHTS_0':i+4},'indices':i+5,'material':1 if gl else 0})
        ib=len(acc); acc.append({'bufferView':push(ibm.astype('<f4')),'componentType':5126,'count':len(jn),'type':'MAT4'}); nodes.append({'name':'mesh','mesh':0,'skin':0})
        ok,j=cv2.imencode('.jpg',s.tex,[1,getattr(s,'quality',90)]); iv=push(j.ravel())
        mt=lambda n,e:{'name':n,'pbrMetallicRoughness':{'baseColorTexture':{'index':0},'metallicFactor':0,'roughnessFactor':.85},**({'emissiveTexture':{'index':0},'emissiveFactor':[1,1,1]} if e else {})}
        js=json.dumps({'asset':{'version':'2.0','generator':'Hellrift sculpt'},'scene':0,'scenes':[{'name':s.n,'nodes':[0,len(nodes)-1]}],'nodes':nodes,'meshes':[{'name':s.n,'primitives':prims}],'skins':[{'joints':[at[n] for n in jn],'inverseBindMatrices':ib}],'materials':[mt('painting',0),mt('glow',1)],'textures':[{'source':0,'sampler':0}],'samplers':[{'magFilter':9729,'minFilter':9987,'wrapS':33071,'wrapT':33071}],'images':[{'bufferView':iv,'mimeType':'image/jpeg'}],'accessors':acc,'bufferViews':bv,'buffers':[{'byteLength':len(buf)}]}).encode(); js+=b' '*(-len(js)%4)
        open(path,'wb').write(struct.pack('<III',0x46546C67,2,28+len(js)+len(buf))+struct.pack('<II',len(js),0x4E4F534A)+js+struct.pack('<II',len(buf),0x4E4942)+buf); print(s.n,'triangles',tri,'corners',pt,'KB',os.path.getsize(path)//1024,'texture scale %.2f'%s.k)
