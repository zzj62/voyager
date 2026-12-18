from pathlib import Path
import imageio_ffmpeg, subprocess, shutil
folder = Path("target/movies")
folder.mkdir(exist_ok=True, parents=True)
first = folder / "Vídeo 01.mp4"
subprocess.run([imageio_ffmpeg.get_ffmpeg_exe(), "-loglevel", "error", "-f", "lavfi", "-i", "testsrc2=size=640x360:rate=24:duration=8", "-f", "lavfi", "-i", "anullsrc=r=44100:cl=stereo", "-shortest", "-c:v", "libx264", "-preset", "ultrafast", "-c:a", "aac", "-y", first], check=True)
shutil.copyfile(first, folder / "Vídeo 02.mp4")
