# Reads a finished GLB back and draws it, so what is shown is what is in the file.
import numpy as np,cv2,json,struct,sys
from sculpt import raster,sample
def load(f):
    d=open(f,'rb').read(); n=struct.unpack('<I',d[12:16])[0]; j=json.loads(d[20:20+n]); b=d[28+n:]
    def acc(i):
        a=j['accessors'][i]; v=j['bufferViews'][a['bufferView']]; k={'VEC4':4,'VEC3':3,'VEC2':2,'SCALAR':1,'MAT4':16}[a['type']]; return np.frombuffer(b,{5126:'<f4',5123:'<u2',5121:'u1'}[a['componentType']],a['count']*k,v['byteOffset']).reshape(-1,k)
    v=j['bufferViews'][j['images'][0]['bufferView']]; tex=cv2.imdecode(np.frombuffer(b[v['byteOffset']:v['byteOffset']+v['byteLength']],np.uint8),1).astype(np.float32); o=0;A=[[],[],[],[],[],[],[]]
    for p in j['meshes'][0]['primitives']:
        q=p['attributes']; P=acc(q['POSITION']); A[0].append(P);A[1].append(acc(q['NORMAL']));A[2].append(acc(q['TEXCOORD_0']));A[3].append(acc(p['indices']).reshape(-1,3).astype(int)+o);A[4].append(acc(q['JOINTS_0']).astype(int));A[5].append(acc(q['WEIGHTS_0']));A[6].append(np.full(len(P),float(p['material']))); o+=len(P)
    sk=j['skins'][0]; jn=[j['nodes'][i]['name'] for i in sk['joints']]; piv=-acc(sk['inverseBindMatrices']).reshape(-1,4,4)[:,3,:3]; par={c:n['name'] for n in j['nodes'] for c in n.get('children',[])}; par={j['nodes'][c]['name']:n for c,n in par.items()}
    return [np.concatenate(a) for a in A]+[tex,jn,piv,par]
def pose(m,turn):
    P,N,U,T,Jn,W,G,tex,jn,piv,par=m; M={}
    def mat(n):
        if n not in jn: return np.eye(4)
        if n in M: return M[n]
        a=turn.get(n,(0,0,0)); cx,cy,cz=np.cos(a);sx,sy,sz=np.sin(a); Rm=np.array([[cy,0,sy],[0,1,0],[-sy,0,cy]])@np.array([[1,0,0],[0,cx,-sx],[0,sx,cx]])@np.array([[cz,-sz,0],[sz,cz,0],[0,0,1]]); q=np.eye(4); q[:3,:3]=Rm; p=piv[jn.index(n)]; q[:3,3]=p-Rm@p; M[n]=mat(par.get(n,''))@q; return M[n]
    B=np.stack([mat(n) for n in jn]); X=np.einsum('nk,nkab->nab',W,B[Jn]); return np.einsum('nab,nb->na',X[:,:3,:3],P)+X[:,:3,3],np.einsum('nab,nb->na',X[:,:3,:3],N)
def view(m,yaw,turn={},W=430,H=620,k=265,el=.60,light=1):
    P,N=pose(m,turn); U,T,G,tex=m[2],m[3],m[6],m[7]; TH,TW=tex.shape[:2]; c,s=np.cos(yaw),np.sin(yaw); x=P[:,0]*c+P[:,2]*s; z=-P[:,0]*s+P[:,2]*c; ce,se=np.cos(el),np.sin(el); sx=x*k+W/2; sy=H-60-(P[:,1]*ce-z*se)*k/ce; D=P[:,1]*se+z*ce; nx=N[:,0]*c+N[:,2]*s; nz=-N[:,0]*s+N[:,2]*c; lit=.62+.62*np.clip(-.45*nx+.55*N[:,1]+.70*nz,0,1); lit=np.where(G>0,1.25,lit)
    a=np.c_[sx,sy]; t=a[T]; e1,e2=t[:,1]-t[:,0],t[:,2]-t[:,0]; e=e1[:,0]*e2[:,1]-e1[:,1]*e2[:,0]; out,zb=raster(a,np.c_[D,U[:,0]*TW-.5,U[:,1]*TH-.5,lit],T[e<0],W,H,0); hit=zb>-1e8; q=cv2.remap(tex,out[...,1],out[...,2],cv2.INTER_LINEAR); im=np.full((H,W,3),64,np.float32); im[hit]=(q*out[...,3:4])[hit]; return np.clip(im,0,255).astype(np.uint8)
def sheet(f,out,el=.60,turn={},angles=(0,45,90,135,180,270),**kw):
    m=load(f); t=[]
    for a in angles: i=view(m,np.radians(a),turn,el=el,**kw); cv2.putText(i,str(a),(8,24),0,.7,(80,220,255),2,16); t.append(i)
    cv2.imwrite(out,np.vstack([np.hstack(t[:3]),np.hstack(t[3:6])]),[1,90])
