param([switch]$Desinstalar)
$ErrorActionPreference='Stop'
$root=Join-Path $env:LOCALAPPDATA 'Programs\voyager'
$exe=Join-Path $root 'voyager.exe'
$classes='Software\Classes'
$imageId='Voyager.VistaPrevia.Image'
$pdfId='Voyager.VistaPrevia.PDF'
$caps='Software\VoyagerVistaPrevia\Capabilities'
$apps='Software\RegisteredApplications'
$entry='Software\Microsoft\Windows\CurrentVersion\Uninstall\VoyagerVistaPrevia'
$appKey="$classes\Applications\voyager.exe"
$images='.jpg .jpeg .jpe .jfif .jif .jfi .png .apng .bmp .dib .gif .ico .tif .tiff .webp .svg .psd .wdp .hdp .jxr .avif .heic .heif .hif .3fr .ari .arw .bay .cr2 .cr3 .crw .dcs .dcr .drf .dng .erf .fff .iiq .k25 .kdc .mef .mos .mrw .nef .nrw .orf .ori .pef .raf .raw .rw2 .rwl .sr2 .srf .srw .x3f'.Split(' ')
$videoId='Voyager.Video'
$videos='.mp4 .m4v .mov .mkv .avi .wmv .webm .mpg .mpeg .3gp .3g2 .m2ts .mts .asf'.Split(' ')
$extensions=$images+$videos+@('.pdf')
$links=@([Environment]::GetFolderPath('Programs'),[Environment]::GetFolderPath('DesktopDirectory'))
$files='voyager.exe','pdfium.dll','vista-codecs.exe','PDFium-Licenses.zip','Codecs-Licenses.zip','Instalar.ps1'
$hk=[Microsoft.Win32.Registry]::CurrentUser
function Set-VistaValue($key,$name,$value){
 $reg=$hk.CreateSubKey($key)
 try{$reg.SetValue($name,$value)}finally{$reg.Close()}
}
function Remove-VistaValue($key,$name){
 $reg=$hk.OpenSubKey($key,$true)
 if($reg){try{$reg.DeleteValue($name,$false)}finally{$reg.Close()}}
}
function Update-VistaShell {
 if(-not ('VistaShellNotify' -as [type])){
 Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public class VistaShellNotify { [DllImport("shell32.dll")] public static extern void SHChangeNotify(int id, int flags, IntPtr a, IntPtr b); }'
 }
 [VistaShellNotify]::SHChangeNotify(0x08000000,0,[IntPtr]::Zero,[IntPtr]::Zero)
}
$shell=New-Object -ComObject WScript.Shell
if ($Desinstalar) {
 if(!(Test-Path -LiteralPath "HKCU:\$entry")){return}
 foreach($ext in $extensions){
 foreach($id in $imageId,$pdfId,$videoId){Remove-VistaValue "$classes\$ext\OpenWithProgids" $id}}
 Remove-VistaValue $apps 'voyager'
 foreach($key in "$classes\$imageId","$classes\$pdfId","$classes\$videoId",$appKey,'Software\VoyagerVistaPrevia',$entry){$hk.DeleteSubKeyTree($key,$false)}
 foreach($dir in $links){$file=Join-Path $dir 'voyager.lnk'
 if((Test-Path -LiteralPath $file) -and $shell.CreateShortcut($file).TargetPath -eq $exe){Remove-Item -LiteralPath $file}}
 foreach($name in $files){$owned=Join-Path $root $name
 if(Test-Path -LiteralPath $owned){Remove-Item -LiteralPath $owned}}
 if((Test-Path -LiteralPath $root) -and !(Get-ChildItem -LiteralPath $root -Force)){Remove-Item -LiteralPath $root}
 Update-VistaShell
 return
}
foreach($name in $files){if(!(Test-Path -LiteralPath (Join-Path $PSScriptRoot $name))){throw "Falta $name"}}
New-Item -ItemType Directory -Force -Path $root|Out-Null
if($PSScriptRoot -ne $root){foreach($name in $files){Copy-Item -LiteralPath (Join-Path $PSScriptRoot $name) -Destination $root -Force}}
$icon='"'+$exe+'",0'
$command='"'+$exe+'" "%1"'
foreach($key in "$classes\$imageId","$classes\$pdfId","$classes\$videoId",$appKey){
 Set-VistaValue "$key\shell\open\command" '' $command
 Set-VistaValue "$key\DefaultIcon" '' $icon
 Set-VistaValue "$key\Application" 'ApplicationName' 'voyager'
 Set-VistaValue "$key\Application" 'ApplicationIcon' $icon
 Set-VistaValue "$key\shell\open" 'MultiSelectModel' 'Document'
}
Set-VistaValue "$classes\$imageId" '' 'Imagen'
Set-VistaValue "$classes\$pdfId" '' 'Documento PDF'
Set-VistaValue "$classes\$videoId" '' 'Vídeo'
Set-VistaValue $appKey 'FriendlyAppName' 'voyager'
Set-VistaValue $caps 'ApplicationName' 'voyager'
Set-VistaValue $caps 'ApplicationDescription' 'Visor de imágenes, vídeos y documentos PDF'
Set-VistaValue $caps 'ApplicationIcon' $icon
foreach($ext in $extensions){
 $id=if($ext -eq '.pdf'){$pdfId}elseif($videos -contains $ext){$videoId}else{$imageId}
 Set-VistaValue "$classes\$ext\OpenWithProgids" $id ''
 Set-VistaValue "$caps\FileAssociations" $ext $id
 Set-VistaValue "$appKey\SupportedTypes" $ext ''
}
Set-VistaValue $apps 'voyager' $caps
Set-VistaValue $entry 'DisplayName' 'voyager'
Set-VistaValue $entry 'DisplayVersion' '0.3.1'
Set-VistaValue $entry 'DisplayIcon' $icon
Set-VistaValue $entry 'InstallLocation' $root
Set-VistaValue $entry 'UninstallString' ('"'+$env:SystemRoot+'\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -WindowStyle Hidden -File "'+$root+'\Instalar.ps1" -Desinstalar')
Set-VistaValue $entry 'NoModify' 1
Set-VistaValue $entry 'NoRepair' 1
foreach($dir in $links){
 $file=Join-Path $dir 'voyager.lnk'
 $shortcut=$shell.CreateShortcut($file)
 if(!(Test-Path -LiteralPath $file) -or $shortcut.TargetPath -eq $exe){
 $shortcut.TargetPath=$exe;$shortcut.WorkingDirectory=$root;$shortcut.IconLocation="$exe,0";$shortcut.Description='Abrir imágenes, vídeos y documentos PDF';$shortcut.Save()}
}

