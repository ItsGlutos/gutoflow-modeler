#Requires -Version 5.1
# SPDX-License-Identifier: MIT
<#
    Gera o instalador do Windows (Inno Setup) e o SHA256SUMS.txt.

    Uso (na raiz do repositório):
        powershell -ExecutionPolicy Bypass -File scripts\build-installer.ps1

    Por padrão roda `cargo build --release --locked` antes de compilar o .iss.
    Se o Inno Setup 6 não estiver instalado:
        winget install --id JRSoftware.InnoSetup -e
        (ou choco install innosetup -y)

    Saída: dist\installer\GutoFlow-Modeler-Setup-<versao>.exe e SHA256SUMS.txt
#>
param(
    [string]$Version = "",
    [switch]$SkipBuild,
    [string]$IsccPath = "",
    [string]$OutputDir = "dist\installer"
)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if (-not $Version) {
    $cargoToml = Get-Content -Raw -Encoding UTF8 (Join-Path $root "Cargo.toml")
    $match = [regex]::Match($cargoToml, '(?m)^version\s*=\s*"([^"]+)"')
    if (-not $match.Success) { throw "Não foi possível ler a versão em Cargo.toml." }
    $Version = $match.Groups[1].Value
}
if ($Version -notmatch '^\d+\.\d+\.\d+$') {
    throw "A versão '$Version' não está no formato X.Y.Z usado pelo instalador e pelo atualizador."
}

if (-not $SkipBuild) {
    Write-Host "==> Compilando o executável de release (cargo build --release --locked)"
    & cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw "cargo build --release falhou (código $LASTEXITCODE)." }
}
$exe = Join-Path $root "target\release\gutoflow-modeler.exe"
if (-not (Test-Path $exe)) {
    throw "Executável de release não encontrado em $exe. Rode sem -SkipBuild."
}
$icon = Join-Path $root "installer\gutoflow.ico"
if (-not (Test-Path $icon)) {
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $root "scripts\make-icon.ps1")
    if ($LASTEXITCODE -ne 0) { throw "Não foi possível gerar installer\gutoflow.ico." }
}

if (-not $IsccPath) {
    $command = Get-Command iscc.exe -ErrorAction SilentlyContinue
    if ($command) { $IsccPath = $command.Source }
}
if (-not $IsccPath) {
    $candidates = @(
        (Join-Path ${env:ProgramFiles(x86)} "Inno Setup 6\ISCC.exe"),
        (Join-Path $env:ProgramFiles "Inno Setup 6\ISCC.exe"),
        (Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 6\ISCC.exe"),
        (Join-Path ${env:ProgramFiles(x86)} "Inno Setup 7\ISCC.exe"),
        (Join-Path $env:ProgramFiles "Inno Setup 7\ISCC.exe"),
        (Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 7\ISCC.exe")
    )
    foreach ($candidate in $candidates) {
        if ($candidate -and (Test-Path $candidate)) { $IsccPath = $candidate; break }
    }
}
if (-not $IsccPath -or -not (Test-Path $IsccPath)) {
    throw "Inno Setup não encontrado. Instale com: winget install --id JRSoftware.InnoSetup -e  (ou choco install innosetup -y)"
}

if (-not [System.IO.Path]::IsPathRooted($OutputDir)) {
    $OutputDir = Join-Path $root $OutputDir
}
$OutputDir = [System.IO.Path]::GetFullPath($OutputDir)
New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null
$setupName = "GutoFlow-Modeler-Setup-$Version.exe"
$setup = Join-Path $OutputDir $setupName
if (Test-Path $setup) { Remove-Item -Force $setup }

Write-Host "==> Compilando o instalador com $IsccPath"
$iss = Join-Path $root "installer\GutoFlowModeler.iss"
& $IsccPath "/DAppVersion=$Version" "/DSourceDir=$root" "/DOutputDir=$OutputDir" $iss
if ($LASTEXITCODE -ne 0) { throw "O compilador do Inno Setup falhou (código $LASTEXITCODE)." }
if (-not (Test-Path $setup)) {
    throw "O compilador terminou sem gerar o instalador esperado: $setup"
}

$hash = (Get-FileHash -Algorithm SHA256 $setup).Hash.ToLowerInvariant()
$sumsFile = Join-Path $OutputDir "SHA256SUMS.txt"
# The Linux publish job checks this file with GNU sha256sum, which treats a
# trailing CR as part of the file name. Keep the manifest LF-only.
[System.IO.File]::WriteAllText(
    $sumsFile,
    "$hash  $setupName`n",
    (New-Object System.Text.ASCIIEncoding)
)
$sizeMb = [Math]::Round((Get-Item $setup).Length / 1MB, 2)
Write-Host "Instalador: $setup ($sizeMb MB)"
Write-Host "SHA-256:   $hash"
Write-Host "Checksums: $sumsFile"
