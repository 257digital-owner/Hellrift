#include <math.h>
#include <string.h>
// attribute raster: n attributes per corner, nearest depth wins if zi>=0 (attribute zi, larger is nearer)
void raster(const float*uv,const float*at,int na,const int*tri,int nt,float*out,float*zb,int W,int H,int zi){
 for(int t=0;t<nt;t++){const int*q=tri+3*t;float ax=uv[2*q[0]],ay=uv[2*q[0]+1],bx=uv[2*q[1]],by=uv[2*q[1]+1],cx=uv[2*q[2]],cy=uv[2*q[2]+1];
  float ar=(bx-ax)*(cy-ay)-(by-ay)*(cx-ax); if(fabsf(ar)<1e-7)continue;
  int x0=floorf(fminf(ax,fminf(bx,cx))),x1=ceilf(fmaxf(ax,fmaxf(bx,cx))),y0=floorf(fminf(ay,fminf(by,cy))),y1=ceilf(fmaxf(ay,fmaxf(by,cy)));
  if(x0<0)x0=0;if(y0<0)y0=0;if(x1>W-1)x1=W-1;if(y1>H-1)y1=H-1;
  for(int y=y0;y<=y1;y++)for(int x=x0;x<=x1;x++){float u=((bx-x)*(cy-y)-(by-y)*(cx-x))/ar,v=((cx-x)*(ay-y)-(cy-y)*(ax-x))/ar,w=1-u-v;
   if(u<-1e-4||v<-1e-4||w<-1e-4)continue; float z=zi>=0?u*at[na*q[0]+zi]+v*at[na*q[1]+zi]+w*at[na*q[2]+zi]:1; float*b=zb+y*W+x; if(z<=*b)continue;*b=z;
   for(int k=0;k<na;k++)out[(y*W+x)*na+k]=u*at[na*q[0]+k]+v*at[na*q[1]+k]+w*at[na*q[2]+k];}}
}
// thickness: for every pixel the radius of the largest inscribed disc that covers it
void thick(const float*d,float*r,int W,int H){memset(r,0,sizeof(float)*W*H);
 for(int y=1;y<H-1;y++)for(int x=1;x<W-1;x++){float v=d[y*W+x];if(v<.8f)continue;int peak=0;for(int j=-1;j<=1;j++)for(int i=-1;i<=1;i++)peak+=d[(y+j)*W+x+i]>v+.45f;if(peak>1)continue;
  int R=(int)v;for(int j=-R;j<=R;j++){int yy=y+j;if(yy<0||yy>=H)continue;int s=(int)sqrtf(v*v-j*j);for(int i=-s;i<=s;i++){int xx=x+i;if(xx<0||xx>=W)continue;float*q=r+yy*W+xx;if(*q<v)*q=v;}}}}

// ---- weaving: fills what a painting does not show with pieces of what it does (quilt.py calls these)
static unsigned rs_=2463534242u; static inline unsigned rnd_(void){rs_^=rs_<<13;rs_^=rs_>>17;rs_^=rs_<<5;return rs_;}
typedef struct{const float*T,*S,*wt,*nrm,*ty,*sy;const unsigned char*dom,*sc;int W,H,w,h,r;float ly;}Q;
static float far_(const Q*q,int x,int y,int u,int v,float best){
 float d=q->sy[v*q->w+u]-q->ty[y*q->W+x],pen=q->ly*d*d; if(pen>=best)return 1e18f; float n=q->nrm[y*q->W+x],lim=(best-pen)*n,s=0; int r=q->r;
 for(int j=-r;j<=r;j++){int Y=y+j;if(Y<0||Y>=q->H)continue;const float*w=q->wt+Y*q->W,*t=q->T+3*Y*q->W,*o=q->S+3*((v+j)*q->w+u);
  for(int i=-r;i<=r;i++){int X=x+i;if(X<0||X>=q->W)continue;float k=w[X];if(k<=0)continue;const float*a=t+3*X,*b=o+3*i;float e=a[0]-b[0],f=a[1]-b[1],g=a[2]-b[2];s+=k*(e*e+f*f+g*g);}
  if(s>lim)return 1e18f;}
 return s/n+pen;}
