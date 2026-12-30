"""Footwear for finished figures: a sole, a heel, a toe and an ankle where a leg only came to an end. Each pair follows the
boots in that hero's painting: which stuff, how many plates, where the straps go."""
import numpy as np,cv2
from scipy.optimize import least_squares
from scipy.interpolate import RBFInterpolator
from visage import normals,smooth,turned
from sculpt import raster
# `at`: marks of the boot in the painting. toe: its tip on the ground; bend: where the foot meets the leg; af, ab: the ankle's
# front and back; hb: the heel; ball: the near edge of the sole. l and r: the sides of a foot seen from ahead.
S={
 'ravager':dict(size=.335,toe=1.12,at=dict(toe=(527,955),bend=(482,890),af=(472,862),ab=(412,862),hb=(404,948),ball=(470,960))),
 'stormcaller':dict(size=.31,at=dict(toe=(512,940),bend=(464,880),af=(452,850),ab=(404,850),hb=(401,936),ball=(465,943))),
 'sunfist':dict(size=.285,bare=1,at=dict(toe=(222,976),bend=(283,922),af=(290,900),ab=(334,905),hb=(338,962),ball=(272,979))),
 'gravewright':dict(size=.31,at=dict(toe=(565,940),bend=(517,885),af=(510,855),ab=(470,855),hb=(473,932),ball=(522,943))),
 'duskstalker':dict(size=.275,heel=.03,at=dict(toe=(179,1002),bend=(210,948),af=(214,915),ab=(255,920),hb=(254,990),ball=(226,1001))),
 'aegisborn':dict(size=.32,at=dict(toe=(237,972),bend=(284,904),af=(298,878),ab=(351,885),hb=(355,960),ball=(315,966))),
 'druid':dict(size=.345,toe=1.25,at=dict(toe=(497,1147),bend=(487,1074),al=(434,1052),ar=(516,1056),sl=(444,1138),sr=(527,1132))),
 'sorceress':dict(size=.26,heel=.05,slim=.88,at=dict(toe=(310,1172),bend=(330,1104),al=(320,1076),ar=(358,1076),sr=(352,1160),sl=(308,1160))),
 'paladin':dict(size=.32,at=dict(toe=(188,1166),bend=(236,1091),af=(249,1065),ab=(310,1070),hb=(311,1155),ball=(266,1161))),
 'hexer':dict(size=.31,toe=1.05,at=dict(toe=(206,991),bend=(256,940),af=(263,918),ab=(303,918),hb=(305,985),ball=(262,997))),
 'huntress':dict(size=.265,heel=.03,at=dict(toe=(272,1169),bend=(312,1111),af=(316,1085),ab=(355,1085),hb=(356,1160),ball=(316,1172))),
 'assassin':dict(size=.265,heel=.045,slim=.92,at=dict(toe=(385,1187),bend=(425,1130),af=(427,1104),ab=(461,1104),hb=(462,1174),ball=(431,1190))),
 'tovin':dict(size=0.35,toe=1.15,at=dict(toe=(631, 959),bend=(570, 866),af=(562, 844),ab=(448, 852),hb=(450, 929),ball=(548, 966))),
 'maren':dict(size=0.31,at=dict(toe=(197, 959),bend=(263, 870),af=(266, 852),ab=(329, 855),hb=(329, 929),ball=(251, 961))),
 'silas':dict(size=0.31,at=dict(toe=(235, 929),bend=(308, 855),af=(312, 840),ab=(377, 844),hb=(377, 896),ball=(297, 931))),
 'fizz':dict(size=0.3,at=dict(toe=(531, 955),bend=(472, 881),af=(461, 863),ab=(398, 866),hb=(400, 922),ball=(472, 959))),
 'mort':dict(size=0.32,toe=1.1,at=dict(toe=(418, 1029),bend=(462, 944),af=(459, 918),ab=(533, 922),hb=(535, 988),ball=(503, 1036))),
}
def shape(ph,t,q,ra):
    """The foot in its own measure: the ankle's middle at 0, toes ahead (z), the sole on 0."""
    L=q['size']; back=ra*1.12; c,s=np.cos(ph),np.sin(ph); m=(1+c)/2; zc,half=(L-back)/2-back/2,L/2; z0=zc+half*c; f=np.clip((z0+back)/L,0,1); wd=L*np.interp(f,[0,.15,.42,.72,.9,1],[.16,.175,.16,.215,.18,.15])*q.get('slim',1)*(1+(q.get('toe',1)-1)*f); x0=wd*np.sign(s)*np.abs(s)**.85
    hh=q.get('heel',0)*smooth(.62,.18,f)
    kt=np.interp(t,[0,.09,.24,.42,.60,.80,1],[0,0,.03,.26,.62,1,1]); kb=np.interp(t,[0,.09,.35,.60,.80,1],[0,0,.0,.45,1,1]); k=kt*m+kb*(1-m)
    yt=np.interp(t,[0,.09,.16,.24,.42,.60,.80,1],[0,.05,.13,.185,.255,.33,.52,.70])*q.get('toe',1)**.5; yb=np.interp(t,[0,.09,.35,.60,.80,1],[0,.05,.22,.38,.52,.70]); y=(yt*m+yb*(1-m))*L+hh*np.where(t<.02,0,1)*(1-.0*t)
    cuff=1+.03*smooth(.80,.90,t)+(.34*np.exp(-((t-.90)/.07)**2) if 'fur' in q else 0); xa,za=ra*1.07*s*cuff,ra*1.07*c*cuff
    swell=1+.05*np.exp(-((t-.17)/.07)**2); x=(x0*swell)*(1-k)+xa*k; z=zc+(z0-zc)*swell; z=z*(1-k)+za*k
    if 'lames' in q:            # every plate stands a little over the next
        n=q['lames']; g=np.clip((t-.16)/.52,0,.999)*n; st=(1-(g%1))*smooth(.1,.55,m)*((t>.16)&(t<.68)); y=y+st*L*.018
    if 'bare' in q:             # toes
        g=np.clip((ph+.95)/1.9,0,.9999)*5; b=np.abs(np.sin(np.pi*g))**.6; on=(np.abs(ph)<.95)*smooth(.40,.24,t)*(t>.02); z=z-(1-b)*L*.07*on; y=y-(1-b)*L*.05*on*smooth(.05,.16,t); y=y-L*.035*on
    return np.stack([x,y,z],-1)
