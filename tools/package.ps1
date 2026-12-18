param([ValidateSet("release","full","thin")]$Profile="release")
$ErrorActionPreference="Stop"
# Keep local profile and checkout paths out of the shipped binaries.
$previous=$env:CARGO_ENCODED_RUSTFLAGS
$flags=@("--remap-path-prefix=$PWD=/voyager","--remap-path-prefix=$env:USERPROFILE=/build")
if($previous){$flags=@($previous)+$flags}elseif($env:RUSTFLAGS){$flags=@($env:RUSTFLAGS -split ' ')+$flags}
$env:CARGO_ENCODED_RUSTFLAGS=$flags -join [char]31
try {
cargo build --locked --profile $Profile
if ($LASTEXITCODE) {throw "Error de compilación"}
cargo build --locked --release --manifest-path codecs/Cargo.toml
if ($LASTEXITCODE) {throw "Error de códecs"}
} finally { $env:CARGO_ENCODED_RUSTFLAGS=$previous }
$dll=Get-FileHash -LiteralPath 'dist/pdfium.dll'
if ($dll.Hash -ne '42D87F68957D745CE9377DFB1D8D63691E19082A7EC29FF421D22779D3142B29'){throw 'PDFium no coincide'}
Copy-Item -LiteralPath "target/$Profile/voyager.exe" -Destination 'dist/voyager.exe' -Force
Copy-Item -LiteralPath 'codecs/target/release/vista-codecs.exe' -Destination 'dist' -Force
Copy-Item -LiteralPath 'dist/vista-codecs.exe','dist/pdfium.dll' -Destination "target/$Profile" -Force
Compress-Archive -LiteralPath dist/PDFium-Licenses -DestinationPath dist/PDFium-Licenses.zip -Force
python tools/licenses.py
if ($LASTEXITCODE) {throw "Error de licencias"}
python tools/bundle.py
if($LASTEXITCODE){throw 'Error de empaquetado'}
Expand-Archive -LiteralPath 'dist/voyager.zip' -DestinationPath 'target/portátil' -Force
