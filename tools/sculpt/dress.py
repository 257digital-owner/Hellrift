"""dress.py small|fine FROM_DIR TO_DIR NAME... : real heads and boots for finished figures"""
import sys; sys.dont_write_bytecode=True
import look,visage,boots,refit,cv2,numpy as np
DEEP=1.62
def dress(n,kind,src,dst):
    m=look.load(src); pieces=[]; nat=None
    if n in visage.FACES:
        F=visage.FACES[n]; P,N,pc,dark,wh,gone=visage.head(n,m,kind); m[0],m[1]=P,N; m[3]=m[3][~gone]; pieces.append(pc)
        if dark is not None:
            dark=dark[~gone]; t=m[7].copy(); s=t.shape[0]; mk=np.zeros(t.shape[:2],np.uint8)
            for q in m[2][m[3][dark]]: cv2.fillConvexPoly(mk,np.round(q*s-.5).astype(int),1)
            sk=np.zeros(t.shape[:2],np.uint8)       # skin of the old face left along the hem
            for q in m[2][m[3][F['rim'][~gone]]]: cv2.fillConvexPoly(sk,np.round(q*s-.5).astype(int),1)
            b,g_,r=t[...,0],t[...,1],t[...,2]; sk=(sk>0)&(r>g_*1.18+4); mk=np.maximum(mk,cv2.dilate(sk.astype(np.uint8),np.ones((3,3),np.uint8)))
            mk=cv2.GaussianBlur(mk.astype(np.float32),(0,0),2)[...,None]; g=t.mean(-1,keepdims=True)*.32; m[7]=t*(1-mk)+g*mk
        if F.get('full'): nat=(wh[m[3]]>.5).all(1)
    if n in visage.FACES and visage.FACES[n].get('locks'):
        import locks; nu,nv=visage.FACES[n]['mesh'][kind=='fine']; pieces.append(locks.made(n,pieces[0][0],(nv,nu),[m[8].index(x) for x in ('head','chest','limb2')],kind)); pieces.append(locks.hammer(m[8].index('held_r')))
    pieces+=boots.shod(n,m,kind)
    if visage.FACES.get(n,{}).get('close'):    # sheets painted on white are far lighter than those painted on black: brought down to the same depth
        def deep(t,g=visage.FACES[n].get('deep',DEEP)): f=(np.clip(t,0,255)/255.)**g; l=f.mean(-1,keepdims=True); return np.clip((l+(f-l)*visage.FACES[n].get('rich',1.32))*255,0,255).astype(np.float32)
        m[7]=deep(m[7]); pieces=[p[:6]+(deep(p[6]),) for p in pieces]
    print(n,kind,*refit.write(src,dst,m,pieces,84 if kind=='small' else 90,nat))
if __name__=='__main__':
    kind,a,b=sys.argv[1:4]
    for n in sys.argv[4:]: dress(n,kind,f'{a}/{n}.glb',f'{b}/{n}.glb')
