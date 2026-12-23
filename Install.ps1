param([switch]$AssociateMd)
$ErrorActionPreference = 'Stop'
$folder = Join-Path $env:LOCALAPPDATA 'Programs\MD Opener'
$exe = Join-Path $folder 'md-opener.exe'
$source = Join-Path $PSScriptRoot 'md-opener.exe'
if (!(Test-Path -LiteralPath $source)) { throw 'Run Install.ps1 from the extracted release folder.' }
New-Item -ItemType Directory -Force -Path $folder | Out-Null
foreach ($name in 'md-opener.exe', 'WebView2Loader.dll') {
    $file = Join-Path $PSScriptRoot $name
    if (Test-Path -LiteralPath $file) { Copy-Item -LiteralPath $file -Destination $folder -Force }
}
$shortcutPath = Join-Path ([Environment]::GetFolderPath('Programs')) 'MD Opener.lnk'
$shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($shortcutPath)
$shortcut.TargetPath = $exe
$shortcut.WorkingDirectory = $folder
$shortcut.IconLocation = "$exe,0"
$shortcut.Save()

function Set-ReaderRegistration([string]$key, [string]$name, [string]$value) {
    $entry = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey("Software\$key")
    try { $entry.SetValue($name, $value) } finally { $entry.Dispose() }
}
$type = 'MDOpener.Markdown'
$cap = 'MD Opener\Capabilities'
Set-ReaderRegistration "Classes\$type" '' 'Markdown document'
Set-ReaderRegistration "Classes\$type\DefaultIcon" '' ('"{0}",0' -f $exe)
Set-ReaderRegistration "Classes\$type\shell\open\command" '' ('"{0}" "%1"' -f $exe)
Set-ReaderRegistration "Classes\.md\OpenWithProgids" $type ''
Set-ReaderRegistration $cap 'ApplicationName' 'MD Opener'
Set-ReaderRegistration $cap 'ApplicationDescription' 'Read and edit local Markdown files'
Set-ReaderRegistration "$cap\FileAssociations" '.md' $type
Set-ReaderRegistration 'RegisteredApplications' 'MD Opener' "Software\$cap"
if ($AssociateMd) {
    Set-ReaderRegistration 'Classes\.md' '' $type
}
Add-Type -Namespace MDOpener -Name Shell -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("shell32.dll")]
public static extern void SHChangeNotify(int change, uint flags, IntPtr a, IntPtr b);
'@
[MDOpener.Shell]::SHChangeNotify(0x08000000, 0, [IntPtr]::Zero, [IntPtr]::Zero)
Write-Output "Installed $exe"
