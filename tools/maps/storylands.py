#!/usr/bin/env python3
"""The five story lands, from their paintings: `python3 storylands.py PREVIEW SAND STORM MARROW LIBRARY MINE`.

Writes src/map_storylands.rs, the floor plans (assets/maps/story_*.plan.png, white where there is floor or water) and the
paintings as the game shows them. Everything below is in dots of a painting 1344 across, where it is painted.
Halls: S the start, F to fight in, H a shrine, V a chest, W a turn of the road, A the Guardian's circle."""
import cv2,numpy as np,os,sys
R=os.path.join(os.path.dirname(os.path.abspath(__file__)),'../..'); K=2048/1344; W,H=2048,1152
L=[
 dict(n='sand',zone='Sand',dot=7.5,wonders='Spires 905 120;Mound 240 400;Spires 330 260;Ribs 1130 340;Mound 740 100;Spires 560 690;Mound 1050 660',
  halls='S 420 515 66 40;F 235 450 80 50;F 258 310 74 45;F 415 210 72 40;F 625 170 78 38;F 860 190 92 48;F 1065 285 80 48;H 1110 440 86 50;V 995 595 95 58;F 650 625 90 56;A 675 355 135 78',
  roads='0-1 1-2 2-3 3-4 4-5 5-6 6-7 7-8 8-9 9-0 5-10 0-10',gates='330,590 880,440',lakes='545,232,42,18;385,372,46,24;972,365,50,26;810,530,58,30'),
 dict(n='storm',zone='Storm',dot=7.5,wonders='Spires 670 280;Tree 240 380;Tree 560 260;Spires 1180 640;Mound 1010 230;Tree 360 690;Spires 450 590',
  halls='S 290 625 85 48;F 505 535 76 46;F 330 415 76 44;H 205 320 66 42;F 510 322 76 42;F 680 428 86 44;F 790 550 78 42;F 955 512 82 44;V 1135 595 80 48;F 1105 400 72 42;F 880 285 95 52;A 1075 172 160 86;W 865 422 40 30',
  roads='0-1 1-2 2-3 2-4 4-5 5-6 6-7 5-12 12-7 7-8 7-9 9-10 10-11',gates='165,655 1240,100',lakes='640,610,70,34;820,488,38,16;985,408,44,22;660,270,72,36;395,300,30,16;500,440,46,24;960,640,64,30'),
 dict(n='marrow',zone='Marrow',dot=8.0,wonders='Ribs 740 110;Mound 540 110;Ribs 270 680;Ribs 1070 680;Tree 170 540;Tree 1170 540;Mound 1160 330;Tree 320 220',
  halls='S 672 690 58 34;F 330 630 76 44;F 230 502 76 44;H 250 345 70 42;F 365 262 76 40;F 1015 630 76 44;V 1125 500 80 46;F 1090 365 76 42;F 965 262 76 40;W 672 556 58 32;F 672 462 60 38;W 672 383 58 30;F 672 310 60 38;A 680 185 165 66',
  roads='0-9 9-10 10-11 11-12 12-13 9-1 1-2 2-10 11-3 3-4 4-12 2-3 9-5 5-6 6-10 11-7 7-8 8-12 6-7',gates='800,712 870,215',lakes='430,520,52,16;520,424,58,15;340,424,46,15;500,346,56,14;914,520,52,16;824,424,58,15;1004,424,46,15;844,346,56,14;480,640,50,22;864,640,50,22'),
 dict(n='library',zone='Library',dot=7.5,wonders='Spires 1230 280;Tree 200 520;Mound 730 650;Spires 300 420;Spires 1130 660;Tree 940 150;Mound 640 190',
  halls='S 1070 600 78 44;F 675 605 82 46;H 265 545 86 48;F 350 385 72 40;F 675 385 72 40;F 485 485 58 38;F 865 490 60 38;V 1020 385 82 44;F 700 235 80 40;F 870 185 88 36;F 1180 310 76 44;W 565 300 46 32;W 850 295 46 32;A 375 205 150 66',
  roads='0-6 6-1 1-5 5-2 5-3 5-4 4-6 6-7 7-10 4-12 12-7 12-9 11-4 11-8 8-12 3-11 11-13',gates='1205,650 545,160',lakes='515,392,34,18;675,492,64,28;850,392,40,22;705,308,30,12;1015,490,46,22;365,470,30,14;1010,265,46,20;470,625,60,26;870,620,56,26'),
 dict(n='mine',zone='Mine',dot=7.5,wonders='Shards 990 90;Shards 100 280;Shards 1230 200;Shards 390 560;Shards 260 190;Shards 1230 560;Shards 760 640;Shards 640 420',
  halls='S 470 520 88 46;F 672 370 96 50;F 450 300 56 36;F 300 225 66 38;F 585 200 66 38;F 300 400 88 42;H 150 320 70 40;F 790 262 80 40;F 945 465 62 38;F 1040 345 88 42;F 1175 235 70 42;V 1180 520 76 44;F 820 595 82 46;F 1010 655 80 40;W 430 160 40 28;A 915 150 135 64',
  roads='0-1 1-2 2-3 2-4 3-14 14-4 2-5 5-6 1-7 7-15 1-8 8-9 9-10 8-12 12-13 13-11 11-8',gates='330,590 1085,120',lakes='440,228,44,18;1010,562,48,26;600,455,36,18;800,470,40,24;905,372,44,18;640,280,36,16;200,470,40,18;1100,435,34,14'),
 dict(n='isle',zone='Isle',dot=8.0,wonders='Spires 700 90;Spires 500 110;Tree 130 330;Spires 1220 640',
  halls='S 160 612 75 48;F 368 562 82 52;F 573 632 84 54;F 780 590 82 52;F 1005 634 86 56;V 1207 537 72 46;F 1022 425 82 54;F 755 392 84 54;F 502 390 82 54;H 238 385 72 46;F 364 212 80 52;F 614 176 80 50;A 1010 174 122 82',
  roads='0-1 1-2 2-3 3-4 4-5 4-6 6-7 7-8 8-1 8-9 8-10 10-11 11-12 3-7',gates='118,520 1238,272',lakes='215,258,52,34;665,284,58,34;872,302,52,32;1184,402,46,32;655,498,58,42;888,500,48,34'),
dict(n='pines',zone='Heath',dot=7.5,wonders='Spires 1000 120;Tree 240 380;Mound 700 620;Tree 1400 300',
  halls="S 459 217 66 40;F 656 321 80 50;F 328 282 74 45;F 551 112 70 38;F 771 151 74 42;F 1050 164 80 46;F 866 374 80 42;H 997 486 86 50;V 472 630 90 50;F 755 499 80 48;A 571 525 135 78;F 287 558 78 46;W 560 360 40 30",
  roads='0-1 0-2 0-3 3-4 4-5 1-6 6-7 6-9 9-10 10-11 9-8 8-11 4-6 7-9 2-11',gates='45,310 500,700',lakes='120,330,50,24'),
 dict(n='saltwatch',zone='Coast',dot=7.5,wonders='Spires 620 60;Ribs 1100 120;Mound 430 520;Spires 1300 600',
  halls="S 466 262 66 40;F 499 210 72 42;F 226 197 72 42;H 141 361 66 40;F 413 374 80 48;F 751 328 74 44;F 905 420 80 46;W 951 515 40 30;F 1023 561 76 42;F 853 561 76 42;V 873 640 84 48;V 735 220 66 40;F 748 125 70 40;A 722 459 135 80",
  roads='0-1 1-2 2-3 0-4 4-3 0-5 5-11 11-12 5-6 6-7 7-8 7-9 9-10 8-10 0-13 13-9',gates='39,125 1000,660',lakes='300,520,40,18;960,600,46,22'),
 dict(n='drowned',zone='Grotto',dot=8.0,wonders='Ribs 300 60;Spires 1100 250;Mound 260 450;Ribs 1200 640',
  halls="S 581 187 66 40;F 420 125 80 46;F 440 236 74 44;F 239 249 74 44;F 722 302 80 46;F 650 420 84 50;F 197 387 80 46;F 164 420 80 46;H 446 499 80 46;V 984 512 84 46;F 951 374 74 44;F 931 282 74 44;F 833 453 80 46;A 794 538 140 88",
  roads='0-1 0-2 2-3 2-4 4-5 4-11 11-10 10-9 5-6 6-7 7-8 5-8 8-12 12-13 9-10 10-12',gates='581,20 760,600',lakes='150,520,46,22;350,470,40,18'),
]
D=lambda s,t=float,q=',':[[t(v) for v in p.split(q)] for p in s.split(';')]
ROLE=dict(S='Start',F='Fight',H='Shrine',V='Vault',W='Way',A='Arena'); k=lambda r:cv2.getStructuringElement(cv2.MORPH_ELLIPSE,(2*r+1,2*r+1)); out=[]; pv=[]
for i,(q,f) in enumerate(zip(L,sys.argv[2:])):
    hs=[(p.split()[0],*[float(v)*K for v in p.split()[1:]]) for p in q['halls'].split(';')]; rd=[tuple(int(v) for v in p.split('-')) for p in q['roads'].split()]; gt=[[float(v)*K for v in p.split(',')] for p in q['gates'].split()]; lk=[[v*K for v in p] for p in D(q['lakes'])]
    m=np.zeros((H,W),np.uint8); I=lambda *v:tuple(int(x) for x in v)
    for r,x,y,a,b in hs:
        if r=='A': a,b=max(a,130),max(b,94)
        elif r not in 'SW': a,b=max(a,88),max(b,60)
        cv2.ellipse(m,I(x,y),I(a,b),0,0,360,1,-1)
    for a,b in rd: cv2.line(m,I(*hs[a][1:3]),I(*hs[b][1:3]),1,84)
    road=m.copy(); near=lambda x,y:(lambda ys,xs:(lambda j:I(xs[j],ys[j]))(((xs-x)**2+((ys-y)*1.2)**2).argmin()))(*np.nonzero(road))
    for x,y,a,b in lk: cv2.ellipse(m,I(x,y),I(a+12,b+12),0,0,360,1,-1); cv2.line(m,I(x,y),near(x,y),1,int(2*b))
    for x,y in gt: cv2.ellipse(m,I(x,y),(74,50),0,0,360,1,-1); cv2.line(m,I(x,y),near(x,y),1,96)
    m=cv2.morphologyEx(np.pad(m,80),cv2.MORPH_CLOSE,k(18))[80:-80,80:-80]; n,l,st,_=cv2.connectedComponentsWithStats(1-m)
    for j in range(1,n):
        if st[j,4]<7000: m[l==j]=1
    m=cv2.morphologyEx(m,cv2.MORPH_OPEN,k(14)); n,l,st,_=cv2.connectedComponentsWithStats(m); m=(l==1+st[1:,4].argmax()).astype(np.uint8); m[:22]=0; m[-22:]=0; m[:,:22]=0; m[:,-22:]=0
    soft=cv2.GaussianBlur(m.astype(np.float32),(0,0),8); cv2.imwrite(f"{R}/assets/maps/story_{q['n']}.plan.png",(cv2.resize(soft,(512,288),interpolation=cv2.INTER_AREA)*255).astype(np.uint8),[16,9])
    a=cv2.imread(f) if f!='-' else cv2.imread(f"{R}/assets/maps/story_{q['n']}.jpg")      # `-`: the painting stays as it is
    if f!='-': cv2.imwrite(f"{R}/assets/maps/story_{q['n']}.jpg",cv2.resize(a,(1536,864),interpolation=cv2.INTER_CUBIC),[1,84])
    z=q['zone']; g=lambda v:f'{v:.1f}'; ar=next(h for h in hs if h[0]=='A'); w=[p.split() for p in q['wonders'].split(';')]
    out.append(f"""    Canvas {{
        land: {12+i},
        walk: include_bytes!("../assets/maps/story_{q['n']}.plan.png"),
        size: (2048.0, 1152.0),
        dot: {q['dot']},
        halls: &[
"""+''.join(f"            (Role::{ROLE[r]}, {g(x)}, {g(y)}, {g(a_)}, {g(b)}, Zone::{z}),\n" for r,x,y,a_,b in hs)+f"""        ],
        roads: &[{', '.join(f'({a_}, {b})' for a_,b in rd)}],
        gates: &[(Door::Home, {g(gt[0][0])}, {g(gt[0][1])}), (Door::Home, {g(gt[1][0])}, {g(gt[1][1])})],
        wonders: &[{', '.join(f'(Wonder::{v[0]}, {g(float(v[1])*K)}, {g(float(v[2])*K)})' for v in w)}],
        start: None,
        circle: ({g(ar[1])}, {g(ar[2])}),
        folk: None,
        fires: &[],
    }},
""")
    q['lk']=lk; v=cv2.resize(a,(W,H)).astype(np.float32); t=np.zeros(v.shape,np.uint8); t[m>0]=(150,150,150)
    for x,y,a_,b in lk: cv2.ellipse(t,I(x,y),I(a_,b),0,0,360,(255,140,0),-1)
    for a_,b in rd: cv2.line(t,I(*hs[a_][1:3]),I(*hs[b][1:3]),(80,255,80),6)
    for j,h in enumerate(hs): cv2.putText(t,f'{j}{h[0]}',I(h[1]-20,h[2]+10),0,1.4,(255,255,255),4)
    for x,y in gt: cv2.circle(t,I(x,y),24,(255,0,255),-1)
    pv.append(cv2.resize((v*.5+t*.5).astype(np.uint8),(1000,562)))
open(f'{R}/src/map_storylands.rs','w').write('''//! The five lands of the tale, and the secret isle. Written by `tools/maps/storylands.py` from the outlines there. Change those, not this.

use super::*;

pub static STORYLANDS: [Canvas; 9] = [
'''+''.join(out)+'''];

/// What lies open between their halls, moving sand, sea, tar, flood and pits: the middle and half the width and height of
/// each, in dots.
pub static HOLLOWS: [&[(f32, f32, f32, f32)]; 9] = [
'''+''.join('    &['+', '.join('('+', '.join(f'{v:.1f}' for v in p)+')' for p in q['lk'])+'],\n' for q in L)+'''];
''')
pv.append(pv[0]*0); cv2.imwrite(sys.argv[1],np.vstack([np.hstack(pv[i:i+2]) for i in range(0,len(pv)-1,2)]),[1,85])
