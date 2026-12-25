# Presses keys together the way a keyboard does, to test the hotkey. Takes Windows key codes.
param([Parameter(ValueFromRemainingArguments)][int[]]$Keys)
Add-Type -Namespace Hub -Name Keyboard -MemberDefinition '[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, System.UIntPtr extra);'
foreach ($key in $Keys) { [Hub.Keyboard]::keybd_event($key, 0, 0, [UIntPtr]::Zero) }
Start-Sleep -Milliseconds 60
[array]::Reverse($Keys)
foreach ($key in $Keys) { [Hub.Keyboard]::keybd_event($key, 0, 2, [UIntPtr]::Zero) }
