"""The heroes' heads for the corner of the screen, taken from the solid figures themselves."""
import sys; sys.path.insert(0,'/home/claude/gh/hellrift-hd/tools/sculpt'); sys.dont_write_bytecode=True
import cv2,numpy as np,types
look=types.ModuleType('look'); look.__file__='/home/claude/gh/hellrift-hd/tools/sculpt/look.py'; exec(open(look.__file__).read().replace('st,ct=.5646,.8253','st,ct=.1392,.9903'),look.__dict__)
G='/home/claude/gh/hellrift-hd'; N=sys.argv[1:]; r=[]
for n in N:
    w=look.load(f'{G}/proto3d/models/hd/{n}.glb') ; h=w[8].index('head'); c=w[9][h]+np.array([0,.10,.03]); K=430; S=3; an=np.radians(-14)
    X=c[0]*np.cos(an)+c[2]*np.sin(an); Y=c[1]-(-c[0]*np.sin(an)+c[2]*np.cos(an))*.1405
    i=look.game(w,an,W=160*S,H=160*S,k=K*S,low=(82-Y*K)*S,mid=(80-X*K)*S,L=(1.0,.96,.96),D=(-.30,.45,.84),page=(20,14,16)); r.append(cv2.resize(i,(160,160),interpolation=cv2.INTER_AREA))
r+=[r[0]*0]*(-len(r)%6); cv2.imwrite('/home/claude/gh/hellrift-hd/assets/sprites/portraits.jpg',np.vstack([np.hstack(r[i:i+6]) for i in range(0,len(r),6)]),[1,92])
