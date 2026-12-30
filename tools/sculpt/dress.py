"""dress.py small|fine FROM_DIR TO_DIR NAME... : real heads and boots for finished figures"""
import sys; sys.dont_write_bytecode=True
import look,visage,boots,refit,cv2,numpy as np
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
    pieces+=boots.shod(n,m,kind)
    print(n,kind,*refit.write(src,dst,m,pieces,84 if kind=='small' else 90,nat))
if __name__=='__main__':
    kind,a,b=sys.argv[1:4]
    for n in sys.argv[4:]: dress(n,kind,f'{a}/{n}.glb',f'{b}/{n}.glb')
