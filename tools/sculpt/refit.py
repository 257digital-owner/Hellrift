"""Puts new pieces with paint of their own into a finished GLB: `write(path, m, pieces, whole)`. The new paint lies in a strip
under the old sheet, in a material called "own": no dye of a player's outfit reaches it, and the light keeps calm on it."""
import json,struct,os
import numpy as np,cv2
import look

def write(src,dst,m,pieces,quality,natural=None):
    """`m`: the model as changed. `pieces`: (places, normals, paint places 0..1, triangles, joints, weights, square picture).
    `natural`: which old triangles also keep their painter's colours."""
    d=open(src,'rb').read(); n=struct.unpack('<I',d[12:16])[0]; j=json.loads(d[20:20+n]); b=d[28+n:]
    P,N,UV,T,Jn,W,G,tex=m[:8]; w=tex.shape[1]; strip=max(p[6].shape[0] for p in pieces); H=w; top=w-strip; img=np.zeros((H,w,3),np.float32); img[:top]=cv2.resize(tex,(w,top),interpolation=cv2.INTER_AREA); x=0      # the sheet stays square: browsers only make small copies of those
    UV=UV*[1,top/H]; ks=[]
    seen={}
    for p in pieces:
        s=p[6].shape[0]; wd=p[6].shape[1]
        if id(p[6]) in seen: ks.append(p[2]*[wd/w,s/H]+[seen[id(p[6])]/w,top/H]); continue
        seen[id(p[6])]=x; assert x+wd<=w; img[top:top+s,x:x+wd]=p[6]; ks.append(p[2]*[wd/w,s/H]+[x/w,top/H]); x+=wd
    buf=b''; bv=[]; acc=[]
    def push(a,t=0):
        nonlocal buf; bv.append({'buffer':0,'byteOffset':len(buf),'byteLength':a.nbytes,**({'target':t} if t else {})}); buf+=a.tobytes(); buf+=b'\0'*(-len(buf)%4); return len(bv)-1
    natural=np.zeros(len(T),bool) if natural is None else natural; lit=(G[T]>.5).all(1); prims=[]; tri=0
    def prim(P,N,U,T,J,W,mat):
        nonlocal tri; tri+=len(T); i=len(acc); assert len(P)<65536; a=P.astype('<f4')
        acc.extend([{'bufferView':push(a,34962),'componentType':5126,'count':len(P),'type':'VEC3','min':[float(v) for v in a.min(0)],'max':[float(v) for v in a.max(0)]},{'bufferView':push(N.astype('<f4'),34962),'componentType':5126,'count':len(P),'type':'VEC3'},
         {'bufferView':push(U.astype('<f4'),34962),'componentType':5126,'count':len(P),'type':'VEC2'},{'bufferView':push(J.astype('u1'),34962),'componentType':5121,'count':len(P),'type':'VEC4'},{'bufferView':push(W.astype('<f4'),34962),'componentType':5126,'count':len(P),'type':'VEC4'},{'bufferView':push(T.ravel().astype('<u2'),34963),'componentType':5123,'count':T.size,'type':'SCALAR'}])
        prims.append({'attributes':{'POSITION':i,'NORMAL':i+1,'TEXCOORD_0':i+2,'JOINTS_0':i+3,'WEIGHTS_0':i+4},'indices':i+5,'material':mat})
    def some(on,mat):
        t=T[on]
        if not len(t): return
        u,inv=np.unique(t,return_inverse=True); prim(P[u],N[u],UV[u],inv.reshape(-1,3),Jn[u],W[u],mat)
    some(~lit&~natural,0); some(lit,1); some(~lit&natural,2)
    o=0; A=[[],[],[],[],[],[]]
    for p,uv in zip(pieces,ks):
        for a,q in zip(A,(p[0],p[1],uv,p[3]+o,p[4],p[5])): a.append(q)
        o+=len(p[0])
    prim(*[np.concatenate(a) for a in A],2)
    sk=j['skins'][0]; a=j['accessors'][sk['inverseBindMatrices']]; v=j['bufferViews'][a['bufferView']]; raw=np.frombuffer(b,'<f4',a['count']*16,v['byteOffset']); sk['inverseBindMatrices']=len(acc); acc.append({'bufferView':push(raw),'componentType':5126,'count':a['count'],'type':'MAT4'})
    ok,q=cv2.imencode('.jpg',np.clip(img,0,255).astype(np.uint8),[1,quality]); j['images'][0]['bufferView']=push(q.ravel()); mt=j['materials']
    while len(mt)<2: mt.append({**mt[0],'name':'lamp','emissiveTexture':{'index':0},'emissiveFactor':[1,1,1]})
    mt[2:]=[{**{k:v for k,v in mt[0].items()},'name':'own'}]
    j['meshes'][0]['primitives']=prims; j['accessors']=acc; j['bufferViews']=bv; j['buffers']=[{'byteLength':len(buf)}]; js=json.dumps(j,separators=(',',':')).encode(); js+=b' '*(-len(js)%4)
    open(dst,'wb').write(struct.pack('<III',0x46546C67,2,28+len(js)+len(buf))+struct.pack('<II',len(js),0x4E4F534A)+js+struct.pack('<II',len(buf),0x4E4942)+buf); return tri,os.path.getsize(dst)//1024
