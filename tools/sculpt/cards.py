# The front paintings of the twelve heroes, in the order of their classes, for the menus: one sheet with an alpha beside it.
import cv2,numpy as np,sys,struct; sys.path.insert(0,'.')
import sculpt,specs
O=sys.argv[1]; H=430; W=1024; x=y=0; sheet=np.zeros((2048,W,3),np.uint8); al=np.zeros((2048,W),np.uint8); idx=b''; rowh=0
for n in 'ravager stormcaller sunfist gravewright duskstalker aegisborn druid sorceress paladin hexer huntress assassin'.split():
    s=specs.S[n]; im,M=sculpt.views(n); m=M[0].copy()
    for p in s.get('erase',{}).get('f',[]): cv2.fillPoly(m,[np.array(p)],0)
    for p in s.get('fill',{}).get('f',[]): cv2.fillPoly(m,[np.array(p)],1)
    for c in s.get('fc',{}).get('f',[]): m|=sculpt.caps(m.shape,c)
    nn,lb,st,_=cv2.connectedComponentsWithStats(m); m=np.isin(lb,[i for i in range(1,nn) if st[i,4]>400]).astype(np.uint8)
    fx,g=s['f']; k=H/(g-s['top'])*.93; ys,xs=np.where(m); m[g+22:]=0; x0,x1,y0,y1=xs.min(),xs.max()+1,ys.min(),min(ys.max()+1,g+22)
    c=np.clip(255*(im/255.)**s.get('gamma',.8),0,255).astype(np.float32); c=sculpt.bleed(c,cv2.erode(m,np.ones((3,3)))>0)
    c=cv2.resize(c[y0:y1,x0:x1],None,fx=k,fy=k,interpolation=cv2.INTER_AREA); a=cv2.resize((cv2.GaussianBlur(cv2.erode(m,np.ones((3,3)))*255.,(0,0),1))[y0:y1,x0:x1],(c.shape[1],c.shape[0]),interpolation=cv2.INTER_AREA)
    h,w=a.shape
    if x+w>W: x=0;y+=rowh+4;rowh=0
    sheet[y:y+h,x:x+w]=np.clip(c,0,255); al[y:y+h,x:x+w]=a; hx,hy=s['pivots']['head'][:2]; print(n,w,h,'at',x,y,'head',round((hx-fx)*k),round((g-hy)*k)+22)
    idx+=struct.pack('<6H',x,y,w,h,round((fx-x0)*k),round((g-y0)*k)); x+=w+4; rowh=max(rowh,h)
hh=y+rowh; print('used',hh)
cv2.imwrite(O+'champions.jpg',sheet[:hh],[1,88]); cv2.imwrite(O+'champions.a.png',al[:hh]); open(O+'champions.idx','wb').write(idx)
