import os,subprocess,time,psutil,sys,csv,statistics
from pathlib import Path
root=Path("target/samples")
def run(profile,cpu,file):
 exe=Path("target")/profile/"voyager.exe"
 log=Path("target/measurement.csv")
 log.write_text("")
 env=dict(os.environ,VP_LOG=str(log));env.pop('VP_GPU',None)
 if not cpu:env['VP_GPU']='1'
 # Misma base QueryPerformanceCounter que el proceso hijo.
 start=time.perf_counter()
 p=subprocess.Popen([exe]+([file] if file else []),env=env)
 try:
  proc=psutil.Process(p.pid)
  events={}
  while time.perf_counter()-start<8:
   try: lines=log.read_text().splitlines()
   except PermissionError: continue
   for line in lines:
    if ',' in line:
     key,v=line.split(',')
     if v.isdigit() and key not in events:
      if key in ('show','content','quality','toolbar') :events[key]=int(v)/1000-start*1000
      else:events[key]=(time.perf_counter()-start)*1000
   if ('quality' in events and 'toolbar' in events) if file else 'frame' in events:break
   time.sleep(.001)
  idle=''
  if not file:
   time.sleep(.4);idle=proc.cpu_percent(1.5)
  mem=proc.memory_info()
  row=[profile,cpu,str(file),exe.stat().st_size,*[round(events.get(k,-1),2) for k in ('show','content','quality','toolbar')],round(mem.private/1048576,1),round(mem.rss/1048576,1),idle]
  print(*row,flush=True)
  return row
 finally:p.terminate();p.wait()
with open(sys.argv[1],'w',newline='') as f:
 out=csv.writer(f);out.writerow('profile,software,file,bytes,show_ms,content_ms,quality_ms,toolbar_ms,private_MiB,ws_MiB,idle_percent'.split(','))
 for profile in sys.argv[2:]:
  if os.environ.get("VP_REPEAT"):
   for name in ['2000.pdf','12/photo.jpg','alpha.png']:
    for _ in range(6):out.writerow(run(profile,1,root/name))
    f.flush()
   continue
  if os.environ.get("VP_SYSTEM_PDF"):
   for file in sorted(root.glob("*.pdf")):out.writerow(run(profile,1,file));f.flush()
   continue
  for cpu in [0,1]:
   for _ in range(6):out.writerow(run(profile,cpu,root/'alpha.png'))
   out.writerow(run(profile,cpu,None));f.flush()
  for file in sorted(root.glob('*.pdf'))+list(root.glob('*/*.jpg'))+[root/'large/photo.bmp',root/'anim.gif',root/'folder/00000.png']:
   out.writerow(run(profile,1,file));f.flush()

