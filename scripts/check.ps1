#Requires -Version 5.1
# SPDX-License-Identifier: MIT
<#
    Verificação completa do GutoFlow Modeler.

    Roda, nesta ordem:
      1. cargo fmt --check                (formatação)
      2. cargo clippy --all-targets ...   (análise estática, avisos contam como erro)
      3. cargo test                       (testes automáticos)
      4. cargo build                      (compilação)
      5. target\debug\gutoflow-modeler.exe --screenshot shots\check.png
                                          (abre o app de verdade e confere a captura)
      6. target\debug\gutoflow-modeler.exe --screenshot-presentation shots\check-presentation.png
                                          (confere também o modo apresentação)

    Uso (na raiz do repositório):
        powershell -ExecutionPolicy Bypass -File scripts\check.ps1
        powershell -ExecutionPolicy Bypass -File scripts\check.ps1 -SkipScreenshots

    -SkipScreenshots existe só para runners de CI sem OpenGL 2.0 (o egui/glow não
    consegue abrir a janela ali). O portão completo, em uma máquina com tela, roda
    as duas capturas; não use esse atalho para considerar uma mudança pronta.

    Código de saída 0 = tudo certo. Rode antes de cada commit.
#>
param([switch]$SkipScreenshots)
$ErrorActionPreference = "Stop"
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch { }
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

function Invoke-Step {
    param([string]$Name, [scriptblock]$Body)
    Write-Host "==> $Name"
    & $Body
    if ($LASTEXITCODE -ne 0) {
        Write-Host "FALHOU: $Name (código $LASTEXITCODE)"
        exit $LASTEXITCODE
    }
}

Invoke-Step "Formatação (cargo fmt --check)" { cargo fmt --check }
Invoke-Step "Análise estática (cargo clippy --all-targets --locked -- -D warnings)" {
    cargo clippy --locked --all-targets --quiet -- -D warnings
}
Invoke-Step "Testes (cargo test --locked)" { cargo test --locked --quiet }
Invoke-Step "Compilação (cargo build --locked)" { cargo build --locked --quiet }

if ($SkipScreenshots) {
    Write-Host "Capturas de tela puladas (-SkipScreenshots): este ambiente não tem OpenGL 2.0."
    Write-Host "Tudo certo: formatação, análise estática, testes e build (capturas não executadas)."
    exit 0
}

Write-Host "==> Captura de tela (--screenshot)"
$exe = Join-Path $root "target\debug\gutoflow-modeler.exe"
$shot = Join-Path $root "shots\check.png"
if (-not (Test-Path $exe)) {
    Write-Host "FALHOU: executável não encontrado em $exe"
    exit 1
}
New-Item -ItemType Directory -Force -Path (Split-Path -Parent $shot) | Out-Null
if (Test-Path $shot) { Remove-Item $shot -Force }
& $exe --screenshot $shot
if ($LASTEXITCODE -ne 0) {
    Write-Host "FALHOU: o programa terminou com código $LASTEXITCODE"
    exit $LASTEXITCODE
}
if (-not (Test-Path $shot) -or (Get-Item $shot).Length -lt 10000) {
    Write-Host "FALHOU: a captura de tela não foi gerada ou está vazia"
    exit 1
}

Write-Host "==> Captura do modo apresentação (--screenshot-presentation)"
$presentation_shot = Join-Path $root "shots\check-presentation.png"
if (Test-Path $presentation_shot) { Remove-Item $presentation_shot -Force }
& $exe --screenshot-presentation $presentation_shot
if ($LASTEXITCODE -ne 0) {
    Write-Host "FALHOU: o modo apresentação terminou com código $LASTEXITCODE"
    exit $LASTEXITCODE
}
if (-not (Test-Path $presentation_shot) -or (Get-Item $presentation_shot).Length -lt 10000) {
    Write-Host "FALHOU: a captura do modo apresentação não foi gerada ou está vazia"
    exit 1
}

Write-Host "Tudo certo: formatação, análise estática, testes, build e as duas capturas ($((Get-Item $shot).Length) e $((Get-Item $presentation_shot).Length) bytes)."
exit 0
