[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$PackagePath
)

$ErrorActionPreference = 'Stop'
# A disposable hosted runner is the only supported execution environment.
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'This probe is restricted to a disposable GitHub-hosted runner.'
}
$identity = 'PixelPulse.LocalTest'
$publisher = 'CN=PixelPulse Local Test'
if (Get-AppxPackage -Name $identity) { throw 'Unexpected pre-existing test package.' }
$source = Get-Item -LiteralPath $PackagePath
if ($source.Name -notmatch '^PixelPulse\.LocalTest-\d+\.\d+\.\d+\.0-x64\.msix$') {
    throw 'Only an explicitly named LocalTest x64 package may be signed.'
}
$sdk = Get-ChildItem -LiteralPath (Join-Path ${env:ProgramFiles(x86)} 'Windows Kits/10/bin') -Directory |
    Where-Object { $_.Name -match '^\d+\.\d+\.\d+\.\d+$' } |
    Sort-Object { [version]$_.Name } -Descending |
    Where-Object { Test-Path -LiteralPath (Join-Path $_.FullName 'x64/signtool.exe') } |
    Select-Object -First 1
if (-not $sdk) { throw 'Windows SDK SignTool unavailable.' }
$signTool = Join-Path $sdk.FullName 'x64/signtool.exe'
$work = Join-Path $env:RUNNER_TEMP ('pixelpulse-smoke-' + [guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $work
$signed = Join-Path $work $source.Name
$cer = Join-Path $work 'test.cer'
$certificate = $null
$installed = $null
$appProcessId = 0
try {
    Copy-Item -LiteralPath $source.FullName -Destination $signed
    # Never export the private key or sign the distribution artifact.
    $certificate = New-SelfSignedCertificate -Type CodeSigningCert -Subject $publisher -CertStoreLocation 'Cert:\CurrentUser\My' -KeyExportPolicy NonExportable -HashAlgorithm SHA256 -NotAfter (Get-Date).AddDays(1)
    $null = Export-Certificate -Cert $certificate -FilePath $cer
    $null = Import-Certificate -FilePath $cer -CertStoreLocation 'Cert:\LocalMachine\TrustedPeople'
    & $signTool sign /fd SHA256 /sha1 $certificate.Thumbprint $signed
    if ($LASTEXITCODE -ne 0) { throw 'Test package signing failed.' }
    & $signTool verify /pa /v $signed
    if ($LASTEXITCODE -ne 0) { throw 'Test signature verification failed.' }
    Write-Output 'SMOKE: signed package verified.'
    Add-AppxPackage -Path $signed
    $installed = Get-AppxPackage -Name $identity
    if (-not $installed -or $installed.Publisher -ne $publisher) { throw 'Test package identity could not be confirmed.' }
    Write-Output "SMOKE: installed $($installed.PackageFullName)"
    # Activate through the AppsFolder shell using the actual package identity.
    $aumid = "$($installed.PackageFamilyName)!PixelPulse"
    Start-Process -FilePath explorer.exe -ArgumentList "shell:AppsFolder\$aumid"
    $expectedPath = Join-Path $installed.InstallLocation 'pixelpulse.exe'
    for ($i = 0; $i -lt 20; $i++) {
        Start-Sleep -Seconds 1
        $candidate = Get-CimInstance Win32_Process -Filter "Name='pixelpulse.exe'" |
            Where-Object { $_.ExecutablePath -eq $expectedPath } | Select-Object -First 1
        if ($candidate) { $appProcessId = $candidate.ProcessId; break }
    }
    if (-not $appProcessId) { throw 'Packaged app did not launch in the runner session.' }
    Start-Sleep -Seconds 5
    $alive = Get-CimInstance Win32_Process -Filter "ProcessId=$appProcessId"
    if (-not $alive -or $alive.ExecutablePath -ne $expectedPath) { throw 'Packaged app exited during the observation interval.' }
    Write-Output 'SMOKE: installed executable launched and remained alive for five seconds.'
} finally {
    # Remove only the package and certificate created by this probe.
    $cleanupErrors = @()
    if ($installed) {
        try {
            $expectedPath = Join-Path $installed.InstallLocation 'pixelpulse.exe'
            Get-CimInstance Win32_Process -Filter "Name='pixelpulse.exe'" |
                Where-Object { $_.ExecutablePath -eq $expectedPath } |
                ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
            Remove-AppxPackage -Package $installed.PackageFullName
            if (Get-AppxPackage -Name $identity) { throw 'Test package remains registered.' }
            Write-Output 'SMOKE: test package removed.'
        } catch { $cleanupErrors += $_.Exception.Message }
    }
    if ($certificate) {
        foreach ($store in 'Cert:\LocalMachine\TrustedPeople', 'Cert:\CurrentUser\My') {
            try {
                $item = Join-Path $store $certificate.Thumbprint
                if (Test-Path -LiteralPath $item) { Remove-Item -LiteralPath $item -Force }
                if (Test-Path -LiteralPath $item) { throw 'Test certificate remains in store.' }
            } catch { $cleanupErrors += $_.Exception.Message }
        }
    }
    foreach ($file in $signed, $cer) {
        if (Test-Path -LiteralPath $file -PathType Leaf) { Remove-Item -LiteralPath $file -Force }
    }
    [IO.Directory]::Delete($work, $false)
    if ($cleanupErrors.Count) { throw ($cleanupErrors -join '; ') }
}
Write-Output 'SMOKE: completed; no trusted test certificate retained.'
