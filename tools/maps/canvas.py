"""A painted map made walkable. From the painting, its height map and a few outlines: where one can walk, where there is water
or a drop, the relief for the light, what shines, and the shapes of whatever stands before a walker. `python3 canvas.py NAME`"""
import sys,os,struct
import numpy as np,cv2
R=os.path.join(os.path.dirname(os.path.abspath(__file__)),'../..')
M={'northeast_world_map_01':dict(height='/tmp/sheets/height1.png',water=20,
  walk=[ # ground, then the platform with both its stairs, then the road west over the chasm
   [(872,352),(905,335),(960,300),(1010,292),(1120,290),(1200,268),(1330,285),(1480,282),(1640,262),(1740,232),(1830,185),(1868,120),(1900,60),(1960,0),(2047,0),(2047,50),(1985,110),(1925,175),(1890,235),(1842,300),(1852,420),(1872,540),(1905,640),(1900,700),(1860,730),(1760,735),(1690,760),(1625,800),(1600,880),(1560,905),(1610,960),(1690,975),(1730,975),(1790,990),(1865,1000),(1885,1080),(1880,1151),(1440,1151),(1470,1090),(1500,1040),(1440,990),(1330,920),(1230,850),(1130,770),(1010,752),(935,745),(905,765),(840,775),(752,835),(712,868),(660,915),(650,970),(560,1010),(500,1090),(470,1151),(300,1151),(330,1090),(400,1050),(450,980),(520,915),(600,880),(660,840),(700,800),(760,762),(830,738),(800,700),(815,640),(770,610),(735,560),(745,520),(900,520),(905,440),(870,400)],
   [(455,118),(560,82),(700,88),(772,122),(796,165),(772,214),(826,246),(888,345),(850,372),(815,345),(742,240),(690,248),(600,252),(500,240),(462,262),(396,340),(345,338),(330,322),(420,232),(438,190),(432,150)],
   [(330,322),(396,340),(402,392),(440,432),(478,452),(470,492),(400,512),(300,558),(215,598),(130,652),(45,748),(0,770),(0,690),(80,628),(165,580),(270,512),(360,462),(392,440),(352,392),(318,352)]],
  # what stands before a walker: its outline, and where its foot is
  covers=[([(572,262),(574,215),(572,180),(578,166),(592,163),(603,172),(606,200),(608,240),(613,268),(590,282)],268),
   ([(438,262),(455,248),(470,222),(482,250),(500,245),(520,262),(524,300),(520,330),(528,380),(546,440),(520,465),(480,462),(468,430),(462,380),(452,340),(444,300)],455),
   ([(758,430),(790,398),(800,400),(835,440),(850,460),(880,465),(905,500),(895,520),(850,525),(800,520),(765,500)],505),
   ([(1683,375),(1692,340),(1705,308),(1735,293),(1765,300),(1784,330),(1788,370),(1782,430),(1745,435),(1742,380),(1752,345),(1740,325),(1718,330),(1712,360),(1716,395),(1690,392)],400),
   ([(1395,400),(1385,370),(1400,345),(1412,310),(1425,295),(1440,312),(1480,325),(1490,360),(1500,400),(1470,420),(1430,420)],405),
   ([(1690,960),(1700,880),(1720,790),(1745,735),(1800,722),(1860,728),(1895,745),(1915,800),(1930,900),(1925,1000),(1890,1010),(1880,900),(1870,830),(1840,785),(1800,785),(1760,830),(1745,900),(1745,960)],1000)],
  solid=[(765,430,900,512),(1395,318,1500,408),(1690,318,1716,392),(1742,318,1776,430),(568,215,614,262)]),
}
def make(n):
    q=M[n]; art=cv2.imread(f'{R}/assets/maps/{n}.png'); H,W=art.shape[:2]; h=cv2.resize(cv2.imread(q['height'],0),(W,H),interpolation=cv2.INTER_CUBIC)
    walk=np.zeros((H,W),np.uint8)
    for p in q['walk']: cv2.fillPoly(walk,[np.array(p,np.int32)],255)
    wet=cv2.morphologyEx((cv2.GaussianBlur(h,(0,0),2)<q['water']).astype(np.uint8),cv2.MORPH_OPEN,cv2.getStructuringElement(cv2.MORPH_ELLIPSE,(17,17))); wet=cv2.dilate(wet,cv2.getStructuringElement(cv2.MORPH_ELLIPSE,(9,9)))
    for x0,y0,x1,y1 in q['solid']: cv2.ellipse(walk,((x0+x1)//2,(y0+y1)//2),((x1-x0)//2,(y1-y0)//2),0,0,360,0,-1)
    # smooth shores; no gaps too narrow for a body, no lone puddles
    k=lambda r:cv2.getStructuringElement(cv2.MORPH_ELLIPSE,(2*r+1,2*r+1)); water=((walk>0)&(wet>0)).astype(np.uint8); ground=((walk>0)&(wet==0)).astype(np.uint8); ground=cv2.morphologyEx(ground,cv2.MORPH_OPEN,k(12)); c,lb,st,_=cv2.connectedComponentsWithStats(ground); ground=(lb==1+st[1:,4].argmax()).astype(np.uint8)
    holes=1-ground; c,lb,st,_=cv2.connectedComponentsWithStats(holes)
    for i in range(1,c):
        if st[i,4]<900: ground[lb==i]=1
    wetall=cv2.dilate(wet,k(6)); mask=np.where(ground>0,255,np.where((walk>0)|(wetall>0),128,0)).astype(np.uint8)
    # water no further than it matters: what is neither walked nor beside a walk is rock
    near=cv2.dilate(ground,k(60)); mask[(near==0)]=0
    lo=lambda i:cv2.resize(i,(W//2,H//2),interpolation=cv2.INTER_AREA)
    g=cv2.GaussianBlur((mask==255).astype(np.float32),(0,0),3); f=cv2.GaussianBlur((mask>=128).astype(np.float32),(0,0),3); cv2.imwrite(f'{R}/assets/maps/{n}.walk.png',np.dstack([np.zeros((H//2,W//2),np.uint8),(lo(f)*255).astype(np.uint8),(lo(g)*255).astype(np.uint8)]))
    # relief from the height map, and the painter's own light and shade for the fine part
    a=art.astype(np.float32); lum=a@np.array([.15,.5,.35],np.float32); z=cv2.GaussianBlur(h.astype(np.float32),(0,0),1.2)*.9+cv2.GaussianBlur(lum,(0,0),.8)*.35; nx=-cv2.Sobel(z,cv2.CV_32F,1,0,ksize=3)/8/9.; ny=-cv2.Sobel(z,cv2.CV_32F,0,1,ksize=3)/8/9.; l=np.sqrt(nx*nx+ny*ny+1); nx,ny=nx/l,ny/l
    w=cv2.GaussianBlur(cv2.erode(wet,k(3)).astype(np.float32),(0,0),3); gloss=.18+.42*w+.08*np.clip((lum-70)/120,0,1); rel=np.dstack([gloss*255,(np.clip(ny,-.8,.8)*.5+.5)*255,(np.clip(nx,-.8,.8)*.5+.5)*255])
    b,g_,r=a[...,0],a[...,1],a[...,2]; fire=np.clip((r-np.maximum(g_*1.25,b*1.3)-34)/90,0,1); teal=np.clip((np.minimum(g_,b)-r*1.22-34)/80,0,1); vio=np.clip((np.minimum(b,r)-g_*1.35-18)/70,0,1); glow=cv2.GaussianBlur(np.maximum.reduce([fire,teal*.8,vio]).astype(np.float32),(0,0),1.5)
    o=lambda i:cv2.resize(i.astype(np.float32),(W//2,H//2),interpolation=cv2.INTER_AREA)
    cv2.imwrite(f'{R}/assets/maps/{n}.map.jpg',o(rel),[1,90]); cv2.imwrite(f'{R}/assets/maps/{n}.glow.jpg',o(glow*255),[1,85]); cv2.imwrite(f'{R}/assets/maps/{n}.ground.jpg',art,[1,90])
    # shapes that stand before a walker, as rows of spans
    out=struct.pack('<H',len(q['covers'])); show=art.copy()
    for shape,foot in q['covers']:
        pts=np.array(shape,np.int32); x0,y0=pts.min(0); x1,y1=pts.max(0)+1; on=np.zeros((y1-y0,x1-x0),np.uint8); cv2.fillPoly(on,[pts-[x0,y0]],1); on=on>0
        spans=[]
        for y in range(0,y1-y0,2):
            r_=np.flatnonzero(np.diff(np.r_[0,on[y].astype(int),0]))
            for s,e in r_.reshape(-1,2):
                if e-s>=2: spans.append((x0+s,x0+e,y0+y))
        out+=struct.pack('<HHHHHH',x0,y0,x1,y1,foot,len(spans))+b''.join(struct.pack('<HHH',*s) for s in spans); m=np.zeros((H,W),bool); m[y0:y1,x0:x1]=on; show[m]=show[m]*.4+np.array([255,0,255])*.6; 
    open(f'{R}/assets/maps/{n}.covers','wb').write(out)
    t=np.zeros_like(art); t[mask==255]=(0,200,0); t[mask==128]=(220,120,0); t[mask==0]=(0,0,160); return cv2.addWeighted(cv2.convertScaleAbs(show,alpha=1.5),.75,t,.25,0)
if __name__=='__main__':
    for n in sys.argv[1:]: cv2.imwrite(f'/tmp/new1/{n}.jpg',cv2.resize(make(n),None,fx=.85,fy=.85),[1,88]); print(n,{e:os.path.getsize(f'{R}/assets/maps/{n}{e}')//1024 for e in ('.ground.jpg','.map.jpg','.glow.jpg','.walk.png','.covers')})