# Conserva los ProgID anteriores para mantener las elecciones de Windows.
$oldRoot=Join-Path $env:LOCALAPPDATA 'Programs\Vista Previa'
$oldExe=Join-Path $oldRoot 'Vista Previa.exe'
$oldKey="$classes\Applications\Vista Previa.exe"
if ((Test-Path -LiteralPath "HKCU:\$oldKey\shell\open\command") -and (Get-Item -LiteralPath "HKCU:\$oldKey\shell\open\command").GetValue('') -eq ('"'+$oldExe+'" "%1"')){
 foreach($dir in $links){
  $oldLink=Join-Path $dir 'Vista Previa.lnk'
  if((Test-Path -LiteralPath $oldLink) -and $shell.CreateShortcut($oldLink).TargetPath -eq $oldExe){Remove-Item -LiteralPath $oldLink}
 }
 Remove-VistaValue $apps 'Vista Previa'
 $hk.DeleteSubKeyTree($oldKey,$false)
 foreach($name in $files){
  $oldFile=Join-Path $oldRoot ($name -replace '^voyager\.exe$','Vista Previa.exe')
  if(Test-Path -LiteralPath $oldFile){Remove-Item -LiteralPath $oldFile}
 }
 if((Test-Path -LiteralPath $oldRoot) -and !(Get-ChildItem -LiteralPath $oldRoot -Force)){Remove-Item -LiteralPath $oldRoot}
}
Update-VistaShell
