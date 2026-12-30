"""Real heads for finished figures. A painting gives a face, but a surface pulled straight out of it is flat:
no nose from the side, no sockets for the eyes. Here a sculpted head (`form`) is laid over the painted face by its
marks (corners of the eyes, tip of the nose, mouth, chin), takes its paint from the painting itself, and goes into
the finished GLB in place of the flat one, looking ahead. `python3 visage.py NAME IN.glb OUT.glb [small|fine]`"""
import sys,json,struct,os
import numpy as np,cv2
from scipy.optimize import least_squares
from scipy.interpolate import RBFInterpolator,CubicSpline
from scipy.spatial import cKDTree
import specs,look
from sculpt import raster

# Rows from the throat to the crown: height in front, beside and behind; half the width; how far forward and back.
ROWS=np.array([
 [.03,.13,.16,.165,.05,-.20],[-.005,.115,.15,.215,.20,-.25],[.0,.125,.17,.25,.315,-.30],[.05,.165,.21,.272,.355,-.34],[.12,.21,.26,.285,.352,-.375],
 [.19,.265,.31,.295,.352,-.405],[.33,.37,.40,.314,.352,-.44],[.42,.45,.47,.325,.350,-.465],[.51,.53,.55,.330,.350,-.475],[.59,.60,.62,.332,.372,-.475],
 [.70,.71,.71,.330,.372,-.460],[.81,.81,.81,.305,.325,-.42],[.90,.90,.89,.245,.245,-.335],[.965,.96,.95,.160,.145,-.22],[.992,.99,.985,.085,.065,-.125],[1.0,1.0,1.0,.0,-.03,-.03]])
KN=np.linspace(0,1,len(ROWS)); SP=CubicSpline(KN,ROWS)
G=lambda x,y,cx,cy,sx,sy: np.exp(-.5*((x-cx)/sx)**2-.5*((y-cy)/sy)**2)
def form(th,v,k):
    """The head at the angle `th` from straight ahead (towards the picture's right) and the row `v`. `k`: brow, jaw, nose, lips, beard."""
    r=SP(v); s,c=np.sin(th),np.cos(th); side=np.abs(s); f=c>0
    w=r[...,3]*(1+(k.get('jaw',1)-1)*np.exp(-((v-.22)/.13)**2)); y=np.where(f,r[...,1]+(r[...,0]-r[...,1])*np.abs(c)**1.5,r[...,1]+(r[...,2]-r[...,1])*np.abs(c)**1.5)
    x=w*np.sign(s)*side**.90; mid=-.03; z=np.where(f,mid+(r[...,4]-mid)*np.abs(c)**.82,mid+(r[...,5]-mid)*np.abs(c)**.92)
    a=np.abs(x); on=np.clip((c-.12)/.3,0,1); on=on*on*(3-2*on); n=k.get('nose',1)
    ry=np.interp(y,[.325,.345,.372,.44,.53,.575],[0,.075,.138,.090,.034,0]); wd=np.interp(y,[.33,.372,.44,.53],[.036,.034,.026,.021]); d=n*ry*np.exp(-.5*(x/(wd*k.get('broad',1)))**2)
    d+=n*.040*G(a,y,.047*k.get('broad',1),.352,.020*k.get('broad',1),.018)-.016*G(a,y,.088,.36,.022,.03)
    d-=.044*G(a,y,.140,.520,.066,.030); d+=.032*G(a,y,.150,.511,.044,.022)
    d+=k.get('brow',1)*(.022*G(a,y,.13,.572,.085,.018)+.012*G(x,y,0,.575,.05,.022))
    d+=.022*G(a,y,.205,.43,.055,.045)-.012*G(a,y,.20,.27,.05,.06)
    d+=.030*G(x,y,0,.20,.095,.075)+k.get('lips',1)*(.015*G(x,y,0,.213,.058,.011)+.018*G(x,y,0,.170,.052,.013))-.014*G(x,y,0,.191,.088,.006)-.012*G(a,y,.110,.192,.014,.014)-.014*G(x,y,0,.128,.06,.014)
    d+=k.get('chin',1)*.030*G(x,y,0,.065,.065,.040)+k.get('beard',0)*(.045*G(x,y,0,.03,.13,.07)+.02*G(a,y,.2,.13,.09,.09))
    q=k.get('skull',0)
    if q:                   # no flesh: deep sockets, a hole for a nose, hollow cheeks and temples, teeth that stand out
        d=d+q*(-.085*G(a,y,.152,.515,.062,.050)-.030*G(a,y,.150,.500,.030,.026)+.030*G(a,y,.150,.592,.085,.020)-.070*G(x,y,0,.385,.036,.048)+.020*G(a,y,.058,.40,.018,.05)+.034*G(a,y,.225,.415,.060,.026)-.085*G(a,y,.235,.255,.050,.085)-.035*G(a,y,.285,.62,.045,.08)+.034*G(x,y,0,.215,.120,.055)-.016*G(x,y,0,.198,.110,.008)+.020*G(x,y,0,.05,.085,.040))
    z=z+d*on; b=k.get('beard',0); y=y-b*.05*G(x,y,0,.0,.12,.06)*on
    ear=G(z,y,-.045,.475,.036,.085)*(side>.8)*k.get('ears',1); x=x+np.sign(x)*(.052*ear-.018*G(z,y,-.02,.47,.018,.045)*(side>.8)*k.get('ears',1)); z=z-.03*ear
    return np.stack([x,y,z],-1)
MARKS=dict(ail=(.222,.512),aii=(.078,.507),aic=(.150,.511),tip=(0,.372),base=(0,.335),wing=(.072,.352),mouth=(.112,.191),lips=(0,.191),chin=(0,.0),brow=(.125,.578),mid=(0,.560),ear=(0,0),lobe=(0,0))
TH=np.linspace(-1.35,1.35,181); VV=np.linspace(.03,.97,240)
MARKS.update(hole=(0,.335),cheek=(.268,.42))
def spots(k,names):
    g=form(TH[None]*np.ones((240,1)),VV[:,None]*np.ones((1,181)),k).reshape(-1,3); g=g[g[:,2]>-.02]; t=cKDTree(g[:,:2]); out=[]
    for q in names:
        side=-1 if q[-1]=='L' else 1 if q[-1]=='R' else 0; b=q.rstrip('LR')
        if b=='ear': out.append((side*.365,.575,-.05))
        elif b=='lobe': out.append((side*.34,.36,-.03))
        elif b=='cheek': out.append((side*.300,.42,.08))
        elif b=='jaw': out.append((side*.285,.20,.02))
        else: x,y=MARKS[b]; p=g[t.query((side*x,y))[1]]; out.append((side*x,y,p[2]))
    return np.array(out)
