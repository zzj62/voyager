from pathlib import Path
import subprocess,os,time,zipfile,psutil
folder=Path('target/portátil').resolve()
print([f.name for f in folder.iterdir()])
for name in ['2000.pdf','alpha.png','pdf-tests/test.svg','pdf-tests/test.psd','pdf-tests/test.webp','pdf-tests/test.apng']:
 log=folder/'smoke.log'
 log.write_text('')
 p=subprocess.Popen([folder/'voyager.exe',Path('target/samples',name).resolve()],cwd=folder,env=dict(os.environ,VP_LOG=str(log)))
 try:
  for i in range(120):
   time.sleep(.025)
   try: data=log.read_text()
   except PermissionError: continue
   if 'quality,' in data and 'toolbar,' in data:break
  assert p.poll()==None and 'quality,' in data and 'toolbar,' in data,(name,data)
  loaded=any(m.path.lower().endswith('pdfium.dll') for m in psutil.Process(p.pid).memory_maps())
  assert loaded==name.endswith('.pdf')
  print(name,'OK')
 finally:p.terminate();p.wait()
