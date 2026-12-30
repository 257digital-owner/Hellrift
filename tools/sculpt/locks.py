"""Hanging dreadlocks for a figure that has a real head (`visage.py`): each is a round, tapering cord that starts on the scalp
and falls past the cheek, over the collar or down the back. Their paint is taken from the sheet's own portrait."""
import numpy as np,cv2
from scipy.interpolate import CubicSpline
# angle from straight ahead and row on the head, then the places it hangs through (right side of the picture; mirrored for the other), half its width
SIDE=[ (72,.80,[(.128,1.745,.060),(.134,1.640,.090),(.122,1.540,.150),(.112,1.420,.198)],.0135),
       (82,.78,[(.136,1.740,.030),(.146,1.630,.055),(.140,1.545,.125),(.140,1.450,.185)],.0145),
       (88,.86,[(.142,1.765,.010),(.156,1.660,.020),(.152,1.570,.070),(.150,1.490,.140)],.0135),
       (98,.74,[(.140,1.735,-.010),(.154,1.640,-.020),(.158,1.570,-.030),(.150,1.500,-.075)],.0150),
       (104,.84,[(.144,1.760,-.030),(.158,1.660,-.050),(.150,1.560,-.100),(.140,1.450,-.190)],.0150),
       (114,.72,[(.130,1.720,-.060),(.146,1.620,-.085),(.136,1.520,-.150),(.128,1.400,-.225)],.0155),
       (122,.82,[(.128,1.745,-.085),(.136,1.640,-.110),(.120,1.530,-.180),(.112,1.370,-.245)],.0150)]
BACK=[(126,.66,[(.118,1.715,-.095),(.126,1.620,-.130),(.118,1.500,-.205),(.108,1.330,-.268)],.0155),
      (134,.86,[(.108,1.775,-.110),(.118,1.670,-.140),(.108,1.540,-.205),(.100,1.400,-.252)],.0155),
      (140,.62,[(.092,1.700,-.130),(.106,1.610,-.160),(.104,1.500,-.220),(.078,1.310,-.275)],.0160),
      (150,.74,[(.050,1.775,-.150),(.085,1.660,-.175),(.092,1.540,-.215),(.090,1.350,-.262)],.0160),
      (160,.80,[(.035,1.780,-.160),(.058,1.660,-.195),(.066,1.530,-.232),(.062,1.330,-.275)],.0160),
      (166,.90,[(.030,1.815,-.150),(.046,1.690,-.200),(.046,1.550,-.240),(.046,1.390,-.275)],.0165),
      (172,.72,[(.016,1.775,-.165),(.026,1.655,-.205),(.034,1.520,-.240),(.028,1.320,-.282)],.0165)]
def paint(n,tall=256,wide=64):
    """One lock out of the portrait, straightened, twice side by side, and beads of its brass on the second."""
    z=np.load(f'/tmp/art/{n}_close.npz')['im'].astype(np.float32)
    def cord(p,hw):
        p=np.array(p,float); s=np.linspace(0,1,len(p)); t=np.linspace(0,1,tall); q=CubicSpline(s,p)(t); d=np.gradient(q,axis=0); d/=np.linalg.norm(d,axis=1,keepdims=True); nr=np.c_[-d[:,1],d[:,0]]; u=(np.arange(wide)+.5)/wide*2-1; g=q[:,None]-nr[:,None]*u[None,:,None]*hw
        return cv2.remap(z,g[...,0].astype(np.float32),g[...,1].astype(np.float32),cv2.INTER_AREA if 0 else cv2.INTER_LINEAR)
    a=cord([(1853,400),(1858,470),(1860,520),(1859,570)],15); b=cord([(1853,620),(1848,665),(1838,710),(1830,745)],15)
    out=np.concatenate([a,b],1); bead=cord([(1855,577),(1855,592),(1854,607)],15); bead=cv2.resize(bead,(wide,26),interpolation=cv2.INTER_AREA)
    # hair is the same all the way down: only its fine grain is kept, over one even tone
    lo=cv2.GaussianBlur(out,(0,0),14); out=np.clip((out-lo)*1.25+np.array([41,46,52.]),6,200); edge=1-.55*np.abs(np.linspace(-1,1,wide))**2.2; out*=np.tile(edge,2)[None,:,None]
    knots=1-.16*np.clip(np.sin(np.arange(tall)/tall*2*np.pi*17+np.sin(np.arange(tall)*.21)*1.4),0,1); out*=knots[:,None,None]
    for y in (168,): out[y:y+26,wide:]=bead
    return out.astype(np.float32)
