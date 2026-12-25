# Checks the updater for real: installs an old version, lets it update itself, and uninstalls it again.
# The copy is named "Armori Hub Test" and has its own folders, so your own Armori Hub stays as it is.
# -Build makes the two installers first (about 8 minutes). Needed once, and after changes to the updater.
param([switch]$Build)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$work = "$root\test-data\update"
$name = 'Armori Hub Test'
$exe = "$env:LOCALAPPDATA\$name\armori-hub-test.exe"
$data = "$env:LOCALAPPDATA\local.armorihub.test"
$settings = "$env:APPDATA\local.armorihub.test"
foreach ($folder in $work, "$root\test-data\shots") { New-Item -ItemType Directory -Force $folder | Out-Null }

if ($Build) {
  $env:TAURI_SIGNING_PRIVATE_KEY = "$env:USERPROFILE\.tauri\armori-hub.key"
  $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ''
  Set-Location $root
  foreach ($round in @{ file = 'old'; version = '0.0.1' }, @{ file = 'new'; version = '0.0.2' }) {
    $config = @{
      productName = $name
      mainBinaryName = 'armori-hub-test'
      identifier = 'local.armorihub.test'
      version = $round.version
      plugins = @{ updater = @{ endpoints = @('http://127.0.0.1:9445/latest.json'); dangerousInsecureTransportProtocol = $true } }
      bundle = @{ createUpdaterArtifacts = $true }
    }
    [IO.File]::WriteAllText("$work\config.json", ($config | ConvertTo-Json -Depth 5))
    # cmd keeps the normal progress lines of the build from looking like errors.
    cmd /c "npm.cmd run tauri build -- --ci --config test-data/update/config.json 2>&1"
    if ($LASTEXITCODE) { throw 'The build failed' }
    $built = "$root\src-tauri\target\release\bundle\nsis\${name}_$($round.version)_x64-setup.exe"
    Move-Item $built "$work\$($round.file).exe" -Force
    Move-Item "$built.sig" "$work\$($round.file).exe.sig" -Force
  }
}

$env:ARMORI_HUB_DATA_DIR = $null # with this set, the app does not update
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9444'
$env:YTM_TEST_PORT = '9444'
$code = 1
try {
  Start-Process "$work\old.exe" '/S' -Wait
  Copy-Item "$root\src-tauri\bin" "$data\tools" -Recurse -Force # or else it downloads 170 MB
  node "$PSScriptRoot\check_update.mjs" $work $exe "$root\test-data\shots"
  $code = $LASTEXITCODE
} finally {
  Get-Process armori-hub-test -ErrorAction SilentlyContinue | Stop-Process -Force
  Start-Sleep 1
  $uninstall = "$env:LOCALAPPDATA\$name\uninstall.exe"
  if (Test-Path $uninstall) { Start-Process $uninstall '/S' -Wait; Start-Sleep 3 }
  "tools gone after uninstalling: $(-not (Test-Path "$data\tools"))"
  foreach ($folder in $data, $settings) { if (Test-Path $folder) { Remove-Item $folder -Recurse -Force } }
  "the test copy is gone: $(-not (Test-Path (Split-Path $exe)))"
}
exit $code