def paint(n,q,N,ra):
    """The boot's paint, taken from the painting: the side turned to the painter serves for both."""
    im=np.load(f'/tmp/art/{n}.npz'); art=im['im'][...,:3].astype(np.float32); A=q['at']; right=A['toe'][0]>np.mean([A[k][0] for k in A if k!='toe']); front='al' in A; near=-1 if right else 1
    P3=lambda ph,t: shape(np.array([ph],float),np.array([t]),q,ra)[0]
    # a round ankle ends, to the eye, where it turns away and not at its front and back
    y_=.85; sg_=1 if right else -1; pts=dict(toe=P3(0,.09),bend=P3(sg_*(1.57-y_)*.6,.62),af=P3(sg_*(1.57-y_),1),ab=P3(-sg_*(1.57+y_),1),hb=P3(-sg_*2.75,.05),ball=P3(near*1.05,.07),al=P3(-1.57,1),ar=P3(1.57,1),sl=P3(-1.2,.08),sr=P3(1.2,.08)); names=list(A); X=np.array([pts[k] for k in names]); p2=np.array([A[k] for k in names],float); L=q['size']; s0=np.ptp(p2[:,1])/(.68*L)
    def cam(c,X): Y=X@turned(c[0],c[1],c[2]).T; return np.c_[c[4]+c[3]*Y[:,0],c[5]-c[3]*Y[:,1],c[3]*Y[:,2]]
    y0=(.15 if front else 1.0)*(1 if right else -1)
    bad=lambda c: np.r_[((cam(c,X)[:,:2]-p2)/(s0*L)*100).ravel(),(c[0]-y0)*(12 if not front else 25),(c[1]-.12)*30,c[2]*30]
    c=least_squares(bad,[y0,.12,0,s0,*p2.mean(0)]).x; e=p2-cam(c,X)[:,:2]; print('  boot turn %.0f down %.0f, worst mark off by %.1f of %.0f px'%(*np.degrees(c[:2]),np.abs(e).max(),c[3]*L))
    warp=RBFInterpolator(X/L,e,kernel='thin_plate_spline',smoothing=1e-3,degree=1)
    v,u=np.meshgrid(1-(np.arange(N)+.5)/N,(np.arange(N)+.5)/N,indexing='ij'); ph=(u*2-1)*np.pi; X=shape(ph,v,q,ra); dx=np.gradient(X,axis=1); dy=-np.gradient(X,axis=0); nt=np.cross(dx,dy); nt/=np.linalg.norm(nt,axis=-1,keepdims=True)+1e-12; R=turned(*c[:3]); fz=(nt@R.T)[...,2]; fz=fz*np.sign(np.median(fz[int(N*.6):int(N*.8),int(N*(.40 if near<0 else .55)):int(N*(.45 if near<0 else .60))])+1e-9)
    c3=cam(c,X.reshape(-1,3)); at=(c3[:,:2]+warp(X.reshape(-1,3)/L)).astype(np.float32).reshape(N,N,2); mine=cv2.remap(art,at[...,0],at[...,1],cv2.INTER_CUBIC,borderMode=cv2.BORDER_REPLICATE)
    j=np.arange(N*N).reshape(N,N)[::4,::4]; ff=np.stack([j[:-1,:-1],j[:-1,1:],j[1:,1:],j[1:,:-1]],-1).reshape(-1,4); ft=np.r_[ff[:,[0,1,2]],ff[:,[0,2,3]],ff[:,[0,2,1]],ff[:,[0,3,2]]]; off=c3[:,:2].min(0)-4; Z=4; hh=(np.ptp(c3[:,:2],axis=0)+8)*Z; _,zb=raster((c3[:,:2]-off)*Z,c3[:,2:3],ft,int(hh[0]),int(hh[1]),0); dz=cv2.remap(zb,((c3[:,0]-off[0])*Z).astype(np.float32).reshape(N,N),((c3[:,1]-off[1])*Z).astype(np.float32).reshape(N,N),cv2.INTER_LINEAR); seen=(c3[:,2].reshape(N,N)>dz-c[3]*L*.05).astype(np.float32); seen=cv2.GaussianBlur(cv2.erode(seen,np.ones((5,5))),(0,0),N/160)
    sky=(cv2.GaussianBlur(art,(0,0),2).mean(-1)>(20 if n=='hexer' else 30)).astype(np.uint8)|im['m'][0].astype(np.uint8); sky=cv2.morphologyEx(sky,cv2.MORPH_CLOSE,np.ones((13,13),np.uint8)); sky=cv2.GaussianBlur(sky.astype(np.float32),(0,0),1.); w=smooth(.22,.62,fz)*seen*smooth(.45,.95,cv2.remap(sky,at[...,0],at[...,1],cv2.INTER_LINEAR)); w=cv2.GaussianBlur(w.astype(np.float32),(0,0),N/110)
    w2=w[:,::-1]; other=mine[:,::-1]; a1,a2=w**2.5+1e-6,w2**2.5*.8+1e-6; new=(mine*a1[...,None]+other*a2[...,None])/(a1+a2)[...,None]; sure=smooth(.05,.40,np.maximum(w,w2)).astype(np.float32)
    H=N//2; pad=lambda i:np.concatenate([i[:,-H:],i,i[:,:H]],1); num,den=np.zeros((N,N+2*H,3)),np.zeros((N,N+2*H,1))
    for sg,f in ((N/60,1),(N/20,.02),(N/7,4e-4),(N/3,8e-6),(N/1.2,1e-8)): num+=f*cv2.GaussianBlur(pad(new*sure[...,None]).astype(np.float32),(0,0),sg); den+=f*cv2.GaussianBlur(pad(sure).astype(np.float32),(0,0),sg)[...,None]
    fill=(num/(den+1e-14))[:,H:-H]; rng=np.random.RandomState(len(n)); k=N/320.; fill=fill*(1+.35*cv2.GaussianBlur(rng.randn(N,N).astype(np.float32),(0,0),1.6*k)*3.2*.6+.25*cv2.GaussianBlur(rng.randn(N,N).astype(np.float32),(0,0),6*k)*12*.5)[...,None]
    I=new*sure[...,None]+fill*(1-sure)[...,None]
    if 'bare' not in q: so=smooth(.085,.070,v); I=I*(1-so*.72)[...,None]; I=I*(1+.5*np.exp(-((v-.10)/.007)**2))[...,None]
    I=np.clip(I,0,250); e=cv2.GaussianBlur(I,(0,0),1.2*k); return np.clip(I*.84+(I-e)*.55+2,2,250).astype(np.float32)