def turned(y,p,r):
    cy,sy,cp,sp,cr,sr=np.cos(y),np.sin(y),np.cos(p),np.sin(p),np.cos(r),np.sin(r)
    return np.array([[cr,-sr,0],[sr,cr,0],[0,0,1]])@np.array([[1,0,0],[0,cp,-sp],[0,sp,cp]])@np.array([[cy,0,sy],[0,1,0],[-sy,0,cy]])   # yaw towards the right, then the chin down

# Marks in each painting, in its own pixels. L is the painting's left. `full`: a bare head, to be made whole; otherwise
# only the face, inside a hood or helm. `ahead`: where it is to look, in degrees to the side and up.
def worn(P,lab,on,near,size):
    c=[l for l in np.nonzero(size>60)[0] if near[l]<np.where(size>60,near,9).min()+.03]; return max(c,key=lambda l:np.percentile(P[on&(lab==l)][:,2],90))
def under(P,lab,on,near,size):
    """The face under a cap with a visor: of the pieces near it, the one that reaches lowest."""
    c=[l for l in np.nonzero(size>60)[0] if near[l]<np.where(size>60,near,9).min()+.06]; return min(c,key=lambda l:np.percentile(P[on&(lab==l)][:,1],3))
FACES={
 'duce':dict(full=1,uneven=1,hat=worn,shrink=0,hair=1,deep=1.16,rich=1.02,crisp=.25,S=(352,512),mesh=((45,42),(73,68)),locks=1,side=.42,ahead=(0,3),k=dict(beard=.6,brow=.95,jaw=1.12,nose=.80,broad=1.45,lips=1.15,ears=.6),close=dict(ailL=(1610,442),aiiL=(1657,445),aiiR=(1730,445),ailR=(1787,442),tip=(1698,512),base=(1698,530),wingL=(1655,517),wingR=(1739,517),mouthL=(1648,583),mouthR=(1749,583),lips=(1698,580),chin=(1699,686),browL=(1627,405),browR=(1770,405),mid=(1698,424))),
 'skelezar':dict(full=1,hat=worn,shrink=.30,back=.50,nape=.45,wear=(0,.014,.004),dome=(98,122,142),ahead=(0,4),eyes=0,k=dict(skull=1,brow=.6,nose=0,lips=0,ears=0,jaw=.98),close=dict(aicL=(1078,320),aicR=(1175,320),hole=(1126,384),mid=(1126,304),lips=(1126,432),chin=(1126,504),cheekL=(1030,345),cheekR=(1224,345))),
 'bloq':dict(full=1,hat=worn,shrink=0,back=.84,nape=.42,dome=(140,172,190),ahead=(0,4),eyes=0,k=dict(skull=1,brow=.6,nose=0,lips=0,ears=0,jaw=1.0),close=dict(aicL=(1072,304),aicR=(1180,304),hole=(1126,380),mid=(1126,288),lips=(1126,428),chin=(1126,508),cheekL=(1018,330),cheekR=(1234,330))),
 'nathan':dict(full=1,hat=worn,shrink=0,hair=1,ahead=(0,4),k=dict(beard=.85,brow=1.3,jaw=1.05,lips=.6,ears=.6),close=dict(ailL=(1052,290),aiiL=(1101,293),aiiR=(1147,293),ailR=(1197,288),tip=(1124,338),base=(1124,353),wingL=(1098,345),wingR=(1151,345),mouthL=(1096,392),mouthR=(1158,392),lips=(1127,393),browL=(1070,264),browR=(1178,262),mid=(1124,282))),
 'orc':dict(full=1,hat=under,shrink=.45,back=.80,deep=1.52,below=232,dome=(56,82,80),tint=(1.,1.05,.88),fits=(1.15,1.08,1.10),wear=(0,-.012,.010),ahead=(0,5),k=dict(ears=0,beard=.12,brow=1.45,jaw=1.14,nose=1.05,lips=.35),close=dict(ailL=(1048,283),aiiL=(1102,289),aiiR=(1170,290),ailR=(1226,283),tip=(1135,326),base=(1135,352),wingL=(1092,341),wingR=(1178,341),mouthL=(1078,405),mouthR=(1192,405),lips=(1135,404),chin=(1135,492),browL=(1074,262),browR=(1196,262),mid=(1135,276))),
 'odin':dict(full=1,uneven=1,back=.92,hat=worn,shrink=0,hair=1,ahead=(0,4),k=dict(beard=.8,brow=1.3,jaw=1.08,lips=.6,ears=.6),close=dict(ailL=(1054,318),aiiL=(1099,322),aiiR=(1152,324),ailR=(1204,320),tip=(1128,370),base=(1127,387),wingL=(1100,380),wingR=(1155,380),mouthL=(1084,428),lips=(1128,428),browL=(1072,292),mid=(1126,312))),
 'daom':dict(full=1,uneven=1,hat=worn,shrink=.35,back=.45,nape=.3,ahead=(0,3),eyes=0,k=dict(ears=0,brow=.45,jaw=.93,nose=.85,lips=1.1,chin=.85),close=dict(ailL=(1055,295),aiiL=(1100,296),aiiR=(1144,295),ailR=(1191,293),tip=(1119,346),base=(1119,357),wingL=(1101,352),wingR=(1138,352),mouthL=(1090,389),mouthR=(1152,391),lips=(1120,390),chin=(1120,440),mid=(1121,288),browL=(1078,270),browR=(1168,270))),
 'dea':dict(full=1,near=(.30,.62),paint=lambda *q:old_smile(*q),ahead=(4,4),hat=lambda P,lab,on,near,size:int(np.argmin(np.where(size>60,near,9))),k=dict(beard=.55,brow=1.0,jaw=1.08,lips=.7),at=dict(ailL=(458.2,214.2),aiiL=(476.0,213.2),aiiR=(491.2,213.0),tip=(492.0,236.0),base=(487.0,242.5),wingL=(477.5,241.5),mouthL=(457.0,251.8),mouthR=(493.0,251.0),lips=(479.0,254.0),chin=(471.5,289.5),browL=(465.8,206.8),lobeL=(412.0,240.0),mid=(485.0,211.2))),
 'ravager':dict(full=1,ahead=(8,2),k=dict(beard=.75,brow=1.35,jaw=1.08),hair=1,at=dict(ailL=(365,257),aiiL=(389,262),aiiR=(401,262),ailR=(407.5,260),tip=(401,279),base=(396,284),wingL=(386,280),mouthL=(376,293.5),mouthR=(398,289),lips=(391,291),chin=(390,309),browL=(375,254),earL=(337,243),lobeL=(343,268),mid=(397,257))),
 'sunfist':dict(full=1,ahead=(-6,2),k=dict(beard=.35,brow=1.1,jaw=1.06),at=dict(ailL=(360.5,213),aiiL=(372,215),aiiR=(390,213),ailR=(410,213),tip=(377,231),base=(380,236.5),wingR=(391,232),wingL=(371.5,233),mouthL=(366.5,248),mouthR=(398,248.5),lips=(380,248.5),chin=(381,269),earR=(438,204),lobeR=(433,234),browR=(400,205),mid=(381,208))),
 'sorceress':dict(full=1,ahead=(0,0),k=dict(brow=.45,jaw=.93,nose=.82,lips=1.2,chin=.8),hair=1,at=dict(ailL=(331,284),aiiL=(352,288),aiiR=(369,288),ailR=(389,283),tip=(361,304),base=(361,308),wingL=(353,305),wingR=(367.5,305),mouthL=(348,316),mouthR=(371.5,316),lips=(361,316.5),chin=(361,335),lobeL=(325,299),lobeR=(394,300),browL=(341,276),browR=(380,276),mid=(361,280))),
 'huntress':dict(full=1,ahead=(0,0),k=dict(brow=.55,jaw=.97,nose=.86,lips=1.15,chin=.9),hair=1,at=dict(ailL=(377,369),aiiL=(397,373),aiiR=(409,373),ailR=(429.5,368),tip=(404,385.5),base=(404,393),wingL=(396,391),wingR=(411.5,391),mouthL=(391,402),mouthR=(415.5,402),lips=(403,403),chin=(403,422),earL=(360,361),earR=(447,361),lobeR=(438,385),browL=(384,363),browR=(421,362),mid=(403,366))),
 'ysolde':dict(full=1,ahead=(6,0),hair=1,k=dict(brow=.4,jaw=.90,nose=.75,lips=1.0,chin=.75),at=dict(ailL=(416,180),aiiL=(433,182),aiiR=(449,180),ailR=(463,176),tip=(443,201),base=(441.5,204),wingL=(437.5,201),mouthL=(430,209),mouthR=(447.5,209),lips=(440,210),chin=(435.5,227),mid=(443,171))),
 'maera':dict(full=1,ahead=(0,4),hair=1,k=dict(brow=.8,jaw=1.0,nose=1.0,lips=.5,chin=.9),at=dict(ailL=(334.4,146.5),aiiL=(353.6,149),aiiR=(372,150.5),ailR=(386.8,150),tip=(364,165.5),base=(364,170.5),wingL=(353.6,168),wingR=(372.4,169),mouthL=(341.6,180),mouthR=(376.6,182),lips=(363,182.5),chin=(361,204),browL=(342,135),browR=(381,138),mid=(364,142))),
 'druid':dict(full=1,tear=1.3,crown=1.75,far=1.5,ahead=(0,4),hair=1,k=dict(beard=.9,brow=1.3,jaw=1.1,ears=0,lips=.5),at=dict(ailL=(341,397),aiiL=(361,399),aiiR=(384,398),ailR=(403,397),tip=(373,412),base=(373,418),wingL=(363,412),wingR=(384,412),mouthL=(359,430),mouthR=(386,430),lips=(373,431),chin=(373,455),mid=(373,392))),
 'stormcaller':dict(ahead=(10,4),rows=(.0,.74),glow=(255,150,60),lean=16,yaw=.62,bright=1.25,k=dict(beard=.8,brow=1.1),at=dict(aicL=(388,248),aicR=(410,248),tip=(404,266),base=(398.5,269),wingL=(389,266),mouthL=(376,276.5),mouthR=(398.5,274),lips=(389,275.5),chin=(390,301))),
 'duskstalker':dict(ahead=(0,2),rows=(.0,.74),eyes=0,k=dict(brow=.5,jaw=.95,nose=.85,lips=1.2,chin=.85),at=dict(aicL=(328,221),aicR=(352,221),tip=(340.5,239),base=(340.5,243.5),wingL=(334,241),wingR=(347,241),mouthL=(329,249),mouthR=(350.5,249),lips=(340.5,250),chin=(341,265))),
 'assassin':dict(ahead=(0,2),rows=(.36,.78),k=dict(brow=.55,jaw=.95,nose=.85,lips=.3,chin=.9),at=dict(ailL=(454,298),aiiL=(472,302),aiiR=(490,302),ailR=(507,298),aicL=(463,300),aicR=(498,299),browL=(462,290),browR=(500,290),mid=(481,297),tip=(481,319),chin=(481,349))),
}
def old_smile(out,X,th):
    """Dea O'Duble: a grey beard, a broad smile and bright eyes, laid over what his painting gives. The painting is of one side
    only and small, and seen from above on a phone it left him without a face. `out` is paint, blue first; `X` where it lies."""
    x,y=X[...,0],X[...,1]; a=np.abs(x); fr=np.cos(th); S=out.shape[0]; rng=np.random.RandomState(11)
    lay=lambda c,m: out*(1-m[...,None])+np.asarray(c,np.float32)*m[...,None] if np.ndim(c)==1 else out*(1-m[...,None])+c*m[...,None]
    skin=np.array([118,142,196.],np.float32); soft_=cv2.GaussianBlur(out,(0,0),S/26.); lum=np.clip(soft_.mean(-1,keepdims=True)/152,.72,1.12)
    out=lay(out*.50+skin*lum*.50,np.ones_like(x,np.float32)*smooth(-.35,.05,fr))
    out=out*(1-.10*G(a,y,.215,.41,.05,.05)[...,None]*[1.6,.9,-.6])                                   # ruddy cheeks
    out=out*(1-.26*(G(a,y,.115,.345,.016,.045)+.8*G(a,y,.150,.300,.020,.03)))[...,None]                # the folds of a smile
    out=out*(1-.16*(np.abs(((y-.660)*34)%1-.5)<.16)*smooth(.24,.10,a)*smooth(.62,.65,y)*smooth(.76,.72,y))[...,None]
    # beard: strands of grey, darker under the chin and lip
    st=cv2.GaussianBlur(rng.randn(S,S).astype(np.float32),(0,0),sigmaX=S/420.,sigmaY=S/60.); st/=st.std()+1e-6; st2=cv2.GaussianBlur(rng.randn(S,S).astype(np.float32),(0,0),S/50.); st2/=st2.std()+1e-6
    top=.150+.27*smooth(.12,.31,a)+.02*np.sin(a*60); beard=smooth(top+.035,top-.02,y)*smooth(-.35,-.05,fr); mous=np.exp(-.5*((y-(.268-.34*a**1.4))/.018)**2)*smooth(.150,.115,a)*(fr>0); chin_=np.clip(beard+mous,0,1)
    hair=(np.array([136,147,162.])+17*st[...,None]+9*st2[...,None])*(1-.30*smooth(.16,.30,a)-.22*G(x,y,0,.165,.06,.018)-.30*smooth(.05,-.02,y))[...,None]; out=lay(hair,chin_*.92)
    # mouth: corners up, a little of the teeth
    my=.222+1.25*a**2; open_=smooth(.128,.112,a); up=my+.012*smooth(.12,.03,a); dn=my-.024*smooth(.125,.02,a)
    lip=np.exp(-.5*((y-(dn-.012))/.010)**2)*open_*(fr>0); out=lay([96,104,170],lip*.75); inside=smooth(dn-.003,dn+.003,y)*smooth(up+.003,up-.003,y)*open_*(fr>0); out=lay([38,30,62],inside); teeth=inside*smooth(my-.012,my-.006,y)*smooth(.100,.085,a); out=lay([196,212,222],teeth*.85)
    # eyes, narrowed by the smile
    ex=(a-.150)/.056; hi=.511+.0165*np.sqrt(np.clip(1-ex**2,0,1)); lo=.511-.0125*np.sqrt(np.clip(1-ex**2,0,1)); e=smooth(1.,.93,np.abs(ex))*smooth(lo-.003,lo+.003,y)*smooth(hi+.003,hi-.003,y)*(fr>.1)
    out=out*(1-.38*G(a,y,.150,.512,.070,.034))[...,None]; out=lay([184,194,204],e); d=np.hypot(a-.150,(y-.512)); out=lay([62,66,72],e*smooth(.0225,.0190,d)); out=lay([22,16,14],e*smooth(.0115,.0090,d)); g=np.hypot(x-.008*1-np.sign(x)*.150,y-.519); out=lay([250,250,250],smooth(.0062,.0040,g)*e)
    lid=np.exp(-.5*((y-(hi+.004))/.0050)**2)*smooth(1.12,1.0,np.abs(ex))*(fr>.1); out=lay([44,48,78],lid*.85)
    by=.578+.020*smooth(.07,.15,a)-.030*smooth(.17,.26,a); brow=np.exp(-.5*((y-by)/.0135)**2)*smooth(.060,.080,a)*smooth(.262,.235,a)*(fr>0); out=lay(np.array([118,130,148.])+20*st[...,None],brow*.88)
    out=out*(1-.30*G(a,y,.036,.352,.013,.010))[...,None]; out=out+22*G(x,y,0,.40,.016,.055)[...,None]                 # nostrils, and light down the nose
    out=lay([40,34,36],smooth(.685,.700,y))      # above the brim there is only the inside of the hat
    return np.clip(out,0,250)
