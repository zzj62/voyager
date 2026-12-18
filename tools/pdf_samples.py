from pathlib import Path
from reportlab.pdfgen.canvas import Canvas
p=Path("target/samples/pdf-tests")
p.mkdir(parents=True,exist_ok=True)
for password in (None,"prueba"):
 c=Canvas(str(p/("protected.pdf" if password else "index.pdf")),encrypt=password)
 for i in range(3):
  c.bookmarkPage(str(i))
  c.addOutlineEntry("Sección "+str(i+1),str(i))
  c.drawString(40,700,"Documento de prueba "+str(i+1))
  c.showPage()
 c.save()

from PIL import Image
import struct
(p/"test.svg").write_text('<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32"><rect width="32" height="32" fill="#ff0000"/></svg>')
im=Image.new("RGBA",(32,32),"red")
im.save(p/"test.webp",lossless=True)
im.save(p/"test.apng",format="PNG",save_all=True,append_images=[Image.new("RGBA",(32,32),"blue")],duration=150)
(p/"test.psd").write_bytes(struct.pack(">4sH6xHIIHH12xH",b"8BPS",1,3,32,32,8,3,0)+bytes([255])*1024+bytes(2048))
