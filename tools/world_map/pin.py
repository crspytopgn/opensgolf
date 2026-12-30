'''python3 pin.py LAT LON : the map_x, map_y of a place on the world map's globe, on the side the packs' properties are on (Europe and Africa to
Australia) or, where it is out of sight there, on the side of the Americas (a property with americas = true). z should be over about 0.15'''
import math,sys
def pin(side):
    la0,lo0,t,R=math.radians(2),math.radians(side),math.radians(-12),192
    la,lo=math.radians(float(sys.argv[1])),math.radians(float(sys.argv[2]))-lo0
    x=math.cos(la)*math.sin(lo); y=math.sin(la)*math.cos(la0)-math.cos(la)*math.sin(la0)*math.cos(lo); z=math.sin(la)*math.sin(la0)+math.cos(la)*math.cos(la0)*math.cos(lo)
    x,y=x*math.cos(t)-y*math.sin(t),x*math.sin(t)+y*math.cos(t); return round(204+R*x),round(308-R*y),round(z,2)
east,west=pin(82),pin(-88); a=west[2]>east[2]; x,y,z=west if a else east
print('map_x =',x,' map_y =',y,' americas = true' if a else '',' z =',z,'' if z>.15 else 'TOO FAR ROUND: pick another place')
