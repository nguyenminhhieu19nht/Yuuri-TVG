param([switch]$OfflineVi, [switch]$WithLuna, [switch]$Browser)
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
$dist=Join-Path $root 'dist'
[void][IO.Directory]::CreateDirectory($dist)
$binary=Join-Path $dist 'YuuriTVG.exe'
if($WithLuna -and !(Test-Path "$dist\LunaTranslator_x64")) {
    $zip=Join-Path ([IO.Path]::GetTempPath()) ('luna-'+[guid]::NewGuid()+'.zip')
    try {
        Invoke-WebRequest -UseBasicParsing -Uri 'https://github.com/HIllya51/LunaTranslator/releases/download/v12.1.4.9/LunaTranslator_x64.zip' -OutFile $zip
        if ((Get-FileHash $zip).Hash -ne '95b49233c79fad4b702687f3a1f66afc9b0ed52bf2e28aa009c5c4d082e3c956') {throw 'Luna SHA-256 mismatch'}
        Expand-Archive -LiteralPath $zip -DestinationPath $dist
    } finally {Remove-Item $zip -ErrorAction SilentlyContinue}
}
if($OfflineVi){
    if(!(Test-Path "$dist\engine\python.txt")){throw 'Run python scripts/setup-offline.py first'}
    $cfg=Join-Path $env:APPDATA 'YuuriTVG\config.json'
    if(!(Test-Path $cfg)){
        [void][IO.Directory]::CreateDirectory((Split-Path $cfg -Parent))
        [IO.File]::WriteAllText($cfg,'{"language":"vi","provider":"opus","source":"en","target":"vi"}')
    }
}
Copy-Item -LiteralPath "$root\target\release\YuuriTVG.exe" -Destination $binary
if($Browser) {
    python "$root\scripts\browser.py"
    if($LASTEXITCODE -ne 0){throw 'Browser registration failed'}
}
foreach($arg in '--smoke','--create-shortcut') {
    $app=Start-Process $binary -ArgumentList $arg -Wait -PassThru
    if($app.ExitCode -ne 0){throw "Failed $arg"}
}
$shortcut=Join-Path ([Environment]::GetFolderPath('Desktop')) 'YuuriTVG.lnk'
$link=(New-Object -ComObject WScript.Shell).CreateShortcut($shortcut)
if($link.TargetPath -ne $binary){throw 'Shortcut target mismatch'}
$link | Select-Object FullName, TargetPath, Arguments
