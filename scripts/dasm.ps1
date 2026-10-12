<#
.SYNOPSIS
  Returns the path of the pinned dasm (scripts/dasm-pin.txt), downloading and checking it into
  tools\dasm-<version>-win-x64 first if needed. Its machines\atari2600 headers sit beside it.
  $dasm = & (Join-Path $PSScriptRoot 'dasm.ps1')
#>
$ErrorActionPreference = 'Stop'
$Root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$Pin = Get-Content (Join-Path $PSScriptRoot 'dasm-pin.txt') | Where-Object { $_ -notmatch '^#' }
$Ver = $Pin[0].Trim()
$Row = ($Pin | Where-Object { $_ -match '^win-x64 ' }) -split ' '
$Asset = $Row[1]; $Sha = $Row[2]
$DasmDir = Join-Path $Root "tools\dasm-$Ver-win-x64"
$Dasm = Join-Path $DasmDir 'dasm.exe'
if (-not (Test-Path $Dasm)) {
    $tmp = Join-Path ([System.IO.Path]::GetTempPath()) "coconut-dasm-$Ver"
    New-Item -ItemType Directory -Force $tmp | Out-Null
    $zip = Join-Path $tmp $Asset
    Invoke-WebRequest -UseBasicParsing -Uri "https://github.com/dasm-assembler/dasm/releases/download/$Ver/$Asset" -OutFile $zip
    $got = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLower()
    if ($got -ne $Sha) { throw "dasm: checksum mismatch ($got)" }
    Expand-Archive -Force $zip $DasmDir
}
$Dasm
