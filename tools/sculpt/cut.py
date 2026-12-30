# Cuts the three figures of a sheet out of its dark background.
import cv2,numpy as np,sys
B={ # figure boxes at 1920 wide: front, side, back
'duce':[(8,60,532,1100),(1035,60,1405,1100),(540,60,1035,1100)],
'maera':[(45,22,650,1072),(612,22,1192,1072),(1262,22,1882,1072)],
'gate_companions':[(20,30,740,1030),(740,30,1210,1030),(1215,30,1910,1030)],
'gate_oblivion':[(35,60,800,1015),(800,60,1165,1015),(1185,60,1880,1015)],
'oblivion1':[(85,35,740,1050),(755,45,1245,1050),(1220,30,1890,1050)],
'oblivion3':[(50,20,690,1055),(720,25,1275,1055),(1310,25,1910,1055)],
'oblivion4':[(15,55,735,1030),(735,55,1235,1030),(1300,55,1860,1030)],
'oblivion5':[(45,60,755,1030),(805,40,1225,1030),(1270,65,1915,1030)],
'gorath':[(30,10,780,1055),(775,20,1282,1055),(1285,30,1895,1055)],
'sythra':[(0,65,668,1025),(668,65,1285,1025),(1290,70,1920,1025)],
'widow':[(10,5,690,895),(695,5,1340,895),(1340,10,1890,895)],
'usurper':[(0,15,660,900),(650,25,1320,900),(1300,30,1900,900)],
'toll':[(0,0,715,1070),(690,20,1345,1075),(1290,20,1885,1075)],
'saint':[(0,0,715,1075),(730,0,1240,1075),(1270,0,1890,1075)],
'wax':[(0,0,715,1075),(740,0,1240,1075),(1280,0,1880,1075)],
'husk':[(0,60,790,1020),(750,60,1200,1020),(1150,60,1920,1020)],
'reflect':[(0,0,705,1070),(695,0,1300,1070),(1290,0,1890,1070)],
'jailer':[(0,0,750,1070),(715,0,1195,1070),(1225,0,1915,1070)],
'oracle':[(0,0,690,1075),(710,0,1310,1075),(1290,0,1890,1075)],
'herald':[(0,0,695,895),(700,0,1400,895),(1390,0,1885,895)],
'stalker':[(10,30,675,875),(678,30,1300,875),(1295,45,1915,870)],
'druid':[(50,150,715,1165),(765,215,1220,1175),(1220,155,1835,1160)],
'sorceress':[(60,190,680,1185),(735,235,1300,1175),(1280,200,1830,1180)],
'paladin':[(15,225,690,1195),(690,265,1235,1195),(1225,240,1815,1190)],
'hexer':[(85,110,645,1015),(725,195,1275,1015),(1275,140,1815,1015)],
'huntress':[(90,75,680,1200),(770,250,1195,1195),(1255,135,1810,1195)],
'assassin':[(185,205,800,1225),(810,220,1190,1215),(1160,205,1725,1215)],
'riftbrute':[(5,240,755,1135),(685,265,1180,1140),(1200,255,1895,1135)],
'hag':[(205,215,745,1185),(770,265,1225,1175),(1215,225,1735,1175)],
'maw':[(25,265,680,965),(690,250,1225,955),(1255,255,1885,955)],
'valkyrie':[(40,75,700,1180),(700,195,1300,1175),(1215,115,1890,1180)],
'vharghul':[(15,255,785,925),(785,250,1212,925),(1170,255,1880,925)],
'broodmother':[(0,262,702,850),(702,262,1262,850),(1222,262,1919,850)],
'furnace':[(60,30,850,935),(790,30,1135,935),(1145,30,1860,935)],
'chain':[(30,190,775,885),(775,190,1160,885),(1155,190,1890,885)],
'priest':[(155,190,810,1010),(840,190,1100,1010),(1125,190,1760,1010)],
'malachor':[(20,145,820,935),(850,145,1240,935),(1130,145,1900,935)],
'vesskar':[(15,195,725,885),(610,220,1185,885),(1195,215,1910,892)],
'azhgorath':[(0,235,632,838),(440,235,1325,842),(1265,255,1919,900)],
'executioner':[(0,5,655,905),(655,5,1265,905),(1270,30,1910,905)],
'acolyte':[(30,20,645,895),(695,35,1320,870),(1290,35,1870,895)],
'revenant':[(75,35,620,1062),(755,10,1265,1062),(1305,5,1830,1055)]}
def cut(n):
    im=cv2.imread(f'/tmp/art/{n}.png'); k=im.shape[1]/1920
    out=[]
    lab=cv2.cvtColor(im,cv2.COLOR_BGR2LAB).astype(np.float32)
    for v,(x0,y0,x1,y1) in enumerate(B[n]):
        a=[int(t*k) for t in (x0,y0,x1,y1)]; c=im[a[1]:a[3],a[0]:a[2]]; f=c.astype(np.float32); h,w=c.shape[:2]
        g=cv2.cvtColor(c,cv2.COLOR_BGR2GRAY).astype(np.float32)
        # detail: figures are textured, the background is smooth
        hp=np.abs(g-cv2.GaussianBlur(g,(0,0),3)); tex=cv2.GaussianBlur(hp,(0,0),2.5)
        mx=f.max(2)
        gc=np.full((h,w),cv2.GC_PR_BGD,np.uint8)
        gc[(mx>52)|(tex>4.0)]=cv2.GC_PR_FGD; gc[(mx>85)&(tex>3)]=cv2.GC_FGD
        gc[(tex<.9)&(mx<34)]=cv2.GC_BGD
        gc[:3]=gc[-3:]=0; gc[:,:3]=0; gc[:,-3:]=0
        feat=np.dstack([np.clip(np.sqrt(mx/255)*330,0,255),np.clip(tex*18,0,255),np.clip((f[...,2]-f[...,0])*2+128,0,255)]).astype(np.uint8)
        b=np.zeros((1,65));fg=np.zeros((1,65)); cv2.grabCut(feat,gc,None,b,fg,4,cv2.GC_INIT_WITH_MASK)
        m=((gc==1)|(gc==3)).astype(np.uint8); m=cv2.morphologyEx(m,cv2.MORPH_CLOSE,np.ones((5,5)))
        nn,lb,st,_=cv2.connectedComponentsWithStats(m); m=np.isin(lb,[i for i in range(1,nn) if st[i,4]>.004*st[1:,4].max()+60]).astype(np.uint8)
        inv,ls,s2,_=cv2.connectedComponentsWithStats(1-m); 
        for i in range(1,inv):
            if s2[i,4]<500*k*k: m[ls==i]=1
        out.append((c,m))
    return out
