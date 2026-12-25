# Verify the actual island CSS in a Chromium engine, without changing Windows settings.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$browser = @(
    "$env:ProgramFiles\Google\Chrome\Application\chrome.exe"
    "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
) | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if (-not $browser) { throw 'Chromium browser not available for the motion test.' }
$temp = Join-Path ([IO.Path]::GetTempPath()) ('pixelpulse-motion-' + [guid]::NewGuid())
New-Item -ItemType Directory -Path $temp | Out-Null
try {
    $css = (Get-Content -Raw (Join-Path $root 'src/styles/window.css')) + "`n" +
        (Get-Content -Raw (Join-Path $root 'src/styles/accessibility.css'))
    $html = @"
<!doctype html><meta charset="utf-8"><style>$css</style>
<main id="island" data-mode="Expanded"><section id="details">Test</section></main>
<pre id="result">PENDING</pre>
<script>
const details = document.getElementById('details');
const state = () => {
  const style = getComputedStyle(details);
  return [style.animationName, style.animationDuration].join(' ');
};
const system = matchMedia('(prefers-reduced-motion: reduce)').matches;
const baseline = state();
document.documentElement.setAttribute('data-reduced-motion', '');
const reduced = state();
document.documentElement.removeAttribute('data-reduced-motion');
const restored = state();
const expected = system ? 'none 0s' : 'reveal 0.12s';
document.getElementById('result').textContent =
  (baseline === expected && reduced === 'none 0s' && restored === expected ? 'MOTION_PASS' : 'MOTION_FAIL') +
  ' system=' + system + '; baseline=' + baseline + '; reduced=' + reduced + '; restored=' + restored;
</script>
"@
    $page = Join-Path $temp 'motion.html'
    Set-Content -LiteralPath $page -Value $html -Encoding UTF8
    $uri = ([uri]$page).AbsoluteUri
    foreach ($system in @($false, $true)) {
        $profile = Join-Path $temp "profile-$system"
        $out = Join-Path $temp "stdout-$system.txt"
        $err = Join-Path $temp "stderr-$system.txt"
        $args = @('--headless=new', '--disable-gpu', '--disable-background-networking',
            '--no-first-run', '--no-default-browser-check', "--user-data-dir=`"$profile`"",
            '--dump-dom', "`"$uri`"")
        if ($system) { $args += '--force-prefers-reduced-motion' }
        $process = Start-Process -FilePath $browser -ArgumentList $args -WindowStyle Hidden -PassThru -RedirectStandardOutput $out -RedirectStandardError $err
        if (-not $process.WaitForExit(45000)) {
            Stop-Process -Id $process.Id -ErrorAction SilentlyContinue
            throw 'Chromium motion test timed out.'
        }
        $report = Get-Content -Raw -LiteralPath $out
        $expectedSystem = $system.ToString().ToLowerInvariant()
        if ($process.ExitCode -ne 0 -or -not ($report -match "<pre id=""result"">MOTION_PASS system=$expectedSystem;[^<]+")) {
            throw "Motion test failed ($system): exit=$($process.ExitCode) stderr=$(Get-Content -Raw -LiteralPath $err) stdout=$report"
        }
        Write-Host $Matches[0]
    }
} finally {
    # Unique temporary directory only; the normal browser profile is never used.
    $full = [IO.Path]::GetFullPath($temp)
    $tempRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
    if ($full.StartsWith($tempRoot, [StringComparison]::OrdinalIgnoreCase) -and
        (Split-Path $full -Leaf).StartsWith('pixelpulse-motion-')) {
        Remove-Item -LiteralPath $full -Recurse -Force -ErrorAction SilentlyContinue
    }
}
