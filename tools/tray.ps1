# Uses the app like you do, for the checks: its X, its icon by the clock, and the buttons of its questions.
# Usage: tray.ps1 <process id> close | click | quit | visible | answer <button>
# Prints "ok", or for "visible" True or False.
param([int]$Id, [string]$Do, [string]$Button)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type -Namespace Native -Name Window -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr w, IntPtr l);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string type, string title);
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
'@
$ui = [Windows.Automation.AutomationElement]

# Also finds hidden windows. Windows calls every menu "#32768".
function Find-Window([string]$Type) {
  for ($i = 0; $i -lt 24; $i++) {
    $window = [IntPtr]::Zero
    do {
      $window = [Native.Window]::FindWindowEx([IntPtr]::Zero, $window, $Type, [NullString]::Value)
      $owner = 0
      [void][Native.Window]::GetWindowThreadProcessId($window, [ref]$owner)
      if ($owner -eq $Id) { return $window }
    } while ($window -ne [IntPtr]::Zero)
    Start-Sleep -Milliseconds 250
  }
  throw "The app has no $Type."
}

# The app gets the same message from Windows when you click its icon.
function Send-IconClick([int]$Click) {
  [void][Native.Window]::PostMessage((Find-Window 'tray_icon_app'), 6002, [IntPtr]::Zero, [IntPtr]$Click)
}

# Looks for up to 6 seconds in all windows of the app.
function Find-Control([string]$Name) {
  $named = New-Object Windows.Automation.PropertyCondition $ui::NameProperty, $Name
  $ours = New-Object Windows.Automation.PropertyCondition $ui::ProcessIdProperty, $Id
  for ($i = 0; $i -lt 24; $i++) {
    Start-Sleep -Milliseconds 250
    foreach ($window in $ui::RootElement.FindAll('Children', $ours)) {
      $found = $window.FindFirst('Descendants', $named)
      if ($found) { return $found }
    }
  }
  throw "There is no '$Name'."
}

switch ($Do) {
  'visible' { return [Native.Window]::IsWindowVisible((Find-Window 'Tauri Window')) }
  'close' { [void](Get-Process -Id $Id).CloseMainWindow() }
  'click' { Send-IconClick 0x0202 }
  'quit' {
    Send-IconClick 0x0205
    [void](Find-Window '#32768')
    # Windows does not name the items for other programs, so this uses keys: up to the last one, then Enter.
    foreach ($key in 0x26, 0x0D) {
      Start-Sleep -Milliseconds 300
      [void][Native.Window]::PostMessage((Find-Window 'tray_icon_app'), 0x0100, [IntPtr]$key, [IntPtr]::Zero)
    }
  }
  'answer' {
    $bmClick = 0x00F5
    [void][Native.Window]::PostMessage((Find-Control $Button).Current.NativeWindowHandle, $bmClick, [IntPtr]::Zero, [IntPtr]::Zero)
  }
  default { throw "Unknown: $Do" }
}
'ok'
