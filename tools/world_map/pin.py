'''python3 pin.py LAT LON : the map_x, map_y of a place on the eastern side of the world map's globe (z must be over about 0.15)'''
import math,sys
la0,lo0,t,R=math.radians(2),math.radians(82),math.radians(-12),192
la,lo=math.radians(float(sys.argv[1])),math.radians(float(sys.argv[2]))-lo0
x=math.cos(la)*math.sin(lo); y=math.sin(la)*math.cos(la0)-math.cos(la)*math.sin(la0)*math.cos(lo); z=math.sin(la)*math.sin(la0)+math.cos(la)*math.cos(la0)*math.cos(lo)
x,y=x*math.cos(t)-y*math.sin(t),x*math.sin(t)+y*math.cos(t); print('map_x =',round(204+R*x),' map_y =',round(308-R*y),' z =',round(z,2),'' if z>.15 else 'TOO FAR ROUND: pick another place')
