# Launch the CI candidate without installing it or modifying Windows startup.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Executable)
$ErrorActionPreference = 'Stop'
$exe = Get-Item -LiteralPath $Executable
if ($exe.PSIsContainer -or $exe.Name -ne 'pixelpulse.exe') {
    throw 'Select the extracted CI candidate pixelpulse.exe.'
}
if (Get-Process -Name pixelpulse -ErrorAction SilentlyContinue) {
    throw 'Exit all running PixelPulse instances normally before starting LocalTest.'
}
if (-not $env:USERPROFILE) { throw 'USERPROFILE is unavailable.' }
$profile = Join-Path $env:USERPROFILE '.pixelpulse-localtest\webview2'
New-Item -ItemType Directory -Path $profile -Force | Out-Null
$start = New-Object System.Diagnostics.ProcessStartInfo
$start.FileName = $exe.FullName
$start.WorkingDirectory = $exe.DirectoryName
$start.UseShellExecute = $false
$start.Arguments = '--local-test'
$start.EnvironmentVariables['WEBVIEW2_USER_DATA_FOLDER'] = $profile
$process = [System.Diagnostics.Process]::Start($start)
if (-not $process) { throw 'Unable to start LocalTest.' }
Write-Host "LocalTest PID: $($process.Id); profile: $profile"
