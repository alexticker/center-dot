#Requires -Version 7.4
# Keep the UIA driver and its Gallery window off the input desktop.
param(
    [string]$Binary = (Join-Path $PSScriptRoot '../../../target/debug/examples/gallery.exe'),
    [switch]$AllSamples,
    [switch]$PerformanceOnly,
    [switch]$NativeTests,
    [Parameter(DontShow)][string]$WorkerDesktop
)
$ErrorActionPreference = 'Stop'
if ($WorkerDesktop) {
    if ($WorkerDesktop -notmatch '^Gallery-[a-f0-9]{32}$') { throw 'Invalid worker desktop' }
    $report = Join-Path ([IO.Path]::GetTempPath()) $WorkerDesktop 'result.txt'
    try {
        Add-Type -Path (Join-Path $PSScriptRoot 'GalleryDesktop.cs')
        [GalleryDesktop]::AssertPrivate($WorkerDesktop, 0)
        "UIA worker PID $PID verified on non-input desktop $WorkerDesktop" | Out-File -LiteralPath $report
        if ($NativeTests) {
            $env:FLUENT_UI_NATIVE_REPORT = $report
            $tests = [GalleryDesktop]::StartOnDesktop($WorkerDesktop, $Binary,
                '--ignored', '--test-threads=1', 'platform::tests::', 'platform::uia::tests::native_window_', 'platform::window::native::tests::native_window_', 'draw::presenter::tests::native_window_')
            $peak = 0L
            while (!$tests.WaitForExit(80)) {
                $tests.Refresh()
                if (!$tests.HasExited) { $peak = [Math]::Max($peak, $tests.PeakWorkingSet64) }
            }
            "Native test process peak working set $peak bytes" | Out-File -LiteralPath $report -Append
            if ($tests.ExitCode) { throw "Native window tests exited with status $($tests.ExitCode)" }
            'Native window tests passed' | Out-File -LiteralPath $report -Append
            exit 0
        }
        $options = @{
            Binary = $Binary
            AllSamples = $AllSamples
            PerformanceOnly = $PerformanceOnly
            TestDesktop = $WorkerDesktop
        }
        & (Join-Path $PSScriptRoot 'gallery.ps1') @options | Out-File -LiteralPath $report -Append
    } catch {
        "$_ $($_.ScriptStackTrace)" | Out-File -LiteralPath $report -Append
        exit 1
    }
    exit 0
}

$exe = (Resolve-Path -LiteralPath $Binary).Path
Add-Type -Path (Join-Path $PSScriptRoot 'GalleryDesktop.cs')
$desktop = 'Gallery-' + [guid]::NewGuid().ToString('N')
$profileDir = Join-Path ([IO.Path]::GetTempPath()) $desktop
$report = Join-Path $profileDir 'result.txt'
$null = New-Item -ItemType Directory -Path $profileDir
$passed = $false
try {
    $arguments = @('-NoLogo', '-NoProfile', '-NonInteractive', '-File', $PSCommandPath,
        '-WorkerDesktop', $desktop, '-Binary', $exe)
    if ($AllSamples) { $arguments += '-AllSamples' }
    if ($PerformanceOnly) { $arguments += '-PerformanceOnly' }
    if ($NativeTests) { $arguments += '-NativeTests' }
    $status = -1
    [GalleryDesktop]::Run($desktop, (Join-Path $PSHOME 'pwsh.exe'), $arguments, [ref]$status)
    if ($status -ne 0) { throw "Isolated Gallery worker exited with status $status" }
    if (![IO.File]::Exists($report)) { throw 'Missing test results' }
    $passed = $true
} finally {
    try {
        if ([IO.File]::Exists($report)) {
            Get-Content -LiteralPath $report
            Remove-Item -LiteralPath $report
        }
        $dataDir = Join-Path $profileDir 'FluentUiGallery'
        if ([IO.Directory]::Exists($dataDir)) {
            # Gallery saves through a per-process temporary file before renaming it.
            Get-ChildItem -LiteralPath $dataDir -File | Where-Object {
                $_.Name -match '^(?:library(?:\.txt|\.\d+\.tmp)|performance-\d+\.csv)\z'
            } | ForEach-Object { Remove-Item -LiteralPath $_.FullName }
            [IO.Directory]::Delete($dataDir)
        }
        [IO.Directory]::Delete($profileDir)
    } catch {
        if ($passed) { throw }
        Write-Warning "Could not clean up $profileDir. $_"
    }
}
