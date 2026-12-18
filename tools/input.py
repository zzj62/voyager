import ctypes as c,subprocess,time,os,statistics
from ctypes import wintypes as wt
from pathlib import Path
import sys
u=c.windll.user32;u.SetProcessDPIAware()
log=Path("target/input.csv")
log.write_text("")
p=subprocess.Popen(["target/"+(sys.argv[1] if len(sys.argv)>1 else "release")+"/voyager.exe","target/samples/folder/00000.png"],env=dict(os.environ,VP_LOG=str(log)))
handles=[]
def find(h,l):
 pid=wt.DWORD()
 u.GetWindowThreadProcessId(h,c.byref(pid))
 if pid.value==p.pid and u.IsWindowVisible(h):handles.append(h)
 return True
try:
 time.sleep(1.6)
 u.EnumWindows(c.WINFUNCTYPE(c.c_bool,wt.HWND,wt.LPARAM)(find),0)
 h=handles[0]
 for name,keys in [('arrow',[39,37]*30),('zoom',[187,189]*30)]:
  log.write_text('')
  for key in keys:
   u.PostMessageW(h,256,key,0)
   time.sleep(.045)
  text=log.read_text()
  Path(name+'.csv').write_text(text)
  for event in ('input','frame'):
   data=sorted(int(row.split(',')[1])/1000 for row in text.splitlines() if row.startswith(event+','))
   print(name,event,len(data),[data[round((len(data)-1)*q)] for q in (.5,.95,.99)])
 for x in (105,810):
  u.PostMessageW(h,513,1,30*65536+x)
  u.PostMessageW(h,514,0,30*65536+x)
  time.sleep(.55)

finally:p.terminate();p.wait()
