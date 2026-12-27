$ErrorActionPreference = "Stop"

$makensis = Get-ChildItem -Path "$env:LOCALAPPDATA\dev-tools\nsis" -Recurse -Filter "makensis.exe" -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty FullName
if (-not $makensis) {
    $makensis = (Get-Command "makensis.exe" -ErrorAction SilentlyContinue).Source
}
if (-not $makensis) {
    throw "未找到 makensis.exe，请先安装 NSIS 3"
}

$outDir = "d:\copytool\dist-installer"
New-Item -ItemType Directory -Force -Path $outDir | Out-Null

& $makensis /INPUTCHARSET UTF8 "d:\copytool\installer\copytool.nsi"
if ($LASTEXITCODE -ne 0) {
    throw "NSIS 打包失败，退出码: $LASTEXITCODE"
}

Get-Item "d:\copytool\dist-installer\CopyTool_1.1.0_x64_Setup.exe" | Select-Object FullName, Length, LastWriteTime
