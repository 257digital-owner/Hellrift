#!/usr/bin/env python3
"""The floor plans of the lobby and the ten maps: assets/maps/NAME.plan.png, white where there is floor.

    python3 plan.py

Read from the roads and places outlined on the paintings (`canvas.py`), with every place widened to a hall that a crowd
can fight in. The halls are those of `src/map_canvases.rs` and `src/map_canvas.rs`; `HALL` and `CIRCLE` are there as well.
"""
import os,re,cv2,numpy as np
R=os.path.join(os.path.dirname(os.path.abspath(__file__)),'../..'); k=lambda r:cv2.getStructuringElement(cv2.MORPH_ELLIPSE,(2*r+1,2*r+1))
# The least half width and height of a hall, and of the Guardian's circle, in dots of the painting.
HALL,RING=(88,60),(130,94)
# A gate stands in a recess of this half width and height beside the road, never on it.
NICHE=(74,50)
def niche(m,p,road):
    """Carves the recess of the gate at `p`, opening on the nearest of the road."""
    x,y=int(p[0]),int(p[1]); cv2.ellipse(m,(x,y),NICHE,0,0,360,1,-1)
    ys,xs=np.nonzero(road); i=((xs-x)**2+((ys-y)*1.2)**2).argmin()
    cv2.line(m,(x,y),(int(xs[i]),int(ys[i])),1,96)
def main():
    src=open(f'{R}/src/map_canvas.rs').read()+open(f'{R}/src/map_canvases.rs').read()
    for land,name,halls,gates in re.findall(r'land: (\d+),\s*walk: include_bytes!\("\.\./assets/maps/(\w+)\.\w+\.png"\).*?halls: &\[(.*?)\n        \],.*?gates: &\[(.*?)\],\n',src,re.S):
        w=cv2.imread(f'{R}/assets/maps/{name}.walk.png')[...,2]; w=cv2.resize(w,(2048,1152),interpolation=cv2.INTER_LINEAR); m=(w>127).astype(np.uint8)
        # Roads wide enough for a fight to pass along them.
        m=cv2.dilate(m,k(20 if land=='0' else 5))
        for role,x,y,a,b in re.findall(r'Role::(\w+), ([\d.]+), ([\d.]+), ([\d.]+), ([\d.]+)',halls):
            a,b=float(a),float(b)
            if role=='Arena': a,b=max(a,RING[0]),max(b,RING[1])
            elif land!='0': a,b=max(a,HALL[0]),max(b,HALL[1])
            cv2.ellipse(m,(int(float(x)),int(float(y))),(int(a),int(b)),0,0,360,1,-1)
        road=m.copy()
        for x,y in re.findall(r'([\d.]+), ([\d.]+)\)(?:,|$)',gates): niche(m,(float(x),float(y)),road)
        # Thin leaves of rock between two floors are no wall: they are opened, and small islands filled.
        m=cv2.morphologyEx(np.pad(m,80),cv2.MORPH_CLOSE,k(22))[80:-80,80:-80]
        n,lab,st,_=cv2.connectedComponentsWithStats(1-m)
        for i in range(1,n):
            if st[i,4]<9000: m[lab==i]=1
        m=cv2.morphologyEx(m,cv2.MORPH_OPEN,k(14)); n,lab,st,_=cv2.connectedComponentsWithStats(m)
        m=(lab==1+st[1:,4].argmax()).astype(np.uint8); e=22; m[:e]=0; m[-e:]=0; m[:,:e]=0; m[:,-e:]=0
        soft=cv2.GaussianBlur(m.astype(np.float32),(0,0),8); cv2.imwrite(f'{R}/assets/maps/{name}.plan.png',(cv2.resize(soft,(512,288),interpolation=cv2.INTER_AREA)*255).astype(np.uint8),[16,9]); print(land,name,round(float(m.mean()),3),n-1)
if __name__=='__main__': main()
