<#
.SYNOPSIS
  Build Coconut's own test ROMs (tests/roms/<name>/<name>.asm -> tests/roms/bin/<name>.a26) with
  the dasm pinned in scripts/dasm-pin.txt, and write tests/roms/bin/MANIFEST (sha1 of each ROM).
  scripts/build-test-roms.sh is the twin CI runs. Run with `pwsh -File`.
#>
$ErrorActionPreference = 'Stop'
$Root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$Dasm = & (Join-Path $PSScriptRoot 'dasm.ps1')
$Bin = Join-Path $Root 'tests\roms\bin'
New-Item -ItemType Directory -Force $Bin | Out-Null
$manifest = @()
foreach ($dir in Get-ChildItem -Directory (Join-Path $Root 'tests\roms') | Sort-Object Name) {
    $name = $dir.Name
    $asm = Join-Path $dir.FullName "$name.asm"
    if (-not (Test-Path $asm)) { continue }
    $out = Join-Path $Bin "$name.a26"
    Push-Location $dir.FullName
    try {
        & $Dasm "$name.asm" -f3 '-I../common' "-o$out" | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "dasm: $name failed" }
    } finally { Pop-Location }
    $sha1 = (Get-FileHash -Algorithm SHA1 $out).Hash.ToLower()
    $manifest += "$sha1  $name.a26"
    Write-Host "built $name.a26"
}
# LF line endings, like the sh twin, so both write the same MANIFEST.
[System.IO.File]::WriteAllText((Join-Path $Bin 'MANIFEST'), (($manifest -join "`n") + "`n"))
