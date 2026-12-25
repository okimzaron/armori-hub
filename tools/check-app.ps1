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
  foreach ($name in 'ffmpeg-9.1', 'node-24.20.0', 'yt-dlp') { New-Item -ItemType File "$data\tools\$name.ok" | Out-Null }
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

[void]$app.CloseMainWindow()
if (-not $FirstStart) {
  # The check left the mic muted, so the app must ask about it.
  Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
  Add-Type -Namespace Native -Name Buttons -MemberDefinition '[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);'
  $answer = if ($lines -match '^mic before:.* muted$') { 'Keep it muted' } else { 'Unmute and close' }
  $named = New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::NameProperty), $answer
  $ours = New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::ProcessIdProperty), $app.Id
  $button = $null
  for ($i = 0; $i -lt 20 -and -not $button; $i++) {
    Start-Sleep -Milliseconds 250
    foreach ($window in [Windows.Automation.AutomationElement]::RootElement.FindAll('Children', $ours)) {
      if (-not $button) { $button = $window.FindFirst('Descendants', $named) }
    }
  }
  if ($button) {
    "PASS  asks about the muted mic. Answer: $answer"
    $bmClick = 0x00F5
    [void][Native.Buttons]::PostMessage($button.Current.NativeWindowHandle, $bmClick, 0, 0)
  } else { "FAIL  no question about the muted mic"; $code = 1 }
}
"closes by itself: $($app.WaitForExit(8000))"
if (-not $app.HasExited) { $app.Kill(); $code = 1; "The mic may still be muted. Unmute it in Windows." }
exit $code
