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
