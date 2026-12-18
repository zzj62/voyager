from PIL import Image,ImageDraw
from reportlab.pdfgen.canvas import Canvas
from pathlib import Path
import os
root=Path("target/samples")
root.mkdir(exist_ok=True,parents=True)
for label,w,h in [("12",4000,3000),("24",6000,4000),("48",8000,6000),("4K",3840,2160),("8K",7680,4320),("large",7600,5000)]:
 p=root/label;p.mkdir(exist_ok=True)
 i=Image.effect_noise((w,h),45).convert('RGB')
 i.save(p/('photo.bmp' if label=='large' else 'photo.jpg'),quality=92)
i=Image.new('RGBA',(1200,900));ImageDraw.Draw(i).ellipse((60,60,780,780),fill='#00bafa99');i.save(root/'alpha.png')
i.convert('P').save(root/'anim.gif',save_all=True,append_images=[Image.new('P',i.size,23)],duration=200,loop=0)
for n in (1,100,500,2000):
 c=Canvas(str(root/f'{n}.pdf'))
 for j in range(n):
  c.setFillColorRGB(.05,.25,.6);c.setFont("Helvetica-Bold",30);c.drawString(50,720,"Vista Previa");c.setFont("Helvetica",16);c.drawString(50,660,f"Página {j+1} de {n}");c.showPage()
 c.save()
p=root/'folder';p.mkdir(exist_ok=True)
for j in range(10000):
 f=p/f'{j:05}.png'
 if not f.exists():
  if j%500==0 or j<1500:f.write_bytes((root/'alpha.png').read_bytes())
  else:os.link(p/f'{j//500*500:05}.png',f)


