import subprocess,json,zipfile
from pathlib import Path
seen=set()
with zipfile.ZipFile("dist/Codecs-Licenses.zip","w",zipfile.ZIP_DEFLATED,strict_timestamps=False) as z:
 for path in ["Cargo.toml","codecs/Cargo.toml"]:
  crates=json.loads(subprocess.check_output(["cargo","metadata","--format-version","1","--locked","--offline","--filter-platform","x86_64-pc-windows-msvc","--manifest-path",path]))
  for item in crates["packages"]:
   name=item["name"]+"-"+item["version"]
   if not item["source"] or name in seen:continue
   seen.add(name)
   folder=Path(item["manifest_path"]).parent
   z.writestr(name+"/INFO.txt",str(item["license"])+"\n"+str(item["repository"])+"\n"+str(item["authors"]))
   for file in folder.iterdir():
    if file.name.upper().startswith(("LICENSE","LICENCE","COPYING","NOTICE","AUTHORS")) and file.is_file():z.write(file,name+"/"+file.name)


