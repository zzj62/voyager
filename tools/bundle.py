from pathlib import Path
import zipfile
base=['README.md','MEDICIONES.md'] + [str(p) for p in sorted(Path('docs').iterdir()) if p.suffix in ('.md','.png')]
files=['voyager.exe','Instalar.ps1','vista-codecs.exe','pdfium.dll','PDFium-Licenses.zip','Codecs-Licenses.zip']
def bundle(path,items):
 with zipfile.ZipFile(path,'w',zipfile.ZIP_DEFLATED,compresslevel=9,strict_timestamps=False)as z:
  for item,name in items:z.write(item,name)
 with zipfile.ZipFile(path) as z:assert z.testzip() is None
bundle('dist/voyager.zip',[(Path('dist')/item,item)for item in files]+[(item,item) for item in base])
sources=[Path(n)for n in base+['.gitignore','.gitattributes','Cargo.toml','Cargo.lock','build.rs','voyager.ico','codecs/Cargo.toml','codecs/Cargo.lock','dist/Instalar.ps1','dist/pdfium.dll']]
for d in ['src','tools','codecs/src','dist/PDFium-Licenses']:
 sources.extend(p for p in Path(d).rglob('*') if p.is_file()and '__pycache__' not in p.parts)
bundle('dist/voyager - fuentes.zip',[(p,p) for p in sources])
