from PIL import Image,ImageDraw
from math import hypot,sin,cos,atan2
N=1024
im=Image.new('RGBA',(N,N))
d=ImageDraw.Draw(im)
for i in range(20,68):
 k=(i-20)/48
 d.rounded_rectangle((i,i,N-i-1,N-i-1),232-i+20,tuple(int(c*(1-k)+b*k) for c,b in zip((103,77,104),(13,9,23))))
for j in range(90,940):
 for i in range(60,964):
  x,y=(i-512)/452,(j-512)/452
  r=hypot(x,y)
  a=atan2(y,x)
  upper=-.39*(1-x*x)-.14*abs(x)
  lower=.39*(1-x*x)-.14*abs(x)
  if upper<y<lower:
   if r>.365:
    k=min(1,(y-upper)*3+.27)*(1-.55*abs(x))
    c=(255,75+160*k,73+148*k)
   elif r>.319:c=(21,3,14)
   else:
    k=min(1,(.33-r)*8)*(.84+.09*cos(117*a)+.06*sin(71*a+r*18))
    c=(94+161*k,5+55*k,27+19*k)
    if abs(x)<.081*(1-(y/.302)**2):c=(9,2,14)
    if hypot(x+.103,y+.134)<.046 or hypot(x+.171,y+.072)<.018:c=(255,247,233)
   im.putpixel((i,j),tuple(map(int,c)))
  elif abs(x)<.88 and abs(y-upper+.10)<.026*(1-abs(x)/.88):
   im.putpixel((i,j),(215,41,57))
im=im.resize((256,256),Image.Resampling.LANCZOS)
im.save("voyager.ico",sizes=[(n,n) for n in (16,20,24,32,40,48,64,96,128,256)])
im.save('target/eye.png')
from pathlib import Path
Path('src/eye.bgra').write_bytes(im.resize((128,128),Image.Resampling.LANCZOS).convert('RGBa').tobytes('raw','BGRa'))
