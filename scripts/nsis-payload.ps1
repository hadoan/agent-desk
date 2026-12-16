# Host only. Read one NSIS entry through a binary pipe, without executing the
# installer or writing archive-controlled paths. Only inspect trusted builds.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Desktop,
    [Parameter(Mandatory)][string]$Installer
)
$ErrorActionPreference='Stop'
$bytes=[IO.File]::ReadAllBytes($Desktop)
# The Tauri bundler patches this marker when making an NSIS package and
# restores it in the standalone executable. Reject every other difference.
$marker='__TAURI_BUNDLE_TYPE_VAR_UNK'
$ascii=[Text.Encoding]::ASCII.GetString($bytes)
$offset=$ascii.IndexOf($marker,[StringComparison]::Ordinal)
if ($offset -lt 0 -or $ascii.LastIndexOf($marker,[StringComparison]::Ordinal) -ne $offset) {
    throw 'Expected one Tauri bundle marker in the standalone executable'
}
[Text.Encoding]::ASCII.GetBytes('NSS').CopyTo($bytes,($offset+$marker.Length-3))
$sha=[Security.Cryptography.SHA256]::Create()
$process=New-Object Diagnostics.Process
try {
    $expected=[BitConverter]::ToString($sha.ComputeHash($bytes)).Replace('-','')
    $process.StartInfo.FileName=(Get-Command 7z.exe -CommandType Application | Select-Object -First 1).Source
    $process.StartInfo.UseShellExecute=$false
    $process.StartInfo.CreateNoWindow=$true
    $process.StartInfo.RedirectStandardOutput=$true
    $process.StartInfo.Arguments='x -so -bd -- "'+(Get-Item -LiteralPath $Installer).FullName+'" agentdesk-desktop.exe'
    if (!$process.Start()) {throw 'Cannot start 7-Zip'}
    $actual=[BitConverter]::ToString($sha.ComputeHash($process.StandardOutput.BaseStream)).Replace('-','')
    $process.WaitForExit()
    if ($process.ExitCode -ne 0 -or $actual -cne $expected) {
        throw 'NSIS desktop payload does not match the reviewed build'
    }
    $actual
} finally {
    $process.Dispose()
    $sha.Dispose()
}
