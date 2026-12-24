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
