"""python3 globe.py NATURAL_EARTH_LAND.shp : draws the world map's other side, a golf ball with raised green continents, into out/globe.png and
out/globe_free.png (our own drawing; the coastlines are Natural Earth's, public domain). button.py then makes the turn button and the game's
assets (crates/simgolf/assets/world_*.webp). Needs numpy, scipy, Pillow, pyshp."""
import shapefile,numpy as np,math,sys
from PIL import Image,ImageDraw,ImageFilter
from scipy import ndimage as nd
LON,LAT=82.0,2.0; R=192; S=3; N=(2*R+4)*S; c=N/2; r=R*S
yy,xx=np.mgrid[0:N,0:N]+.5; X=(xx-c)/r; Y=-(yy-c)/r; q=X*X+Y*Y; Z=np.sqrt(np.clip(1-q,0,1))
la0,lo0=math.radians(LAT),math.radians(LON); tilt=math.radians(-12)
Xt,Yt=X*math.cos(tilt)+Y*math.sin(tilt),-X*math.sin(tilt)+Y*math.cos(tilt)
lat=np.arcsin(np.clip(Yt*math.cos(la0)+Z*math.sin(la0),-1,1)); lon=lo0+np.arctan2(Xt,Z*math.cos(la0)-Yt*math.sin(la0))
m=Image.new('L',(3600,1800)); d=ImageDraw.Draw(m)
sf=shapefile.Reader(sys.argv[1])
for sh in sf.shapes():
    P=list(sh.parts)+[len(sh.points)]
    for a,b in zip(P,P[1:]): d.polygon([((x+180)*10,(90-y)*10) for x,y in sh.points[a:b]],fill=255)
M=np.asarray(m.filter(ImageFilter.GaussianBlur(3)))>110
u=((np.degrees(lon)+180)%360*10).astype(int)%3600; v=np.clip((90-np.degrees(lat))*10,0,1799).astype(int)
land=M[v,u]&(q<=1)
land=nd.binary_opening(land,iterations=2)|(land&~nd.binary_opening(land,iterations=5))
# dimples on a Fibonacci lattice over the ball
n=760; k=np.arange(n)+.5; ph=np.arccos(1-2*k/n); th=math.pi*(1+5**.5)*k; D=np.stack([np.cos(th)*np.sin(ph),np.sin(th)*np.sin(ph),np.cos(ph)],1); D=D[D[:,2]>-.1]
from scipy.spatial import cKDTree
pts=np.stack([X,Y,Z],-1); t=cKDTree(D); dist,_=t.query(pts.reshape(-1,3),workers=1); dist=dist.reshape(N,N); w=.062
h=-np.clip(1-(dist/w)**2,0,1)*w*.22
gx=nd.sobel(nd.gaussian_filter(h,1.5),1)/8*r; gy=-nd.sobel(nd.gaussian_filter(h,1.5),0)/8*r
Nn=np.stack([X-gx,Y-gy,Z],-1); Nn/=np.linalg.norm(Nn,axis=-1)[...,None]+1e-9
L=np.array([.06,.42,.90]);L/=np.linalg.norm(L); lam=np.clip(Nn@L,0,1); sm=np.clip(pts@L,0,1)
ramp=lambda t,cs:np.stack([np.interp(t,[p for p,_ in cs],[a[i] for _,a in cs]) for i in range(3)],-1)
ball=ramp(lam,[(0,(18,18,78)),(.3,(62,62,158)),(.55,(118,118,210)),(.74,(164,164,240)),(.88,(196,198,248)),(.97,(240,241,244)),(1,(250,250,238))])
# the land: flat bright green with a raised, rounded edge, a light rim up left and a dark outline
dt=nd.distance_transform_edt(land)/S; H=np.sqrt(np.clip(1-(1-np.clip(dt/4.5,0,1))**2,0,1))*4.5*S; H=nd.gaussian_filter(H,1.6)
hx=nd.sobel(H,1)/8; hy=nd.sobel(H,0)/8; rim=np.clip(-(hx*.7+hy*.7)*-1,-1,1)
g=ramp(sm,[(0,(0,34,0)),(.35,(14,92,12)),(.6,(34,168,24)),(.8,(58,232,44)),(1,(76,255,56))])
lit=np.clip(-( -hx*.7-hy*.7),-1.2,1.2)[...,None]; g=np.clip(g+np.where(lit>0,lit*150,lit*105),0,255)
def out(ball,g,name):
    o=np.where(land[...,None],g,ball)
    dl=nd.distance_transform_edt(~land)/S; ol=np.clip(1.9-dl,0,1)*(~land); o=o*(1-ol[...,None])+np.array([26,30,92])*ol[...,None]
    sh=nd.shift(land.astype(float),(5*S,5*S),order=0); sh=nd.gaussian_filter(sh,2.0*S)*(~land); o*=(1-.42*sh[...,None])
    o*=np.clip(np.where(land,1,1)*(0.35+.65*np.clip((1-q)*9,0,1)),0,1)[...,None]**.5
    a=np.clip((1-np.sqrt(q))*r/S+.5,0,1)*255
    im=Image.fromarray(np.dstack([np.clip(o,0,255),a]).astype(np.uint8)).resize((2*R+4,2*R+4),Image.LANCZOS)
    im.save(name); return im

im=out(ball,g,'out/globe.png')
# the free set's: a plain sea with a graticule, flat land
s2=np.clip(pts@L,0,1); sea=ramp(s2,[(0,(16,48,102)),(.5,(28,84,150)),(1,(66,146,206))]); gr=(np.abs((np.degrees(lon)/20+.5)%1-.5)<.018)|(np.abs((np.degrees(lat)/20+.5)%1-.5)<.018); sea=np.where(gr[...,None],sea*.9+22,sea); fl=ramp(s2,[(0,(40,84,50)),(.5,(74,132,74)),(1,(120,176,92))]); out(sea,fl,'out/globe_free.png')
def pin(la,lo):
    la,lo=math.radians(la),math.radians(lo)-lo0; x=math.cos(la)*math.sin(lo); y=math.sin(la)*math.cos(la0)-math.cos(la)*math.sin(la0)*math.cos(lo); z=math.sin(la)*math.sin(la0)+math.cos(la)*math.cos(la0)*math.cos(lo)
    x,y=x*math.cos(tilt)-y*math.sin(tilt),x*math.sin(tilt)+y*math.cos(tilt); return round(204+R*x),round(308-R*y),round(z,2)
for n_,la,lo in(('japan kyoto',35,135.8),('alps',46.5,9),('safari kenya',-1.5,36),('volcanic Java',-7.9,112.9),('outback uluru',-25.3,131),('iceland',64,-19)): print(n_,pin(la,lo))