def smooth(a,b,x): t=np.clip((x-a)/(b-a),0,1); return t*t*(3-2*t)
def fit(F):
    names=list(F['at']); p2=np.array([F['at'][n] for n in names],float); wt=np.array([.35 if n.rstrip('LR') in('ear','lobe','jaw','chin','cheek') else 1. for n in names]); X=spots(F['k'],names); c=p2.mean(0); s0=max(np.ptp(p2[:,1])/.5,60)
    def cam(q,X): R=turned(*q[:3]); Y=(X-[0,.45,0])*np.array([q[6],1,1])@R.T; return np.c_[q[4]+q[3]*Y[:,0],q[5]-q[3]*Y[:,1],q[3]*Y[:,2]]
    def bad(q): return np.r_[((cam(q,X)[:,:2]-p2)*wt[:,None]).ravel()/s0*100,(q[6]-1)*6,q[2]*F.get('lean',4),(q[1]-.1)*1.5,(q[0]-F.get('yaw',0))*(30 if 'yaw' in F else 0)]
    best=min((least_squares(bad,[y,p,0,s0,c[0],c[1],1]) for y in(-.6,0,.6) for p in(0,.35)),key=lambda r:r.cost); q=best.x; e=p2-cam(q,X)[:,:2]
    print('  turn %.0f down %.0f lean %.0f, size %.1f, wide %.2f, worst mark off by %.1f px'%(*np.degrees(q[:3]),q[3],q[6],np.abs(e).max()))
    if F.get('hat'): print('  ',{n_:tuple(np.round(e_).astype(int)) for n_,e_ in zip(names,e)})
    far=spots(F['k'],['aicL'])*0+0; ring=form(np.linspace(-np.pi,np.pi,17)[:-1],np.full(16,.93),F['k']); low=form(np.linspace(-np.pi,np.pi,9)[:-1],np.full(8,.02),F['k'])
    A=np.r_[X,ring,low]; E=np.r_[e,np.zeros((24,2))]; warp=RBFInterpolator(A*[1,1,.6],E,kernel='thin_plate_spline',smoothing=2e-4)
    return q,cam,lambda P:cam(q,P)[:,:2]+warp(P*[1,1,.6])

