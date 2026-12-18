# El visor compuesto usa un DIB propio. PrintWindow puede devolver una imagen negra.
import subprocess
subprocess.run(['cargo','test','--locked','--release','interface','--','--ignored','--test-threads=1'],check=True)
