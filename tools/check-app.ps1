# Starts the built app with its own settings and test files, checks it, and closes it.
param([string]$Exe = "$PSScriptRoot\..\src-tauri\target\release\armori-hub.exe", [switch]$Online)
$root = Split-Path $PSScriptRoot
$data = "$root\test-data"
$ffmpeg = "$root\src-tauri\bin\ffmpeg.exe"
$out = "$data\out"
foreach ($folder in "$data\in", "$data\shots") { New-Item -ItemType Directory -Force $folder | Out-Null }
if (Test-Path $out) { Remove-Item $out -Recurse -Force }
if (-not (Test-Path "$data\in\long.mp4")) {
  & $ffmpeg -v error -y -f lavfi -i testsrc2=size=1280x720:rate=30:duration=3 -f lavfi -i sine=duration=3 -pix_fmt yuv420p "$data\in\clip.mp4"
  & $ffmpeg -v error -y -f lavfi -i sine=duration=3 "$data\in\song.wav"
  & $ffmpeg -v error -y -f lavfi -i testsrc2=size=1200x800 -frames:v 1 "$data\in\photo one.png"
  & $ffmpeg -v error -y -f lavfi -i testsrc2=size=1920x1080:rate=30:duration=90 -preset ultrafast -pix_fmt yuv420p "$data\in\long.mp4"
  'just text' | Out-File "$data\in\notes.txt"
}
[IO.File]::WriteAllText("$data\settings.json", (@{ folder = $out } | ConvertTo-Json))
$env:ARMORI_HUB_DATA_DIR = $data
$env:WEBVIEW2_USER_DATA_FOLDER = "$data\webview"
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9444'
$env:YTM_TEST_PORT = '9444'
$app = Start-Process $Exe -PassThru
$extra = @(); if ($Online) { $extra += '--online' }
node "$PSScriptRoot\check_app.mjs" "$data\in" $out "$data\shots" @extra
$code = $LASTEXITCODE
Get-ChildItem $out | Select-Object Name, Length | Format-Table -AutoSize
[void]$app.CloseMainWindow()
"closes by itself: $($app.WaitForExit(8000))"
if (-not $app.HasExited) { $app.Kill() }
exit $code
