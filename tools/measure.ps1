$ErrorActionPreference='Stop'
foreach($profile in 'release','full'){
 cargo build --locked --offline --profile $profile
 if($LASTEXITCODE){throw 'Error de compilación'}
 Copy-Item -LiteralPath 'dist/vista-codecs.exe','dist/pdfium.dll' -Destination "target/$profile" -Force
}
Remove-Item Env:VP_SYSTEM_PDF -ErrorAction SilentlyContinue
python tools/bench.py results.csv release full
if($LASTEXITCODE){throw 'Error de medición'}
$env:VP_SYSTEM_PDF=1
try{python tools/bench.py windows-pdf.csv full}finally{Remove-Item Env:VP_SYSTEM_PDF}
python tools/input.py full

$env:VP_REPEAT='1'
try {python tools/bench.py repeats.csv full} finally {Remove-Item Env:VP_REPEAT}
