#Requires -Version 7.4
# Run from any directory. Only the optional Gallery driver creates windows.
param([switch]$IncludeDesktop, [string]$LlvmBin)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$workspace = Split-Path -Parent $PSScriptRoot
$source = Join-Path $workspace 'crates'
$driver = Join-Path $source 'mica-gallery/tests/gallery-isolated.ps1'
$hostTriple = ((rustc -vV) -match '^host: ')[0].Substring(6)

function Find-LlvmTools {
    $bundled = Join-Path (rustc --print sysroot) "lib/rustlib/$hostTriple/bin"
    if (Test-Path "$bundled/llvm-cov.exe") { return $bundled }
    $command = Get-Command llvm-cov.exe -ErrorAction SilentlyContinue
    if ($command) { return (Split-Path $command.Source) }
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio/Installer/vswhere.exe'
    if (Test-Path $vswhere) {
        $tool = & $vswhere -products '*' -find 'VC\Tools\Llvm\x64\bin\llvm-cov.exe' | Select-Object -First 1
        if ($tool) { return (Split-Path $tool) }
    }
    throw 'Supply -LlvmBin or install the rustup llvm-tools-preview component.'
}
if (!$LlvmBin) { $LlvmBin = Find-LlvmTools }
$LlvmBin = (Resolve-Path -LiteralPath $LlvmBin).Path
$profdata = Join-Path $LlvmBin 'llvm-profdata.exe'
$llvmCov = Join-Path $LlvmBin 'llvm-cov.exe'

# Rustfmt puts the closing brace at the item's indentation. Keep production
# functions after an inline test module, and fail if this convention changes.
function Get-TestLines([string]$Path) {
    $lines = [IO.File]::ReadAllLines($Path)
    $skip = [Collections.Generic.HashSet[int]]::new()
    for ($i = 0; $i -lt $lines.Length; $i++) {
        if ($lines[$i].Trim() -ne '#[cfg(test)]') { continue }
        $start = $i + 1
        $i++
        # Test-only fault injection adds fields and derived enums. Functions
        # can also have multiline argument lists after rustfmt.
        while ($i -lt $lines.Length -and $lines[$i].TrimStart().StartsWith('#[')) { $i++ }
        if ($lines[$i] -match '\bfn\s+\w+\(') {
            while ($i -lt $lines.Length -and $lines[$i] -notmatch '[{;]$') { $i++ }
        }
        if ($i -ge $lines.Length) { throw "Missing test item at $Path line $start" }
        if ($lines[$i].EndsWith('{')) {
            $end = [regex]::Match($lines[$i], '^\s*').Value + '}'
            while ($i -lt $lines.Length -and $lines[$i] -ne $end) { $i++ }
        } elseif (!$lines[$i].EndsWith(';') -and !$lines[$i].EndsWith(',')) {
            throw "Unsupported test item at $Path line $start"
        }
        if ($i -ge $lines.Length) { throw "Unclosed test item at $Path line $start" }
        $skip.UnionWith([int[]]($start..($i + 1)))
    }
    return ,$skip
}

