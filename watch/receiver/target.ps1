$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class TalkisWatchTarget {
    [DllImport("user32.dll")]
    public static extern IntPtr GetForegroundWindow();
}
'@
$target = [TalkisWatchTarget]::GetForegroundWindow()
[Console]::WriteLine('ready')
[Console]::Out.Flush()
$line = [Console]::ReadLine()
if ([string]::IsNullOrEmpty($line)) { exit 0 }

# Input is always data; speech is never interpreted as a command or key sequence.
$text = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($line))
[Windows.Forms.Clipboard]::SetText($text)
if ($target -ne [IntPtr]::Zero -and $target -eq [TalkisWatchTarget]::GetForegroundWindow()) {
    [Windows.Forms.SendKeys]::SendWait('^v')
    [Console]::WriteLine('pasted')
} else {
    [Console]::WriteLine('clipboard')
}
