'''panels.py PACK [parkland|desert|tropical|links]
Makes a world's own panel pictures from the art already in its pack: the terrain panel's buttons (Interface/...TerrainButtons.png)
and the building lots' pictures (Interface/... layout.png). Every pixel comes from the pack's own ground and sprites or is drawn here.
Missing sprites leave their cell empty and are listed.'''
import sys,os,json,math,glob
import numpy as np
from PIL import Image,ImageDraw,ImageFilter
P=sys.argv[1].rstrip('/')+'/gfx/'; T=['parkland','desert','tropical','links'].index(sys.argv[2] if len(sys.argv)>2 else 'parkland')
TEX=P+'Data/Textures/'+['Parkland','Desert','Tropical','Links'][T]+'/'
BL=[
 ['park/puttL1','park/parksnackL1','park/ProsL1','park/tenL1','park/buildDRL1','park/CartL1','park/marL1','park/HotelL1','park/airL1','park/clubL1'],
 ['desert/dputtL1','Desert/DESSnackL1','Desert/dproL1','Desert/spaL1','desert/dbuildDRL1','Desert/DESCartL1','Desert/HeliL1','Desert/DESHotelL1','Desert/DESCASL1','Desert/DESclubL1'],
 ['tropical/TropPuttingGL1','Tropical/TropSnackL1','tropical/TropProshopL1','tropical/TropSwimL1','tropical/TropDrivingRShopL1','tropical/TropCartL1','tropical/TropMarL1','Tropical/TropHotelL1','tropical/TROPthemeL1','tropical/TropclubL1'],
 ['links/PG_hutL1','links/Pub_SQ','links/Pro_shop','links/StableL1','links/DR_shop','links/Cart_garageL1','links/ChurchL1','links/HotelL1','links/CastleL1','links/clubL1']][T]
UP={'desert/dbuildDRL1':'desert/desDRL2house','Desert/HeliL1':'Desert/HelL2','Desert/DESHotelL1':'Desert/DESHoL2','Desert/dproL1':'Desert/desproL2','tropical/TropMarL1':'tropical/TropMarinaL2','links/Pub_SQ':'links/PubL2','links/Pro_shop':'links/Links_ProshopL2','links/DR_shop':'links/DRL2_shop'}
TREES=[['Trees/TreeMapleMedium','Trees/TreePineSpruceMed','Trees/TreePalmMed'],['Trees/Desert/JoshuaTree_Md','Trees/Desert/CactusA_Md','Trees/Desert/TallPalm_Med'],
 ['Trees/Tropic/TropicalBrush_Med','Trees/Tropic/Tree_Cerc/Cerc_Med','Trees/Desert/TallPalm_Med'],['Trees/TreeMapleMedium','Trees/Links/LinksPine_Med','Trees/Links/ScotsPine_Med']][T]