def made(n,head,shape,joints,kind):
    """`head`: the places of the new head, `shape` its rows and columns; `joints`: head, chest and the one that swings."""
    import visage
    nv,nu=shape; H=head[:nv*nu].reshape(nv,nu,3); th=visage.angles(nu,1); mid=H.mean((0,1)); rows_,ring=((9,6),(16,9))[kind=='fine']; img=paint(n); rng=np.random.RandomState(7); A=[[],[],[],[],[],[]]; o=0
    for i,(a,v,ps,r) in enumerate(SIDE+BACK):
        for sd in (-1,1):
            j=np.abs(th-np.radians(a)*sd).argmin(); k=int(round(v*(nv-1))); root=H[k,j]; root=root+(mid-root)*.06
            p=np.array(ps)*[sd,1,1]+rng.randn(len(ps),3)*[.004,.006,.004]*np.linspace(0,1,len(ps))[:,None]; p[-1,1]+=rng.uniform(-.03,.03); p=np.r_[root[None],p]; s=np.r_[0,np.cumsum(np.linalg.norm(np.diff(p,axis=0),axis=1))]; f=CubicSpline(s,p); t=np.linspace(0,s[-1],rows_); c=f(t); d=f(t,1); d/=np.linalg.norm(d,axis=1,keepdims=True)
            out=np.cross(d,np.cross(np.array([sd*.8 if i<len(SIDE) else .1*sd,0,.5 if a<95 else -.6]),d)); out/=np.linalg.norm(out,axis=1,keepdims=True); sid=np.cross(d,out); q=np.linspace(0,1,rows_); w=r*np.interp(q,[0,.12,.7,.97,1],[.85,1.,.95,.62,.12])
            an=np.linspace(-np.pi,np.pi,ring+1); nr=out[:,None]*np.cos(an)[None,:,None]+sid[:,None]*np.sin(an)[None,:,None]; V=c[:,None]+nr*w[:,None,None]
            u=np.abs(an)/np.pi*.0+(.5+.46*np.sin(an/2)); half=(i+(sd>0))%2; uv=np.stack([np.broadcast_to((u+half)/2,V.shape[:2]),np.broadcast_to((.02+.96*q)[:,None],V.shape[:2])],-1)
            g=np.arange(rows_*(ring+1)).reshape(rows_,ring+1); f4=np.stack([g[:-1,:-1],g[:-1,1:],g[1:,1:],g[1:,:-1]],-1).reshape(-1,4); T=np.r_[f4[:,[0,1,2]],f4[:,[0,2,3]]]; V=V.reshape(-1,3); nr=nr.reshape(-1,3)
            if (np.cross(V[T[:,1]]-V[T[:,0]],V[T[:,2]]-V[T[:,0]])*nr[T[:,0]]).sum()<0: T=T[:,::-1]
            # it goes with the head above and lies on the shoulders below
            b=visage.smooth(1.70,1.54,V[:,1]); J=np.zeros((len(V),4),int); W=np.zeros((len(V),4)); J[:,0]=joints[0]; J[:,1]=joints[2] if i>=len(SIDE) else joints[1]; W[:,1]=b*(.85 if i<len(SIDE) else 1); W[:,0]=1-W[:,1]
            for x,y in zip(A,(V,nr,uv.reshape(-1,2),T+o,J,W)): x.append(y)
            o+=len(V)
    return tuple(np.concatenate(x) for x in A)+(img,)
# The smith's hammer: a spike, a block on the haft and a striking face, square and hard-edged. Each patch is a face of it on the sheet.
PATCH=dict(spike=[(56,240),(92,240),(110,356),(22,356)],block=[(20,424),(132,424),(172,526),(50,526)],face=[(62,594),(196,596),(222,658),(90,660)],neck=[(40,380),(104,380),(122,408),(34,408)])
def hammer(joint,at=(-182,122),U=523.):
    z=cv2.imread('/tmp/new1/duce/sheet2k.png').astype(np.float32); names=list(PATCH); wide=64
    tex=np.concatenate([cv2.warpPerspective(z,cv2.getPerspectiveTransform((np.array([[0,0],[wide,0],[wide,96],[0,96]],np.float32)),(np.array(PATCH[k],np.float32)/3+[20,540]).astype(np.float32)),(wide,96),flags=cv2.INTER_CUBIC|cv2.WARP_INVERSE_MAP) for k in names],1); tex=np.clip(tex*1.15,0,235)
    # height, half the width, and what the side below it is painted with
    rows=[(560,1.5,'spike'),(478,43,'neck'),(474,27,'neck'),(466,27,'neck'),(461,46,'block'),(398,46,'neck'),(392,30,'neck'),(382,30,'neck'),(374,55,'face'),(318,55,'neck'),(317,0,None)]
    A=[[],[],[]]; T=[]; o=0; tw=wide*len(names)
    for (y0,w0,k),(y1,w1,_) in zip(rows,rows[1:]):
        x0=names.index(k)*wide
        for s in range(4):
            a,b=[np.array([np.sin(t),np.cos(t)])*2**.5 for t in (np.pi/2*s-np.pi/4,np.pi/2*s+np.pi/4)]
            V=np.array([[at[0]+a[0]*w0,y0,at[1]+a[1]*w0],[at[0]+b[0]*w0,y0,at[1]+b[1]*w0],[at[0]+b[0]*w1,y1,at[1]+b[1]*w1],[at[0]+a[0]*w1,y1,at[1]+a[1]*w1]])/U
            n=np.cross(V[2]-V[1],V[3]-V[1])+np.cross(V[1]-V[0],V[3]-V[0]); m=np.array([(a+b)[0],0,(a+b)[1]]); m=m if y0-y1>8 else m*0+[0,1 if w1>w0 else -1,0]; n=n/(np.linalg.norm(n)+1e-12); flip=n@m<0; n=-n if flip else n
            A[0].append(V); A[1].append(np.repeat(n[None],4,0)); A[2].append(np.array([[x0+2,2],[x0+wide-2,2],[x0+wide-2,94],[x0+2,94]])/[tw,96.]); t=np.array([[0,1,2],[0,2,3]]); T.append((t[:,::-1] if not flip else t)+o); o+=4
    V,N,uv=(np.concatenate(q) for q in A); T=np.concatenate(T); c=np.cross(V[T[:,1]]-V[T[:,0]],V[T[:,2]]-V[T[:,0]]); bad=(c*N[T[:,0]]).sum(1)<0; T[bad]=T[bad][:,::-1]
    J=np.zeros((len(V),4),int); J[:,0]=joint; W=np.zeros((len(V),4)); W[:,0]=1
    return V,N,uv,T,J,W,tex
