# Starts the built app with its own settings and test files, checks it, and closes it.
# -Online also downloads videos. -FirstStart checks only the first start, with the real 170 MB download.
# -Voice checks only the voice page. The speaker then plays the part of VB-CABLE.
# -Keyboard checks only the keyboard page, with a file in place of a keyboard.
param([string]$Exe = "$PSScriptRoot\..\src-tauri\target\release\armori-hub.exe", [switch]$Online, [switch]$FirstStart, [switch]$Voice, [switch]$Keyboard)
$root = Split-Path $PSScriptRoot
$bin = "$root\src-tauri\bin"
$in = "$root\test-data\in"
$data = if ($FirstStart) { "$root\test-data\first-start" } else { "$root\test-data" }
$out = "$data\out"
foreach ($folder in $in, "$data\shots") { New-Item -ItemType Directory -Force $folder | Out-Null }
foreach ($old in $out, "$data\tools") { if (Test-Path $old) { Remove-Item $old -Recurse -Force } }
if (-not (Test-Path "$in\long.mp4")) {
  $ffmpeg = "$bin\ffmpeg.exe"
  & $ffmpeg -v error -y -f lavfi -i testsrc2=size=1280x720:rate=30:duration=3 -f lavfi -i sine=duration=3 -pix_fmt yuv420p "$in\clip.mp4"
  & $ffmpeg -v error -y -f lavfi -i sine=duration=3 "$in\song.wav"
  & $ffmpeg -v error -y -f lavfi -i testsrc2=size=1200x800 -frames:v 1 "$in\photo one.png"
  & $ffmpeg -v error -y -f lavfi -i testsrc2=size=1920x1080:rate=30:duration=90 -preset ultrafast -pix_fmt yuv420p "$in\long.mp4"
  'just text' | Out-File "$in\notes.txt"
}
if (-not $FirstStart) {
  # The same programs the app would download, so most checks need no internet.
  Copy-Item $bin "$data\tools" -Recurse
}
[IO.File]::WriteAllText("$data\settings.json", (@{ folder = $out } | ConvertTo-Json))
$env:ARMORI_HUB_DATA_DIR = $data
$env:WEBVIEW2_USER_DATA_FOLDER = "$data\webview"
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9444'
$env:YTM_TEST_PORT = '9444'
if ($Voice) {
  $env:ARMORI_HUB_CABLE = 'Speakers'
  $code = 0
  $after = @()
  foreach ($round in 'first', 'again') {
    $app = Start-Process $Exe -PassThru
    node "$PSScriptRoot\check_voice.mjs" $in "$data\shots" $round @after | Tee-Object -Variable lines
    if ($LASTEXITCODE) { $code = 1 }
    if ($lines -match '^mic before:.* muted$') { $after = @('leave-muted') }
    $app.Kill() # closing would ask about the mic, which stays muted until the second round is over
    [void]$app.WaitForExit(8000)
  }
  Remove-Item Env:ARMORI_HUB_CABLE
  exit $code
}
if ($Keyboard) {
  $env:ARMORI_HUB_KEYBOARD = "$data\keyboard.json"
  if (Test-Path $env:ARMORI_HUB_KEYBOARD) { Remove-Item $env:ARMORI_HUB_KEYBOARD }
  $app = Start-Process $Exe -PassThru
  node "$PSScriptRoot\check_keyboard.mjs" $env:ARMORI_HUB_KEYBOARD "$data\shots"
  $code = $LASTEXITCODE
  Remove-Item Env:ARMORI_HUB_KEYBOARD
  $app.Kill()
  exit $code
}
$app = Start-Process $Exe -PassThru
$extra = @()
if ($Online) { $extra += '--online' }
if ($FirstStart) { $extra += '--first-start' }
node "$PSScriptRoot\check_app.mjs" $in $out "$data\shots" @extra | Tee-Object -Variable lines
$code = $LASTEXITCODE
Get-ChildItem $out | Select-Object Name, Length | Format-Table -AutoSize

# The X only hides the window. The icon by the clock brings it back, and also quits.
function Use-App { try { & "$PSScriptRoot\tray.ps1" $app.Id @args } catch { "$_" } }
function Show-Check([string]$Name, $Good) {
  if ($Good) { "PASS  $Name" } else { "FAIL  $Name"; $script:code = 1 }
}
[void](Use-App close)
Show-Check 'the first X explains the icon by the clock' ((Use-App answer 'Got it') -eq 'ok')
Start-Sleep 1
Show-Check 'the X hides the window and the app stays open' (-not $app.HasExited -and -not (Use-App visible))
[void](Use-App click)
Start-Sleep 1
Show-Check 'a click on the icon brings it back' ((Use-App visible) -eq $true)
[void](Use-App close)
Start-Sleep 1
Show-Check 'the second X hides it without a question' (-not $app.HasExited -and -not (Use-App visible))
[void](Start-Process $Exe -PassThru).WaitForExit(8000)
Start-Sleep 1
Show-Check 'opening the app again shows the same window' (-not $app.HasExited -and (Use-App visible) -eq $true)
[void](Use-App close)
Start-Sleep 1
Show-Check 'the icon has a Quit' ((Use-App quit) -eq 'ok')
if (-not $FirstStart) {
  # The check left the mic muted, so the app must ask about it, also when it was hidden.
  $answer = if ($lines -match '^mic before:.* muted$') { 'Keep it muted' } else { 'Unmute and close' }
  Show-Check "asks about the muted mic. Answer: $answer" ((Use-App answer $answer) -eq 'ok')
}
Show-Check 'Quit really closes the app' $app.WaitForExit(8000)
if (-not $app.HasExited) { $app.Kill(); 'The mic may still be muted. Unmute it in Windows.' }
exit $code