def angles(nu,full): u=np.linspace(-1,1,nu); return (np.pi*(.50*u+.50*u**3) if full else np.radians(100)*(.75*u+.25*u**3))
def rows(nv,full,span=(0,.86)): return np.linspace(0,1,nv) if full else np.linspace(*span,nv)
def rays(C,D,A,B,Cc):
    """The outermost place where each ray from C meets a triangle: how far, which, and where in it."""
    e1,e2=B-A,Cc-A; t0=C-A; q=np.cross(t0,e1); best=np.full(len(D),-1.); who=np.full(len(D),-1); bu=np.zeros(len(D)); bv=bu.copy()
    for i in range(0,len(D),400):
        d=D[i:i+400,None]; p=np.cross(d,e2[None]); det=(e1[None]*p).sum(-1); ok=np.abs(det)>1e-12; inv=np.where(ok,1/np.where(ok,det,1),0); u=(t0[None]*p).sum(-1)*inv; v=(d*q[None]).sum(-1)*inv; t=(e2*q).sum(-1)[None]*inv
        t=np.where(ok&(u>=-1e-4)&(v>=-1e-4)&(u+v<=1.0001)&(t>0),t,-1); j=t.argmax(1); r=np.arange(len(j)); best[i:i+400]=t[r,j]; who[i:i+400]=np.where(t[r,j]>0,j,-1); bu[i:i+400]=u[r,j]; bv[i:i+400]=v[r,j]
    return best,who,bu,bv