def flat(n,holes=130):
    """The same for a sheet on one even colour: whatever is not that colour is the figure, so the gaps
    between horns, chains and torn cloth stay open. Writes what `sculpt.views` reads."""
    im=cv2.imread(f'/tmp/art/{n}.png'); f=im.astype(np.float32); H,W=im.shape[:2]
    M=np.zeros((3,H,W),np.uint8)
    # The page itself, darker towards the feet: its middle value, row by row, away from the figures.
    edge=np.concatenate([f[:,:14],f[:,-14:]],1); page=cv2.GaussianBlur(np.median(edge,1)[:,None],(1,0),1,sigmaY=25)
    away=np.abs(f-page).max(2); g=f.mean(2); fine=cv2.GaussianBlur(np.abs(g-cv2.GaussianBlur(g,(0,0),1.6)),(0,0),1.3)
    m=((cv2.GaussianBlur(away,(0,0),.7)>13)|(fine>2.1)).astype(np.uint8)
    m=cv2.morphologyEx(m,cv2.MORPH_CLOSE,np.ones((3,3),np.uint8))
    inv,ls,s2,_=cv2.connectedComponentsWithStats(1-m)
    small=np.isin(ls,[i for i in range(1,inv) if s2[i,4]<holes]); m[small]=1
    m=cv2.morphologyEx(m,cv2.MORPH_OPEN,np.ones((3,3),np.uint8))
    for v,(x0,y0,x1,y1) in enumerate(B[n]):
        c=np.zeros_like(m); c[y0:y1,x0:x1]=m[y0:y1,x0:x1]
        nn,lb,st,_=cv2.connectedComponentsWithStats(c)
        M[v]=np.isin(lb,[i for i in range(1,nn) if st[i,4]>.003*st[1:,4].max()])
    np.savez(f'/tmp/art/{n}.npz',im=im,m=M); return im,M
if __name__=='__main__':
    for n in sys.argv[1:] or B:
        t=[]
        for c,m in cut(n):
            q=np.where(m[...,None]>0,np.clip(c.astype(float)*1.5+12,0,255),(200,60,200)).astype(np.uint8); s=560/q.shape[0]; t.append(cv2.resize(q,None,fx=s,fy=s,interpolation=cv2.INTER_AREA))
        cv2.imwrite(f'/tmp/art/cut_{n}.jpg',np.hstack(t),[1,85])
