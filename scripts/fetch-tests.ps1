<#
.SYNOPSIS
  Fetch the test data into tools/tests (gitignored), with the same pins as fetch-tests.sh (CI):
  - SingleStepTests/65x02 (MIT) 6502/v1 heads (first 1000 cases a file) -> 65x02-head/6502/v1
  - Klaus Dormann's 6502 functional test binary (GPL-3.0, never committed) -> dormann
  - ajoneil/missingno-vcs-tests (MIT), built with the pinned dasm -> missingno-vcs-tests
  Run with `pwsh -File scripts/fetch-tests.ps1`.
.PARAMETER TestsDir
  Defaults to $env:COCONUT_TESTS_DIR, else <repo>/tools/tests.
#>
[CmdletBinding()]
param(
    [string]$TestsDir = $(if ($env:COCONUT_TESTS_DIR) { $env:COCONUT_TESTS_DIR } else { Join-Path $PSScriptRoot '..\tools\tests' })
)
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force $TestsDir | Out-Null
$TestsDir = (Resolve-Path $TestsDir).Path

# --- SingleStepTests 6502 heads
$Sst = (Get-Content (Join-Path $PSScriptRoot 'sst-pin.txt'))[0].Trim()
$Out = Join-Path $TestsDir '65x02-head\6502\v1'
$PinFile = Join-Path $Out '.pin'
if ((Test-Path $PinFile) -and ((Get-Content $PinFile).Trim() -eq $Sst)) {
    Write-Host 'SST 6502 heads: cached'
} else {
    New-Item -ItemType Directory -Force $Out | Out-Null
    $n = 0
    foreach ($line in Get-Content (Join-Path $PSScriptRoot 'sst-files.txt')) {
        $f, $bytes = $line.Trim() -split ' '
        if (-not $f) { continue }
        $dest = Join-Path $Out $f
        curl.exe -sSfL --retry 3 -r "0-$([int]$bytes - 1)" -o $dest "https://raw.githubusercontent.com/SingleStepTests/65x02/$Sst/6502/v1/$f"
        if ($LASTEXITCODE -ne 0) { throw "SST: $f failed" }
        if ((Get-Item $dest).Length -ne [int]$bytes) { throw "SST: $f is $((Get-Item $dest).Length) bytes, expected $bytes" }
        $n++
    }
    Set-Content -NoNewline -Path $PinFile -Value $Sst
    Write-Host "SST 6502 heads: $n files at $Sst"
}

# --- Dormann
$DormannRev = '7954e2dbb49c469ea286070bf46cdd71aeb29e4b'
$DormannSha = 'fa12bfc761e6f9057e4cc01a665a7b800ff01ae91f598af1e39a1201d01953fd'
$Bin = Join-Path $TestsDir 'dormann\6502_functional_test.bin'
if ((Test-Path $Bin) -and ((Get-FileHash -Algorithm SHA256 $Bin).Hash.ToLower() -eq $DormannSha)) {
    Write-Host 'Dormann: cached'
} else {
    New-Item -ItemType Directory -Force (Split-Path $Bin) | Out-Null
    Invoke-WebRequest -UseBasicParsing -Uri "https://raw.githubusercontent.com/Klaus2m5/6502_65C02_functional_tests/$DormannRev/bin_files/6502_functional_test.bin" -OutFile $Bin
    if ((Get-FileHash -Algorithm SHA256 $Bin).Hash.ToLower() -ne $DormannSha) { throw 'Dormann: checksum mismatch' }
    Write-Host "Dormann: $DormannRev"
}

# --- missingno-vcs-tests
$MissingnoRev = '891c079976a2f68033ca4af2fe2fd85aaf1906c9'
$M = Join-Path $TestsDir 'missingno-vcs-tests'
$head = if (Test-Path (Join-Path $M '.git')) { git -C $M rev-parse -q --verify HEAD 2>$null } else { '' }
if ($head -ne $MissingnoRev) {
    if (Test-Path $M) { Remove-Item -Recurse -Force $M }
    git init -q $M
    git -C $M fetch -q --depth 1 https://github.com/ajoneil/missingno-vcs-tests.git $MissingnoRev
    git -C $M checkout -q --detach FETCH_HEAD
}
$Dasm = & (Join-Path $PSScriptRoot 'dasm.ps1')
$SysInc = Join-Path (Split-Path $Dasm) 'machines\atari2600'
$built = 0
foreach ($src in Get-ChildItem (Join-Path $M 'roms\*\*.asm')) {
    # Supercharger load images need the suite's Python wrapper: out of scope.
    if ($src.Name -like 'ar-*') { continue }
    $base = $src.FullName.Substring(0, $src.FullName.Length - 4)
    foreach ($region in 'ntsc', 'pal', 'secam') {
        $out = "${base}_$region.a26"
        if ((Test-Path $out) -and ((Get-Item $out).LastWriteTime -gt $src.LastWriteTime)) { continue }
        $def = @{ ntsc = @(); pal = @('-DPAL'); secam = @('-DSECAM') }[$region]
        & $Dasm $src.FullName -f3 "-I$(Join-Path $M 'include')" "-I$SysInc" @def "-o$out" | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "missingno: $($src.Name) ($region) failed" }
        $built++
    }
}
Write-Host "missingno-vcs-tests: $MissingnoRev ($built ROMs built)"
Write-Host ''
Write-Host "done. set:  `$env:COCONUT_TESTS_DIR = `"$TestsDir`""