def normals(V,T):
    n=np.cross(V[T[:,1]]-V[T[:,0]],V[T[:,2]]-V[T[:,0]]); N=np.zeros_like(V)
    for i in range(3): np.add.at(N,T[:,i],n)
    return N/(np.linalg.norm(N,axis=1,keepdims=True)+1e-12)

def head(n,m,kind):
    """Changes the model `m` (as `look.load` gives it) and returns its new skin: places, normals, paint places, triangles, joints, and a square of paint."""
    F=FACES[n]; k=F['k']; full=F.get('full',0); sp=specs.S[n]; fx,gy=sp['f']; U=(gy-sp['top'])/1.9; art=np.load(f'/tmp/art/{n}.npz')['im'][...,:3].astype(np.float32); P,N,UV,T,Jn,W=m[:6]; tex=m[7]; h=m[8].index('head'); piv=m[9][h]
    near_=None
    if F.get('close'):
        zc=np.load(f'/tmp/art/{n}_close.npz'); near_=(zc['im'].astype(np.float32),zc['A']); Ai=np.linalg.inv(np.vstack([zc['A'],[0,0,1]])); F['at']={a_:tuple((Ai@[*b_,1.])[:2]) for a_,b_ in F['close'].items()}
    q,cam,onto=fit(F); wh=(W*(Jn==h)).sum(1); a=np.radians(sp.get('nod',0)); M=np.array([[1,0,0],[0,np.cos(a),np.sin(a)],[0,-np.sin(a),np.cos(a)]])
    old=(P-piv)@M+piv      # the head as it was painted, before its chin was lifted
    def lay(X):
        """From the head's own measure into the model's, still as painted."""
        c=cam(q,X); return np.c_[(c[:,0]-fx)/U,(gy-c[:,1])/U,c[:,2]/U]
    hat=np.zeros(len(P),bool)
    if F.get('hat'):        # what is worn on the head goes with it, but is no part of it: every piece that is not the one with the face
        import scipy.sparse as sps; from scipy.sparse.csgraph import connected_components
        _,wl=np.unique(np.round(P*4000).astype(int),axis=0,return_inverse=True); wl=wl.ravel(); e_=np.r_[T[:,[0,1]],T[:,[1,2]]]; _,lab=connected_components(sps.coo_matrix((np.ones(len(e_)),(wl[e_[:,0]],wl[e_[:,1]])),shape=(wl.max()+1,)*2),directed=False); lab=lab[wl]
        full_=wh>.9; mid_=lay(form(np.zeros(1),np.full(1,.45),k))[0]; nigh_=np.array([np.hypot(*(old[full_&(lab==l)][:,:2]-mid_[:2]).T).min() if (full_&(lab==l)).any() else 9 for l in range(lab.max()+1)]); size_=np.bincount(lab,minlength=lab.max()+1)
        own=F["hat"](old,lab,full_,nigh_,size_); hat=full_&(lab!=own); wh=np.where(hat,0,wh)
    on=wh>.5; probe=lay(form(np.linspace(-.5,.5,9)[None]*np.ones((7,1)),np.linspace(.45,.72,7)[:,None]*np.ones((1,9)),k).reshape(-1,3)); near=[]
    for p in probe:
        d=np.hypot(*(old[on][:,:2]-p[:2]).T); z=old[on][d<.035][:,2]
        if len(z): near.append(np.percentile(z,85)-p[2])
    push=np.median(near)-(0 if full else F.get('deep',.012)); put=lambda X:lay(X)+[0,0,push]
    nu,nv=F.get('mesh',((33,30),(65,60)))[kind=='fine'] if full else ((27,27),(53,53))[kind=='fine']; th,v=angles(nu,full),rows(nv,full,F.get('rows',(0,.86))); X=form(th[None]*np.ones((nv,1)),v[:,None]*np.ones((1,nu)),k); V=put(X.reshape(-1,3)); C=put(np.array([[0,.5,-.04]]))[0]
    tri=T[(wh[T]>.5).all(1)]; A,B,Cc=(old[tri[:,i]] for i in range(3)); S=F.get('S',(256,512))[kind=='fine']
    D=V-C; r=np.linalg.norm(D,axis=1); D/=r[:,None]; back,_,_,_=rays(C,D,A,B,Cc); tg,vg=np.meshgrid(th,v)
    if full:                # hair keeps the body the model gave it
        hair=np.maximum(smooth(.80,.92,vg),smooth(np.radians(100),np.radians(128),np.abs(tg))*smooth(.30,.5,vg)).ravel()*F.get('hair',0); hair=np.maximum(hair,0); want=np.clip(np.where(back>0,back,r),r*1.0,r*F.get('crown',1.16)); r2=r+(want-r)*hair
        g=r2.reshape(nv,nu); g=cv2.GaussianBlur(g.astype(np.float32),(0,0),.8)*(hair.reshape(nv,nu)>0)+g*(hair.reshape(nv,nu)<=0); V=C+D*g.reshape(-1,1)
        if 'back' in F: tb=np.abs(tg); V=C+(V-C)*(1-(1-F['back'])*smooth(np.radians(80),np.radians(140),tb).ravel())[:,None]*(1-F.get('nape',0)*smooth(np.radians(62),np.radians(105),tb).ravel()*smooth(.42,.22,vg).ravel())[:,None]
        if F.get('hat'): V=C+(V-C)*(1-F.get('shrink',.80)*smooth(.63,.76,vg).ravel())[:,None]     # the crown stays inside it
    else:                   # inside a hood: never through it
        out_=~F_open(n,V,U,fx,gy); r2=np.where(out_&(back>0),np.minimum(r,back*.86),r); g=r2.reshape(nv,nu).astype(np.float32); g=np.minimum(g,cv2.GaussianBlur(g,(0,0),1.2)*1.02); V=C+D*g.reshape(-1,1)
    i=np.arange(nu*nv).reshape(nv,nu); f=np.stack([i[:-1,:-1],i[:-1,1:],i[1:,1:],i[1:,:-1]],-1).reshape(-1,4); t2=np.r_[f[:,[0,1,2]],f[:,[0,2,3]]]
    if (np.cross(V[t2[:,1]]-V[t2[:,0]],V[t2[:,2]]-V[t2[:,0]])*(V[t2[:,0]]-C)).sum()<0: t2=t2[:,::-1]
    Nn=normals(V,t2)
    if full: e=Nn.reshape(nv,nu,3); s_=e[:,0]+e[:,-1]; e[:,0]=e[:,-1]=s_/(np.linalg.norm(s_,axis=-1,keepdims=True)+1e-9); e[-1]=e[-1].mean(0)/np.linalg.norm(e[-1].mean(0)); Nn=e.reshape(-1,3)
    # its paint
    su,sv=np.meshgrid((np.arange(S)+.5)/S,(np.arange(S)+.5)/S); tt=np.interp(su*(nu-1),np.arange(nu),th); vt=np.interp((1-sv)*(nv-1),np.arange(nv),v); Xt=form(tt,vt,k); dx=np.gradient(Xt,axis=1); dy=-np.gradient(Xt,axis=0); nt=np.cross(dx,dy); nt/=np.linalg.norm(nt,axis=-1,keepdims=True)+1e-12; R=turned(*q[:3]); face_=(nt@R.T)[...,2]
    # what is hidden behind the nose or the brow is not painted there
    c3=cam(q,Xt.reshape(-1,3)); j=np.arange(S*S).reshape(S,S)[::4,::4]; ff=np.stack([j[:-1,:-1],j[:-1,1:],j[1:,1:],j[1:,:-1]],-1).reshape(-1,4); ft=np.r_[ff[:,[0,1,2]],ff[:,[0,2,3]],ff[:,[0,2,1]],ff[:,[0,3,2]]]; off=c3[:,:2].min(0)-4; Z=4; hh=(np.ptp(c3[:,:2],axis=0)+8)*Z; _,zb=raster((c3[:,:2]-off)*Z,c3[:,2:3],ft,int(hh[0]),int(hh[1]),0)
    dz=cv2.remap(zb,((c3[:,0]-off[0])*Z).astype(np.float32).reshape(S,S),((c3[:,1]-off[1])*Z).astype(np.float32).reshape(S,S),cv2.INTER_LINEAR); seen=(c3[:,2].reshape(S,S)>dz-q[3]*.03).astype(np.float32); seen=cv2.GaussianBlur(cv2.erode(seen,np.ones((5,5))),(0,0),S/160)
    at=onto(Xt.reshape(-1,3)).astype(np.float32).reshape(S,S,2); pg_=at
    if near_ is not None: art=near_[0]; at=(np.c_[at.reshape(-1,2),np.ones(S*S)]@near_[1].T).astype(np.float32).reshape(S,S,2)
    mine=cv2.remap(art,at[...,0],at[...,1],cv2.INTER_CUBIC,borderMode=cv2.BORDER_REPLICATE); w=smooth(.22,.80,face_)*seen; w=cv2.GaussianBlur(w.astype(np.float32),(0,0),S/110); sky=(np.load(f'/tmp/art/{n}.npz')['m'][0]>0).astype(np.float32); hi_at=at; at=pg_; w*=1. if near_ is not None and not F.get('outline') else smooth(.5,.98,cv2.remap(cv2.GaussianBlur(cv2.erode(sky,np.ones((5,5))),(0,0),1.2),at[...,0],at[...,1],cv2.INTER_LINEAR))
    if not full:
        mk=np.zeros(art.shape[:2],np.uint8); cv2.fillPoly(mk,[np.array(OPEN[n],np.int32)],1); mk=cv2.GaussianBlur(cv2.erode(mk,np.ones((5,5))).astype(np.float32),(0,0),1.); w*=cv2.remap(mk,at[...,0],at[...,1],cv2.INTER_LINEAR)
    if near_ is not None:
        wh_=(near_[0].min(-1)>236).astype(np.uint8); nn_,lb_,st_,_=cv2.connectedComponentsWithStats(wh_); rim_h=set(lb_[0])|set(lb_[-1])|set(lb_[:,0])|set(lb_[:,-1]); eyes_=[F['close'][a_] for a_ in F['close'] if a_[:2]=='ai']; low_=near_[0].min(-1); wh_=np.isin(lb_,[i_ for i_ in range(1,nn_) if i_ in rim_h or (st_[i_,4]>25 and np.median(low_[lb_==i_])>=250 and min(np.hypot(st_[i_,0]+st_[i_,2]/2-e_[0],st_[i_,1]+st_[i_,3]/2-e_[1]) for e_ in eyes_)>45)]).astype(np.uint8); ink=cv2.GaussianBlur(1-cv2.dilate(wh_,np.ones((9,9),np.uint8)).astype(np.float32),(0,0),2.); w=w*cv2.remap(ink,hi_at[...,0],hi_at[...,1],cv2.INTER_LINEAR)
    if near_ is not None and 'below' in F: w=w*smooth(F['below']-14,F['below']+14,hi_at[...,1]).astype(np.float32)      # above this the close-up shows only what is worn
    if abs(q[0])>.2: w=w*(1-.85*smooth(*F.get('near',(.02,.40)),tt*np.sign(q[0]))).astype(np.float32)      # the far cheek is seen aslant: the near one serves for both
    w2=w[:,::-1]; other=mine[:,::-1]; a1,a2=w**2.5+1e-6,w2**2.5*.8+1e-6; a2=a2*(1-smooth(.02,.20,w)) if F.get('uneven') else a2; new=(mine*a1[...,None]+other*a2[...,None])/(a1+a2)[...,None]; sure=smooth(.05,.45,w if F.get('uneven') else np.maximum(w,w2))
    if full:
        q4=4 if near_ is None else (1,2)[kind=='fine']; tq,vq=tt[::q4,::q4],vt[::q4,::q4]; Vq=put(form(tq,vq,k).reshape(-1,3)); d=Vq-C; d/=np.linalg.norm(d,axis=1,keepdims=True); _,who,bu,bv=rays(C,d,A,B,Cc); ok=who>=0; uvq=np.zeros((len(d),2)); tw=tri[who[ok]]; uvq[ok]=UV[tw[:,0]]*(1-bu-bv)[ok][:,None]+UV[tw[:,1]]*bu[ok][:,None]+UV[tw[:,2]]*bv[ok][:,None]
        was=cv2.remap(tex,(uvq[:,0]*tex.shape[1]-.5).astype(np.float32).reshape(tq.shape),(uvq[:,1]*tex.shape[0]-.5).astype(np.float32).reshape(tq.shape),cv2.INTER_LINEAR); okm=(ok.reshape(tq.shape)&(np.abs(tq)>np.radians(60))).astype(np.uint8)
        was=cv2.inpaint(np.clip(was,0,255).astype(np.uint8),1-ok.reshape(tq.shape).astype(np.uint8),5,cv2.INPAINT_TELEA).astype(np.float32); was=cv2.resize(was,(S,S),interpolation=cv2.INTER_CUBIC)
        both=(np.abs(tt)>np.radians(75))&(sure>.5)&(vt>.4); ga=np.clip((new[both].mean(0)+4)/(was[both].mean(0)+4),.4,2.2) if both.sum()>50 else np.ones(3); was=np.clip(was*ga,0,255)
        if not F.get('hair'):   # bald: skin all the way round
            g=sure*smooth(.60,.68,vt); wrap=S//2; pad=lambda i:np.concatenate([i[:,-wrap:],i,i[:,:wrap]],1); num,den=np.zeros((S,S+2*wrap,3)),np.zeros((S,S+2*wrap,1))
            for sg_,f_ in ((S/60,1),(S/20,.02),(S/7,4e-4),(S/3,8e-6)): num+=f_*cv2.GaussianBlur(pad(new*g[...,None]).astype(np.float32),(0,0),sg_); den+=f_*cv2.GaussianBlur(pad(g).astype(np.float32),(0,0),sg_)[...,None]
            was=(num/(den+1e-12))[:,wrap:-wrap]; rng=np.random.RandomState(3); was=was*(1+.05*cv2.GaussianBlur(rng.randn(S,S).astype(np.float32),(0,0),S/200.)[...,None]*3)
    else: was=np.zeros_like(new)+np.array([10,10,13.],np.float32)
    was=was.astype(np.float32); m1=sure.astype(np.float32); pa=[new.astype(np.float32),was]; out=np.zeros_like(was); sg=[0,2,6,16]; lv=[]     # broad colours meet softly, fine ones sharply
    for pi in pa: g=[cv2.GaussianBlur(pi,(0,0),x*S/320) if x else pi for x in sg]; lv.append([g[0]-g[1],g[1]-g[2],g[2]-g[3],g[3]])
    for x,(l1,l2) in enumerate(zip(*lv)): mm=cv2.GaussianBlur(m1,(0,0),[1,3,8,16][x]*S/320)[...,None]; mm=np.minimum(mm,np.clip(m1*[1,1.3,2,3][x],0,1)[...,None]); out+=l1*mm+l2*(1-mm)
    out=np.clip(out,0,255); e=cv2.GaussianBlur(out,(0,0),S/320*1.1); out=np.clip(out+(out-e)*.55*F.get('crisp',1),0,255)
    if 'eyes' not in F or F['eyes']:
        ex=np.abs(Xt[...,0]); g=np.exp(-.5*((ex-.150)/.055)**2-.5*((Xt[...,1]-.511)/.020)**2)*(np.cos(tt)>.2)*F.get('eyes',1); lm=out.mean(-1,keepdims=True); ctr=cv2.GaussianBlur(out,(0,0),S/40.); out=np.clip(out+((out-ctr)*.7*g[...,None]+out*.28*g[...,None])*F.get('crisp',1),0,255)
    if F.get('paint'): out=F['paint'](out.astype(np.float32),Xt,tt)
    if F.get('side'): out=out*(1-F['side']*smooth(np.radians(52),np.radians(74),np.abs(tt))*smooth(22,60,cv2.GaussianBlur(out.mean(-1).astype(np.float32),(0,0),S/90)))[...,None]      # skin by the ear is in the shade of the hair
    out=np.clip(out*F.get('bright',1),0,250)
    if 'tint' in F: out=np.clip(out*np.array(F['tint'],np.float32),0,250)
    if F.get('void'): out=out*0+np.array([12,10,8.])
    if 'dome' in F:         # bare bone, where the painter shows none
        rng=np.random.RandomState(5); f_=lambda k_:cv2.GaussianBlur(rng.randn(S,S).astype(np.float32),(0,0),S/k_)*S/k_*3.5; b_=np.array(F['dome'],np.float32)*(1+.07*f_(90)+.09*f_(22))[...,None]; m_=(1-cv2.GaussianBlur(sure.astype(np.float32),(0,0),S/60.))[...,None]; out=out*(1-m_)+b_*m_
    if near_ is not None and F.get('skin'):     # past where the close-up sees the face, plain bone or hair and not its own edges pulled long
        side_=smooth(*F['skin'],np.abs(Xt[...,0]))[...,None]*(np.cos(tt)>-.2)[...,None]; out=out*(1-.0*side_)
    if 'glow' in F:
        for sd in (-1,1): g=np.exp(-.5*((Xt[...,0]-sd*.150)/.030)**2-.5*((Xt[...,1]-.511)/.011)**2)*(np.cos(tt)>.2); g2=np.exp(-.5*((Xt[...,0]-sd*.150)/.075)**2-.5*((Xt[...,1]-.511)/.040)**2)*(np.cos(tt)>.2); out=out*(1-g[...,None])+np.array([255,235,200.])*g[...,None]+np.array(F['glow'],float)*.45*g2[...,None]
        out=np.clip(out,0,255)
    lo_,hi_=F.get('rows',(0,.86))
    if not full: edge=smooth(np.radians(98),np.radians(70),np.abs(tt))*smooth(hi_,hi_-.07,vt)*(smooth(.0,.05,vt) if lo_<.1 else 1); out=out*edge[...,None]+np.array([9,9,12.])*(1-edge)[...,None]
    # Light the painter put on one side only, evened out a little.
    if full: lum=cv2.GaussianBlur(out.mean(-1),(0,0),S/9); sym=lum if F.get('uneven') else (lum+lum[:,::-1])/2; out=np.clip(out*(1+(sym/np.maximum(lum,6)-1)*.7)[...,None],0,255)
    # the old, flat face draws back behind the new one
    tree=cKDTree(D); rr=np.linalg.norm(V-C,axis=1); od=old-C; ol=np.linalg.norm(od,axis=1)+1e-9; dist,ix=tree.query(od/ol[:,None]); tq=tg.ravel()[ix]; vq=vg.ravel()[ix]; inside=(wh>.5)&(dist<(.14 if full else .10))
    if full: cut=inside&((ol<rr[ix]*(1.22 if F.get('hair') else 1.6))|((np.abs(tq)<np.radians(100))&(vq<.86)&(ol<rr[ix]*F.get('far',9))))
    else: cut=inside&(old[:,2]>C[2])&F_open(n,old,U,fx,gy)
    lim=rr[ix]*.95; go=np.where(cut,np.minimum(ol,lim),ol); old2=C+od*(go/ol)[:,None]
    if not full:            # the hood ends where the painter let it end
        g=np.array(OPEN[n],float); g=np.c_[(g[:,0]-fx)/U,(gy-g[:,1])/U]; a_,b_=g,np.roll(g,-1,0); q_=old[:,None,:2]-a_[None]; e_=b_-a_; t_=np.clip((q_*e_[None]).sum(-1)/(e_**2).sum(-1),0,1); c_=a_[None]+e_[None]*t_[...,None]; dd=np.linalg.norm(old[:,None,:2]-c_,axis=-1); ne=c_[np.arange(len(old)),dd.argmin(1)]
        old2=np.where(cut[:,None],np.c_[ne,old[:,2]],old)

    ah,up=F.get('ahead',(0,0)); yaw,down=np.degrees(q[0]),np.degrees(q[1])+0; ty=np.radians(ah-yaw); tp=np.radians(-up)-q[1]+a; tr=-q[2]     # nod already lifts by `a`; bring it to `up` in all
    lift=np.radians(up)+q[1]; L=lambda ang:np.array([[1,0,0],[0,np.cos(ang),np.sin(ang)],[0,-np.sin(ang),np.cos(ang)]]); Rt=L(np.radians(up))@turned(np.radians(ah),0,0)@R.T
    ro,_=cv2.Rodrigues(Rt); lim_=np.radians(38); an=np.linalg.norm(ro); ro=ro*min(1,lim_/max(an,1e-6)); Rt,_=cv2.Rodrigues(ro); base=piv+np.array([0,.01,0]); share=wh.copy()
    def swing(Q,s): r1=np.stack([cv2.Rodrigues(ro*x)[0] for x in np.linspace(0,1,17)]); b=np.round(s*16).astype(int); return base+np.einsum('nab,nb->na',r1[b],Q-base)*(1+.10*s)[:,None]      # a face has to be read from above, on a phone
    P2=np.where(wh[:,None]>0,swing(old2,share),P); un=(N@M); r1=np.stack([cv2.Rodrigues(ro*x)[0] for x in np.linspace(0,1,17)]); N2=np.where(wh[:,None]>0,np.einsum('nab,nb->na',r1[np.round(share*16).astype(int)],np.where(wh[:,None]>.5,un,N)),N)
    if hat.any(): P2[hat]=base+(P[hat]-base)*np.array(F.get('fits',(1,1,1)))+np.array(F.get('wear',(0,0,0))); N2[hat]=N[hat]
    # half-carried corners were lifted by half: put those back the same way
    part=(wh>0)&(wh<=.999); P2[part]=swing(P[part]+(old2[part]-P[part])*wh[part][:,None],share[part])
    V=swing(V,np.ones(len(V))); Nn=Nn@Rt.T
    if not full:            # and is lined with dark cloth
        a_=np.linspace(-np.pi,np.pi,37); b_=np.linspace(-.75,1.45,20); d=np.stack([np.sin(a_)[None]*np.cos(b_)[:,None],np.sin(b_)[:,None]*np.ones((1,37)),np.cos(a_)[None]*np.cos(b_)[:,None]],-1).reshape(-1,3); far,_,_,_=rays(C,d,A,B,Cc); L_=C+d*(np.maximum(far,.02)*.95)[:,None]; bad_=(far<=0)|(F_open(n,L_,U,fx,gy)&(L_[:,2]>C[2])); L_=swing(L_,np.ones(len(L_)))
        i=np.arange(len(d)).reshape(20,37); f=np.stack([i[:-1,:-1],i[:-1,1:],i[1:,1:],i[1:,:-1]],-1).reshape(-1,4); lt=np.r_[f[:,[0,1,2]],f[:,[0,2,3]]]; lt=lt[~bad_[lt].any(1)]
        cr=np.cross(L_[lt[:,1]]-L_[lt[:,0]],L_[lt[:,2]]-L_[lt[:,0]]); c0=swing(C[None],np.ones(1))[0]; inw=(cr*(L_[lt[:,0]]-c0)).sum(1)>0; lt[inw]=lt[inw][:,::-1]; ln=normals(L_,lt)
        t2=np.r_[t2,lt+len(V)]; V=np.r_[V,L_]; Nn=np.r_[Nn,ln]; dark_at=(.5/S*3,.5/S*3); LIN=len(L_)
    J2=np.zeros((len(V),4),int); J2[:,0]=h; W2=np.zeros((len(V),4)); W2[:,0]=1
    uv=np.stack(np.meshgrid(np.linspace(.5/S,1-.5/S,nu),np.linspace(1-.5/S,.5/S,nv)),-1).reshape(-1,2)
    if not full: uv=np.r_[uv,np.ones((LIN,2))*np.array(dark_at)]
    el=lambda Q:np.max([np.linalg.norm(Q[T[:,a_]]-Q[T[:,b_]],axis=1) for a_,b_ in ((0,1),(1,2),(2,0))],axis=0); torn=(el(P2)>np.maximum(F.get('tear',1.8)*el(P),.03/1.8*F.get('tear',1.8)))&cut[T].any(1)
    if F.get('hat'): torn|=((wh>.9)&(old[:,1]>put(form(np.zeros(1),np.full(1,.10),k))[0,1]))[T].any(1)      # nothing of the flat head is left
    gone=cut[T].all(1)|(torn&bool(full)); dark=None if full else ((~(wh>.5)&(old[:,2]>C[2])&(old[:,1]<C[1]+.05)&F_open(n,old,U,fx,gy))[T].any(1)&~gone)
    rim_=None if full else (cut[T].any(1)&~cut[T].all(1)); F['rim']=rim_
    return P2,N2,(V,Nn,uv,t2,J2,W2,out),dark,wh,gone
def F_open(n,old,U,fx,gy):
    x,y=old[:,0]*U+fx,gy-old[:,1]*U; g=np.array(OPEN[n],np.float32); return np.array([cv2.pointPolygonTest(g,(float(a),float(b)),False)>=0 for a,b in zip(x,y)])
OPEN={'stormcaller':[(425,229),(405,238),(391,251),(378,264),(368,277),(360,289),(356,300),(375,306),(410,306),(430,296),(433,275),(430,250)],'duskstalker':[(336,207),(346,212),(356,223),(366,241),(374,258),(380,272),(360,281),(340,285),(318,281),(300,272),(307,256),(315,238),(320,219),(328,211)],'assassin':[(478,264),(490,272),(502,286),(511,304),(517,326),(521,346),(505,362),(481,368),(457,362),(441,346),(446,322),(451,300),(460,281),(468,270)]}
def tri_of(T,cut): return cut[T].any(1)
