# Reads Windows' last-input clock (GetLastInputInfo) every -Every seconds
# for -Seconds seconds, or until -StopFile exists, and prints one line per
# reading: "<unix time, s> <idle, s>". Read-only: it makes no input. The
# guard of the desktop runs (scripts/run-desk.sh) feeds the lines to
# own_input_track (scripts/own-input.sh); -Seconds 0 reads once.
param([double]$Seconds = 0, [double]$Every = 0.5, [string]$StopFile = '')
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class IdleClock {
  [StructLayout(LayoutKind.Sequential)] struct L { public uint cb; public uint t; }
  [DllImport("user32.dll")] static extern bool GetLastInputInfo(ref L l);
  public static double Seconds() { var l = new L(); l.cb = 8; GetLastInputInfo(ref l); return ((uint)Environment.TickCount - l.t) / 1000.0; }
}
'@
$inv = [Globalization.CultureInfo]::InvariantCulture
$until = (Get-Date).AddSeconds($Seconds)
while ($true) {
  $now = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() / 1000.0
  [Console]::Out.WriteLine([string]::Format($inv, "{0:F1} {1:F1}", $now, [IdleClock]::Seconds()))
  [Console]::Out.Flush()
  if ($StopFile -ne '' -and (Test-Path -LiteralPath $StopFile)) { break }
  if ((Get-Date) -ge $until) { break }
  Start-Sleep -Milliseconds ([int]($Every * 1000))
}