function Measure-Suite([string]$Name, [string[]]$Profiles) {
    $profile = Join-Path $out "$Name.profdata"
    $lcov = Join-Path $out "$Name.lcov"
    & $profdata merge -sparse @Profiles -o $profile
    & $llvmCov export "-instr-profile=$profile" @objects -format=lcov '--ignore-filename-regex=(\.cargo|rustc[/\\]|rustup[/\\])' > $lcov
    $rows = foreach ($line in [IO.File]::ReadLines($lcov)) {
        if ($line.StartsWith('SF:')) {
            $file = [IO.Path]::GetRelativePath($source, $line.Substring(3)).Replace('\','/')
            $include = $file -match '^mica-(core|fluent)/src/' -and $file -notmatch '(^|/)(\.\.|tests)(/|\.rs$)' -and ![IO.Path]::IsPathRooted($file)
            if ($include) {
                $skip = Get-TestLines $line.Substring(3)
                $hits = 0
                $total = 0
            }
        } elseif ($include -and $line -match '^DA:(\d+),(\d+)') {
            if (!$skip.Contains([int]$Matches[1])) {
                $total++
                if ([long]$Matches[2] -gt 0) { $hits++ }
            }
        } elseif ($include -and $line -eq 'end_of_record' -and $total) {
            [pscustomobject]@{ File=$file; Covered=$hits; Lines=$total; Percent=[math]::Round(100*$hits/$total, 2) }
        }
    }
    if (!$rows) { throw "No library line counts in $lcov" }
    $rows | Sort-Object Percent | Export-Csv "$out/$Name.csv"
    $covered = ($rows | Measure-Object Covered -Sum).Sum
    $count = ($rows | Measure-Object Lines -Sum).Sum
    Write-Host ('{0,-12} {1}/{2} lines ({3:F2}%)' -f $Name,$covered,$count,(100*$covered/$count))
}

$target = Join-Path $workspace 'target/mica-coverage'
$out = Join-Path $target ([guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $out
$saved = $env:RUSTFLAGS, $env:CARGO_ENCODED_RUSTFLAGS, $env:LLVM_PROFILE_FILE
Push-Location $workspace
try {
    $env:CARGO_ENCODED_RUSTFLAGS = $null
    $env:RUSTFLAGS = '-C instrument-coverage'
    $env:LLVM_PROFILE_FILE = "$out/build-%p-%m.profraw"
    $common = @('--locked','--target',$hostTriple,'--target-dir',"$target/build")
    $tests = cargo test @common -p mica-core -p mica-fluent -p mica-gallery --all-targets --no-run --message-format=json-render-diagnostics |
        ConvertFrom-Json | Where-Object { $_.executable -and $_.profile.test }
    $objects = @($tests.executable | ForEach-Object { "-object=$_" })
    foreach ($test in $tests) {
        $env:LLVM_PROFILE_FILE = "$out/$($test.target.name)-%p-%m.profraw"
        # A Windows-subsystem test binary can otherwise outlive the caller.
        & $test.executable --quiet | Out-Host
        if (!(Test-Path "$out/$($test.target.name)-*.profraw")) {
            throw "No profile for $($test.target.name)"
        }
    }
    $profiles = @(Get-ChildItem "$out/*.profraw" -Exclude 'build-*' | Select-Object -ExpandProperty FullName)
    Measure-Suite 'unit' (Get-ChildItem "$out/mica_core-*.profraw","$out/mica_fluent-*.profraw").FullName
    Measure-Suite 'headless' $profiles

    if ($IncludeDesktop) {
        $lib = ($tests | Where-Object { $_.target.name -eq 'mica_core' -and $_.target.kind -contains 'lib' }).executable
        $env:LLVM_PROFILE_FILE = "$out/native-%p-%m.profraw"
        & $driver -Binary $lib -NativeTests
        $env:LLVM_PROFILE_FILE = "$out/build-%p-%m.profraw"
        cargo build @common -p mica-gallery
        $exe = "$target/build/$hostTriple/debug/mica-gallery.exe"
        $objects += "-object=$exe"
        $env:LLVM_PROFILE_FILE = "$out/desktop-%p-%m.profraw"
        & $driver -Binary $exe -AllSamples
        & $driver -Binary $exe -PerformanceOnly
        $desktop = @(Get-ChildItem "$out/desktop-*.profraw" | Select-Object -ExpandProperty FullName)
        if ($desktop.Count -lt 2) { throw 'Missing isolated Gallery profiles' }
        Measure-Suite 'combined' ($profiles + $desktop + (Get-ChildItem "$out/native-*.profraw").FullName)
    }
    Write-Host "Per-file results in $out"
} finally {
    Pop-Location
    $env:RUSTFLAGS, $env:CARGO_ENCODED_RUSTFLAGS, $env:LLVM_PROFILE_FILE = $saved
}