BUMP=1.7
def game(m,yaw,turn={},W=430,H=620,k=265,L=(.62,.56,.60),D=(-.45,.45,.77),new=True,page=(26,22,24),low=40,mid=None,cover=False):
    """The figure as the game's own shader (SOLID in src/gpu.rs) lights it: `L` the light there, `D` the way it comes from
    (across, towards the viewer, up). `new=False` is how it was lit before the paint had relief."""
    P,N=pose(m,turn); U,T,G,tex=m[2],m[3],m[6],m[7]/255.; TH,TW=tex.shape[:2]; c,s=np.cos(yaw),np.sin(yaw)
    st,ct=.5646,.8253; x=P[:,0]*c+P[:,2]*s; z=-P[:,0]*s+P[:,2]*c; y=P[:,1]; a=np.c_[x*k+(W/2 if mid is None else mid),H-low-(y-z*st/ct)*k]; dep=y*st/ct+z
    nx=N[:,0]*c+N[:,2]*s; nz=-N[:,0]*s+N[:,2]*c; nd=np.c_[nx,N[:,1]*ct-nz*st]
    t=a[T]; e1,e2=t[:,1]-t[:,0],t[:,2]-t[:,0]; e=e1[:,0]*e2[:,1]-e1[:,1]*e2[:,0]
    o,zb=raster(a,np.c_[dep,U[:,0]*TW-.5,U[:,1]*TH-.5,nd,G],T[e<0],W,H,0); hit=zb>-1e8
    big=2 if TW>1100 and k<TW*.35 else 1; t0=cv2.resize(tex,(TW//big,TH//big),interpolation=cv2.INTER_AREA).astype(np.float32) if big>1 else tex.astype(np.float32); u,v=o[...,1]/big,o[...,2]/big
    f=lambda du,dv:cv2.remap(t0,u+du,v+dv,cv2.INTER_LINEAR,borderMode=cv2.BORDER_REPLICATE)[...,::-1]
    c0=f(0,0); lamp=(o[...,5]>.5)[...,None].astype(np.float32); n2=o[...,3:5].copy(); lum=lambda q:q@np.array([.35,.5,.15],np.float32)
    if new:
        e_=t0.shape[1]/1024.; g=np.stack([lum(f(e_,0))-lum(c0),lum(f(0,e_))-lum(c0)],-1); g*=np.clip((np.abs(g).max(-1,keepdims=True)-.008)/.03,0,1); g=np.clip(g*BUMP,-.55,.55)*(1-lamp); n2+=np.stack([-g[...,0],g[...,1]],-1); q=np.linalg.norm(n2,axis=-1,keepdims=True); n2=n2/np.maximum(q/.985,1)
    c1=np.minimum(c0*1.22,1); c1=c1**1.76; vz=np.sqrt(np.clip(1-(n2**2).sum(-1),0,1)); n=np.stack([n2[...,0],vz*ct-n2[...,1]*st,n2[...,1]*ct+vz*st],-1); n/=np.linalg.norm(n,axis=-1,keepdims=True)+1e-9
    L=np.array(L,np.float32); D=np.array(D,float); D/=np.linalg.norm(D); eye=np.array([0,ct,st]); h=D+eye; h/=np.linalg.norm(h); dot=lambda w:np.clip(n@np.asarray(w),0,1)[...,None]
    face=dot(D); rim=((1-vz)**3)[...,None]; key=dot(np.array([-.62,.35,.70])/1.0)
    if not new:
        col=c1*(L*(.62+.74*face)+.19)+L*.05*dot(h)**10+L/(1+.4*L)*(.06+.9*c1)*rim*np.clip((n@D)[...,None]+.35,0,None)
        kk=.86+.30*key
    else:
        up=n[...,2:3]*.5+.5; amb=np.array([.115,.095,.085])*(1-up)+np.array([.20,.225,.29])*up; w=lum(c1)[...,None]
        col=c1*(L*(.44+1.02*face)+amb)+L*(dot(h)**26*(.03+1.5*w*w)+dot(h)**7*(.02+.22*w))+L/(1+.4*L)*(.05+1.0*c1)*rim*np.clip((n@D)[...,None]+.35,0,None)
        kk=.76+.46*key
    foot=np.clip((H-low-np.mgrid[:H,:W][0])/(46*k/142.*1.9/1.0),0,1)[...,None]; foot=foot*foot*(3-2*foot); col*=.60+.40*foot
    mx=np.maximum(col.max(-1,keepdims=True),1e-3); col=(col/(1+.35*mx))*.3+col*(1-np.exp(-1.15*mx))/mx*.7; col=np.sqrt(np.clip(col*1.06,0,None))*kk; col=np.minimum(col,.94)
    col=np.where(lamp>0,np.sqrt(c1)*1.02+.05,col); im=np.empty((H,W,3),np.float32); im[:]=np.array(page)/255.; im[hit]=col[hit][:,::-1]; im=(np.clip(im,0,1)*255).astype(np.uint8); return (im,hit) if cover else im
