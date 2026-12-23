from PIL import Image,ImageDraw
import numpy as np,math
S=8;N=44
def b(lit):
    n=N*S; y,x=np.mgrid[0:n,0:n]+.5; r=20*S; c=n/2; q=np.hypot(x-c,y-c)/r; z=np.sqrt(np.clip(1-q*q,0,1)); l=np.clip((-(x-c)/r*.45-(y-c)/r*.6+z*.66),0,1)
    lo,hi=((22,24,84),(150,152,232)) if not lit else ((30,60,160),(206,216,255)); o=np.array(lo)+(np.array(hi)-np.array(lo))*l[...,None]**1.3; ring=(q>.84); o[ring]=o[ring]*.0+np.array((206,196,166) if not lit else (250,240,206))*(.55+.5*l[ring][:,None]); a=np.clip((1-q)*r/S+.5,0,1)*255
    im=Image.fromarray(np.dstack([np.clip(o,0,255),a]).astype(np.uint8)); d=ImageDraw.Draw(im)
    def arrow(col,dx):
        # an arrow round a globe: an arc with a head
        d.arc([c-11*S+dx,c-7*S+dx,c+11*S+dx,c+9*S+dx],20,250,fill=col,width=int(4.2*S)); ex,ey=c+10.4*S+dx,c+3.2*S+dx; d.polygon([(ex-7*S,ey-1*S),(ex+5.6*S,ey+2.5*S),(ex+.8*S,ey-9*S)],fill=col)
    arrow((20,20,60,255),1.2*S); arrow((255,252,236,255),0); return im.resize((N,N),Image.LANCZOS)
c=Image.new('RGBA',(N*2,N)); c.paste(b(0),(0,0)); c.paste(b(1),(N,0)); c.save('out/btn.png')
A='../../crates/simgolf/assets/'
c.save(A+'world_turn.webp',lossless=True)
for n in('globe','globe_free'): Image.open('out/'+n+'.png').save(A+{'globe':'world_east','globe_free':'world_east_free'}[n]+'.webp',quality=92,method=6)