def shod(n,m,kind):
    """Puts boots under the legs of `m`, whose places it changes. Returns pieces to add."""
    if n not in S: return []
    q=S[n]; P,W,Jn=m[0],m[5],m[4]; SZ=(256,512)[kind=='fine']; pic=None; out=[]; nu,nv=((25,15),(49,27))[kind=='fine']
    for lg,sd in (('shin_l',1),('shin_r',-1)):
        if lg not in m[8]: continue
        i=m[8].index(lg); own=(W*(Jn==i)).sum(1)>.5; v=P[own]
        if len(v)<12: continue
        lo=v[:,1].min(); a=v[(v[:,1]>lo+.12)&(v[:,1]<lo+.24)]
        if len(a)<6: continue
        ax=(a[:,[0,2]].min(0)+a[:,[0,2]].max(0))/2; r=np.percentile(np.linalg.norm(a[:,[0,2]]-ax,axis=1),70)
        if r<.03: continue
        low=v[v[:,1]<lo+.07][:,[0,2]]-ax; far=low[np.linalg.norm(low,axis=1).argmax()]; an=np.arctan2(far[0],far[1]) if np.linalg.norm(far)>r*1.45 else sd*.22
        an=np.clip(an,-.75,.75); an=sd*max(an*sd,.10); ra=float(np.clip(r,.045,q['size']*.30)); y0=float(np.clip(lo,0,.05)); L=q['size']
        if pic is None: pic=paint(n,q,SZ,ra)
        ph,t=np.meshgrid(np.linspace(-np.pi,np.pi,nu),np.r_[0,.02,np.linspace(.09,1,nv-2)]); V=shape(ph,t,q,ra).reshape(-1,3); j=np.arange(nu*nv).reshape(nv,nu); f=np.stack([j[:-1,:-1],j[:-1,1:],j[1:,1:],j[1:,:-1]],-1).reshape(-1,4); T=np.r_[f[:,[0,1,2]],f[:,[0,2,3]]]
        uv=np.stack([(ph/np.pi+1)/2*(1-2/SZ)+1/SZ,1-np.clip(t,1/SZ,1-1/SZ)],-1).reshape(-1,2)
        cen=V[:nu].mean(0); V=np.r_[V,[cen]]; uv=np.r_[uv,[[.5,1-.03]]]; T=np.r_[T,np.stack([np.arange(nu-1),np.full(nu-1,len(V)-1),np.arange(1,nu)],1)]
        if (np.cross(V[T[:,1]]-V[T[:,0]],V[T[:,2]]-V[T[:,0]])*(V[T].mean(1)-[0,L*.2,L*.2])).sum()<0: T=T[:,::-1]
        N=normals(V,T); e=N[:nu*nv].reshape(nv,nu,3); s_=e[:,0]+e[:,-1]; e[:,0]=e[:,-1]=s_/(np.linalg.norm(s_,axis=-1,keepdims=True)+1e-9)
        if sd<0: V=V*[-1,1,1]; N=N*[-1,1,1]; T=T[:,::-1]; an=an
        R=np.array([[np.cos(an),0,np.sin(an)],[0,1,0],[-np.sin(an),0,np.cos(an)]]); V=V@R.T+[ax[0],y0,ax[1]]; N=N@R.T
        # the old stump goes inside
        on=own&(P[:,1]<y0+L*.62); d=P[on][:,[0,2]]-ax; l=np.linalg.norm(d,axis=1)+1e-9; lim=np.minimum(l,ra*np.interp(P[on][:,1]-y0,[L*.45,L*.62],[.62,1.0])); d*=(lim/l)[:,None]; Q=P[on].copy(); Q[:,0],Q[:,2]=ax[0]+d[:,0],ax[1]+d[:,1]; Q[:,1]=np.maximum(Q[:,1],y0+L*.22); P[on]=Q
        J=np.zeros((len(V),4),int); J[:,0]=i; Wt=np.zeros((len(V),4)); Wt[:,0]=1; out.append((V,N,uv,T,J,Wt,pic))
    m[0]=P; return out