// nn: 2 ints per pixel; cost: its distance. valid: list of places a whole patch fits, vn of them.
void seek(const float*T,const float*wt,const float*nrm,const float*ty,const unsigned char*dom,int W,int H,const float*S,const float*sy,const unsigned char*sc,int w,int h,int r,float ly,int*nn,float*cost,const int*valid,int vn,int iters,int fresh){
 Q q={T,S,wt,nrm,ty,sy,dom,sc,W,H,w,h,r,ly}; if(vn<1)return;
 for(int y=0;y<H;y++)for(int x=0;x<W;x++){int k=y*W+x;if(!dom[k])continue;int u=nn[2*k],v=nn[2*k+1];
  if(fresh||u<0||v<0||u>=w||v>=h||!sc[v*w+u]){int a=valid[rnd_()%vn];u=a%w;v=a/w;nn[2*k]=u;nn[2*k+1]=v;}cost[k]=far_(&q,x,y,u,v,1e18f);}
 for(int it=0;it<iters;it++){int f=it&1,st=f?-1:1;
  for(int yy=0;yy<H;yy++){int y=f?H-1-yy:yy;for(int xx=0;xx<W;xx++){int x=f?W-1-xx:xx,k=y*W+x;if(!dom[k])continue;float best=cost[k];int bu=nn[2*k],bv=nn[2*k+1];
#define TRY(U,V){int u_=(U),v_=(V);if(u_>=0&&v_>=0&&u_<w&&v_<h&&sc[v_*w+u_]&&(u_!=bu||v_!=bv)){float c_=far_(&q,x,y,u_,v_,best);if(c_<best){best=c_;bu=u_;bv=v_;}}}
   int X=x-st;if(X>=0&&X<W&&dom[y*W+X])TRY(nn[2*(y*W+X)]+st,nn[2*(y*W+X)+1]);
   int Y=y-st;if(Y>=0&&Y<H&&dom[Y*W+x])TRY(nn[2*(Y*W+x)],nn[2*(Y*W+x)+1]+st);
   {int a=valid[rnd_()%vn];TRY(a%w,a/w);}
   for(int R=(w>h?w:h)/2;R>=1;R/=2){int u=bu+(int)(rnd_()%(2*R+1))-R,v=bv+(int)(rnd_()%(2*R+1))-R;TRY(u,v);}
   cost[k]=best;nn[2*k]=bu;nn[2*k+1]=bv;}}}}
// every unknown place takes the mean of what the patches over it say, the best matches loudest
void vote(float*T,const unsigned char*hole,const unsigned char*dom,int W,int H,const float*S,int w,int h,const int*nn,const float*cost,int vr,float sharp,float*out){
 for(int y=0;y<H;y++)for(int x=0;x<W;x++){int k=y*W+x;if(!hole[k])continue;float a=0,b=0,c=0,n=0,lo=1e18f;
  for(int j=-vr;j<=vr;j++)for(int i=-vr;i<=vr;i++){int X=x+i,Y=y+j;if(X<0||Y<0||X>=W||Y>=H||!dom[Y*W+X])continue;float d=cost[Y*W+X];if(d<lo)lo=d;}
  for(int j=-vr;j<=vr;j++)for(int i=-vr;i<=vr;i++){int X=x+i,Y=y+j;if(X<0||Y<0||X>=W||Y>=H)continue;int m=Y*W+X;if(!dom[m])continue;int u=nn[2*m]-i,v=nn[2*m+1]-j;if(u<0||v<0||u>=w||v>=h)continue;
   float g=expf(-sharp*(cost[m]-lo)/(lo+60.f)-.12f*(i*i+j*j));const float*s=S+3*(v*w+u);a+=g*s[0];b+=g*s[1];c+=g*s[2];n+=g;}
  if(n>0){out[3*k]=a/n;out[3*k+1]=b/n;out[3*k+2]=c/n;}}
 for(int k=0;k<W*H;k++)if(hole[k]){T[3*k]=out[3*k];T[3*k+1]=out[3*k+1];T[3*k+2]=out[3*k+2];}}