SIZE=[[(65,84),(62,70),(62,88)],[(75,74),(62,67),(65,104)],[(72,79),(62,81),(65,104)],[(67,84),(62,88),(67,76)]][T]
SHEET=['ParkLandTerrainButtons','DesertTerrainButtons','TropicalTerrainButtons','LinksTerrainButtons'][T]; LAY=['parklands layout','desert layout','trop layout','links layout'][T]
index={f[len(P):].lower():f for f in glob.glob(P+'**/*',recursive=True)}
def path(rel): return index.get(rel.lower())
def sprite(rel,frame=-1,view=0,shadow=True):
    '''one picture of a sheet over its own shadow, RGBA, cut to what is there; None without the file'''
    f=path('Flics/'+rel+'.png')
    if not f: return None
    j=json.load(open(path('Flics/'+rel+'.json'))); w,h=j['frame']; n=j.get('frames',1); fr=frame%n
    cut=lambda p:Image.open(p).convert('RGBA').crop((fr*w,view*h,fr*w+w,view*h+h))
    im=cut(f); s=path('Flics/'+rel+'Shadow.png')
    if shadow and s:
        a=cut(s).split()[3].point(lambda v:v*110//255); b=Image.new('RGBA',(w,h),(12,16,30,0)); b.putalpha(a); b.alpha_composite(im); im=b
    return im
def small(im,w,h):
    '''scaled to fit w x h, with a hard edge as the game's own sheets have'''
    b=im.getbbox(); im=im.crop(b); k=min(w/im.width,h/im.height,1); s=(max(1,round(im.width*k)),max(1,round(im.height*k)))
    p=np.asarray(im).astype(float); p[...,:3]*=p[...,3:]/255; ch=[np.asarray(Image.fromarray(p[...,i].astype(np.float32)).resize(s,Image.LANCZOS)) for i in range(4)]
    a=ch[3]; o=np.stack([np.clip(c/np.maximum(a,1)*255,0,255) for c in ch[:3]]+[np.where(a>110,255,0)],-1).astype(np.uint8); return Image.fromarray(o)
def grey(p): l=p[...,:3]@[.3,.59,.11]/255; return np.stack([28+190*l,38+195*l,78+165*l],-1)
def recol(im,f):
    p=np.asarray(im.convert('RGBA')).astype(float); p[...,:3]=np.clip(f(p),0,255); return Image.fromarray(p.astype(np.uint8))
# ---- the ground, seen as a button
def tex(*names):
    for n in names:
        f=path((TEX+n+'A0001.png')[len(P):]) if n!='Tee' else path((TEX+'TeeA0023.png')[len(P):])
        if f: return np.asarray(Image.open(f).convert('RGB')).astype(float)
    return np.full((64,64,3),(90,140,60),float)
S=4; W,H=62,54; yy,xx=np.mgrid[0:H*S,0:W*S]; X=(xx+.5)/S-31; Y=(yy+.5)/S-23.5
U=(X/30+Y/20.5)/2; V=(-X/30+Y/20.5)/2                   # -.5 to .5 over the tile
def box(r,c): q=lambda t:np.maximum(np.abs(t)-(r-c),0); return np.hypot(q(U),q(V))-c                     # a rounded square's signed distance
rng=np.random.default_rng(5); nz=Image.fromarray((rng.random((4,4))*255).astype(np.uint8)).resize((64,64),Image.BICUBIC); NZ=np.asarray(nz).astype(float)/255-.5
def at(t): return t[np.clip(((V+.5)*64).astype(int),0,63),np.clip(((U+.5)*64).astype(int),0,63)]
def button(inner,shape,rim,hover=False,off=False):
    base=at(tex('Rough')); n=at(NZ); d=box(.47,.13)
    c=base.copy()
    if inner is not None:
        m={'pad':box(.385,.16),'blob':np.minimum(np.hypot((U+.10)/1.15,(V-.10))-.225,np.hypot((U-.10),(V+.12)/1.1)-.215)+n*.05,'all':box(.41,.12)+n*.05,'none':box(.6,.1)}[shape]
        c=np.where((m<0)[...,None],at(inner),c); e=np.exp(-(m/.018)**2)[...,None]; c=c*(1-.38*e)
    lit=np.clip((-U-V)*1.1,-1,1); k=np.exp(-((d+.045)/.03)**2)*(.42 if hover else .16); c=c*(1+(lit*k*2)[...,None]); c=c*(1+.1*lit[...,None]) if hover else c
    if off: c=grey(c)
    line=np.array(rim if rim is not None else (26,34,74),float); band=(d>-.012)&(d<.03); c=np.where((d>-.012)[...,None],line,c)
    if rim is not None: c=np.where(((d>-.05)&(d<.01))[...,None],np.array(rim,float)*(1+.18*lit[...,None]),c); c=np.where((d>=.01)[...,None],(70,58,40),c)
    if inner is TEE:
        for q in(-20,20):
            r=np.hypot(X-q,Y); c=np.where((r<2.2)[...,None],np.array((176,186,226) if off else (232,44,30),float)*(1.25-.25*r[...,None]),c)
    # the panel's own pillar the tile lies on: a pale top, the left side lit and the right in shade
    top=np.abs(X)/38+np.abs(Y)/25.5<1; side=(Y>0)&(np.abs(X)/38+(np.abs(Y)-7.5)/25.5<1)
    pil=np.where((X<0)[...,None],np.where(top[...,None],(140,140,186),(170,170,200)),np.where(top[...,None],(166,166,200),(122,122,146))).astype(float)
    pil=np.where((side&~top&(np.abs(X)<1.2))[...,None],(146,146,172),pil); sh=np.clip(1-np.abs(d-.03)/.05,0,1)*(Y>0); pil=pil*(1-.3*sh[...,None])
    out=np.where((d<.03)[...,None],c,pil); a=np.where(top|side|(d<.03),255,0)
    im=Image.fromarray(np.dstack([np.clip(out,0,255),a]).astype(np.uint8)).resize((W,H),Image.BOX); p=np.array(im); p[...,3]=np.where(p[...,3]>127,255,0); return Image.fromarray(p)
TEE=tex('Tee')
GOLD=(255,196,24)
def states(inner,shape): return [button(inner,shape,None),button(inner,shape,None,hover=True),button(inner,shape,GOLD),button(inner,shape,None,off=True)]
SL=[('tee','all'),(('PuttingGreen',),'pad'),(('SandBunker1',),'blob'),(None,'none'),(('GrassBunker',),'pad'),(('Ravine',),'all'),(('WaterMiddle','WaterDeep'),'blob'),(('Fairway',),'pad'),(('FirmFairway',),'pad'),(('DeepRough',),'all'),(('GrassySand',),'all'),(('Brush',),'all'),(('Rock',),'all')]
out=Image.new('RGBA',(800,600),(0,0,0,0)); miss=[]
for k,(n,shape) in enumerate(SL):
    for s,im in enumerate(states(TEE if n=='tee' else tex(*n) if n else None,shape)): out.paste(im,((248 if k>6 else 0)+s*62,(k%7)*54))
soil=tex('Woods','DeepRough')
for r,(rel,(w,h)) in enumerate(zip(TREES,SIZE)):
    t=sprite(rel)
    if t is None: miss.append(rel); continue
    b=button(soil,'blob',None); tr=small(t,w-2,h-22)
    for s,im in enumerate((b,button(soil,'blob',None,hover=True),button(soil,'blob',GOLD))):
        c=Image.new('RGBA',(w,h),(0,0,0,0)); c.alpha_composite(im,(0,h-54)); c.alpha_composite(tr,(max(0,min(w-tr.width,31-round(tr.width*.42))),h-54+27-tr.height+2)); out.paste(c,(520+80*s,150*r))
for s in range(4):
    c=Image.new('RGBA',(24*S,36*S),(0,0,0,0)); d=ImageDraw.Draw(c); d.rectangle([3*S,3*S,5*S,34*S],fill=(236,236,240,255)); d.rectangle([4.4*S,3*S,5*S,34*S],fill=(150,150,170,255)); d.polygon([(5*S,3*S),(14*S,5*S),(13*S,11*S),(5*S,10*S)],fill=(214,26,30,255)); d.line([(5*S,10*S),(13*S,11*S)],fill=(120,10,20,255),width=S)
    c=c.resize((24,36),Image.BOX); p=np.array(c); p[...,3]=np.where(p[...,3]>120,255,0); c=Image.fromarray(p); out.paste(recol(c,grey) if s==3 else c,(62*s,498))
os.makedirs(P+'Interface',exist_ok=True); 
def key(im): b=Image.new('RGB',im.size,(248,0,248)); b.paste(im.convert('RGB'),(0,0),im.split()[3].point(lambda v:255 if v>110 else 0)); return b  # a hard edge: a soft one lets the key colour through as a pink fringe
key(out).save(P+'Interface/'+SHEET+'.png')
# ---- the lots
lay=Image.new('RGBA',(751,812),(0,0,0,0))
def lawn(w):
    '''a putting green on its lot'''
    f=6; g=Image.new('RGBA',(w*f,int(w*.62)*f)); d=ImageDraw.Draw(g); h=g.height; cx,cy=w*f/2,h*.47; p=lambda k,o=0:[(cx,cy-k*h*.46+o),(cx+k*w*f*.49,cy+o),(cx,cy+k*h*.46+o),(cx-k*w*f*.49,cy+o)]
    d.polygon(p(1,f*2.4),fill=(70,84,46,255)); d.polygon(p(1),fill=(104,152,64,255)); d.polygon(p(.86),fill=(150,206,96,255))
    for x,y in((-.2,.02),(.16,-.16),(.2,.2)): X_,Y_=cx+x*w*f,cy+y*h; d.line([(X_,Y_),(X_,Y_-11*f)],fill=(240,240,240,255),width=f); d.polygon([(X_,Y_-11*f),(X_+6*f,Y_-9*f),(X_,Y_-7*f)],fill=(214,26,30,255))
    return g.resize((w,int(w*.62)),Image.LANCZOS)
for i,rel in enumerate(BL):
    for lv in(1,2):
        r=rel if lv==1 else UP.get(rel,rel.replace('L1','L2')); im=sprite('bldgs/'+r)
        if im is None and lv==2: im=sprite('bldgs/'+rel)
        if im is None:
            miss.append('bldgs/'+r); continue
        c=Image.new('RGBA',(75,100),(0,0,0,0))
        if i==0: l=lawn(66); c.alpha_composite(l,(5,100-l.height-2)); h=small(im,34 if lv==1 else 38,40); c.alpha_composite(h,(2,100-l.height//2-h.height+6))
        elif i==4:
            h=small(im,46,46); c.alpha_composite(h,(3,54)); base=path('Flics/bldgs/park/plat_topDRL1.png') if T==0 else None
            l=lawn(24)
            for x,y in([(48,56)] if lv==1 else [(48,50),(50,68)]): c.alpha_composite(l,(x,y))
            if base: q=small(sprite('bldgs/park/plat_topDRL1'),24,20); [c.alpha_composite(q,p) for p in([(38,80)] if lv==1 else [(32,82),(44,86)])]
        else: h=small(im,72 if i in(3,5,6,7,8,9) else 60,74); c.alpha_composite(h,((75-h.width)//2,98-h.height))
        for y,f in(((0,grey),(200,None),(400,lambda p:p[...,:3]*.82)) if lv==1 else((100,grey),(300,None),(500,lambda p:p[...,:3]*.82))): lay.paste(recol(c,f) if f else c,(75*i,y))
key(lay).save(P+'Interface/'+LAY+'.png'); print('made',SHEET,LAY,'missing:',miss)
