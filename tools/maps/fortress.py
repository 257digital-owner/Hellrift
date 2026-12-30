#!/usr/bin/env python3
"""The last map of the Oblivion Gate, from its painting: `python3 fortress.py PAINTING PREVIEW`.

Writes assets/maps/oblivion_fortress.plan.png, white where there is floor or lava, and oblivion_fortress.jpg, the painting
without its signs, for the way in and the chart. Gallery, bridge, undercroft and circle lie where they are painted, so a
place on the chart is the place one stands. The lava is made of the lakes in `src/map_fortress.rs`, which lie on the floor."""
import re,sys,os,cv2,numpy as np
R=os.path.join(os.path.dirname(os.path.abspath(__file__)),'../..'); W,H=2048,1152
src=open(f'{R}/src/map_fortress.rs').read()
body=lambda n: re.search(n+r': &\[(.*?)\],\n(?:        \w+:|\};)',src,re.S).group(1)
halls=[(r,*map(float,v)) for r,*v in re.findall(r'Role::(\w+), ([\d.]+), ([\d.]+), ([\d.]+), ([\d.]+)',body('halls'))]
roads=[tuple(map(int,p)) for p in re.findall(r'\((\d+), (\d+)\)',body('roads'))]
gates=[tuple(map(float,p)) for p in re.findall(r', ([\d.]+), ([\d.]+)\)',body('gates'))]
lakes=[tuple(map(float,p)) for p in re.findall(r'\(([\d.]+), ([\d.]+), ([\d.]+), ([\d.]+)\)',src[src.index('LAKES'):])]
m=np.zeros((H,W),np.uint8)
for r,x,y,a,b in halls:
    if r=='Arena': a,b=max(a,130),max(b,94)
    elif r not in('Start','Way'): a,b=max(a,88),max(b,60)
    cv2.ellipse(m,(int(x),int(y)),(int(a),int(b)),0,0,360,1,-1)
for i,j in roads: cv2.line(m,tuple(int(v) for v in halls[i][1:3]),tuple(int(v) for v in halls[j][1:3]),1,88)
for x,y,a,b in lakes: cv2.ellipse(m,(int(x),int(y)),(int(a+14),int(b+14)),0,0,360,1,-1)
road=m.copy()
for x,y in gates:
    cv2.ellipse(m,(int(x),int(y)),(74,50),0,0,360,1,-1); ys,xs=np.nonzero(road); i=((xs-x)**2+((ys-y)*1.2)**2).argmin(); cv2.line(m,(int(x),int(y)),(int(xs[i]),int(ys[i])),1,96)
k=lambda r:cv2.getStructuringElement(cv2.MORPH_ELLIPSE,(2*r+1,2*r+1))
m=cv2.morphologyEx(np.pad(m,80),cv2.MORPH_CLOSE,k(26))[80:-80,80:-80]; n,l,st,_=cv2.connectedComponentsWithStats(1-m)
for i in range(1,n):
    if st[i,4]<9000: m[l==i]=1
m=cv2.morphologyEx(m,cv2.MORPH_OPEN,k(14)); n,l,st,_=cv2.connectedComponentsWithStats(m); m=(l==1+st[1:,4].argmax()).astype(np.uint8); m[:22]=0; m[-22:]=0; m[:,:22]=0; m[:,-22:]=0
soft=cv2.GaussianBlur(m.astype(np.float32),(0,0),8); cv2.imwrite(f'{R}/assets/maps/oblivion_fortress.plan.png',(cv2.resize(soft,(512,288),interpolation=cv2.INTER_AREA)*255).astype(np.uint8),[16,9])
a=cv2.imread(sys.argv[1]); s=a.shape[1]/1344
hole=np.zeros(a.shape[:2],np.uint8)
for x0,y0,x1,y1 in [(362,184,484,216),(632,220,734,250),(676,318,787,356),(906,144,1032,184),(934,272,1146,316),(243,470,381,516),(376,486,402,502),(654,320,680,354)]: cv2.rectangle(hole,(int(x0*s),int(y0*s)),(int(x1*s),int(y1*s)),255,-1)
c=cv2.inpaint(a,hole,7,cv2.INPAINT_TELEA); g=np.random.default_rng(2).normal(0,5,a.shape[:2]).astype(np.float32); w=cv2.GaussianBlur(hole,(0,0),3)[...,None]/255.; c=np.clip(c+cv2.GaussianBlur(g,(0,0),1)[...,None]*2.2*w,0,255).astype(np.uint8)
big=cv2.resize(c,(1536,864),interpolation=cv2.INTER_CUBIC); cv2.imwrite(f'{R}/assets/maps/oblivion_fortress.jpg',big,[1,86])
v=cv2.resize(c,(W,H)).astype(np.float32); t=np.zeros(v.shape,np.uint8); t[m>0]=(150,150,150)
for x,y,a_,b_ in lakes: cv2.ellipse(t,(int(x),int(y)),(int(a_),int(b_)),0,0,360,(0,90,255),-1)
for i,j in roads: cv2.line(t,tuple(int(q) for q in halls[i][1:3]),tuple(int(q) for q in halls[j][1:3]),(80,255,80),6)
for n,(r,x,y,a_,b_) in enumerate(halls): cv2.ellipse(t,(int(x),int(y)),(int(a_),int(b_)),0,0,360,(255,255,0),4); cv2.putText(t,f'{n}{r[0]}',(int(x)-20,int(y)+10),0,1.1,(255,255,255),3)
for x,y in gates: cv2.circle(t,(int(x),int(y)),22,(255,0,255),-1)
cv2.imwrite(sys.argv[2],cv2.resize(np.hstack([v*.45+t*.55]).astype(np.uint8),(1536,864)))
