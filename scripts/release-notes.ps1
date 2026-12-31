#Requires -Version 5.1
# SPDX-License-Identifier: MIT
<#
    Monta as notas de uma versão a partir da seção correspondente do CHANGELOG.md
    e acrescenta as instruções de download e verificação do instalador.

    Uso:
        powershell -ExecutionPolicy Bypass -File scripts\release-notes.ps1 -Version 0.3.0
        powershell -ExecutionPolicy Bypass -File scripts\release-notes.ps1 -Version 0.3.0 -OutputFile dist\notas.md
#>
param(
    [Parameter(Mandatory = $true)][string]$Version,
    [string]$OutputFile = ""
)
$ErrorActionPreference = "Stop"
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch { }
$root = Split-Path -Parent $PSScriptRoot
if ($Version.StartsWith("v")) { $Version = $Version.Substring(1) }
$changelog = Join-Path $root "CHANGELOG.md"
$lines = @(Get-Content -Encoding UTF8 $changelog)
$heading = '^## \[' + [regex]::Escape($Version) + '\]'
$start = -1
for ($i = 0; $i -lt $lines.Count; $i++) {
    if ($lines[$i] -match $heading) { $start = $i; break }
}
if ($start -lt 0) {
    throw "Não há seção '## [$Version]' no CHANGELOG.md. Feche a seção 'Não lançado' antes de lançar."
}
$end = $lines.Count
for ($i = $start + 1; $i -lt $lines.Count; $i++) {
    if ($lines[$i] -match '^## \[') { $end = $i; break }
}
$body = (($lines[($start + 1)..($end - 1)]) -join "`n").Trim()
if (-not $body) { throw "A seção da versão $Version está vazia no CHANGELOG.md." }

$installer = "GutoFlow-Modeler-Setup-$Version.exe"
$notes = @"
$body

---

## Baixar e instalar

- **Instalador (Windows 10/11, 64 bits):** ``$installer`` — instala para o seu usuário, sem pedir senha de administrador, e cria os atalhos e a associação de arquivos ``.bpm``.
- **Verificar o download:** o ``SHA256SUMS.txt`` traz a soma SHA-256 do instalador; o GutoFlow também confere essa soma ao atualizar pelo próprio programa.
- **Quem já usa o GutoFlow:** abra o programa e escolha **Ajuda → Verificar atualizações** (ou aguarde a verificação automática ao abrir e a cada 15 minutos durante o uso). A janela de atualização baixa o instalador, confere a soma e reinicia o app já na versão nova.

O instalador ainda não tem assinatura digital de código; o Windows SmartScreen pode pedir confirmação na primeira execução. O código é MIT e a documentação é CC BY 4.0.
"@

if ($OutputFile) {
    if (-not [System.IO.Path]::IsPathRooted($OutputFile)) {
        $OutputFile = Join-Path $root $OutputFile
    }
    $parent = Split-Path -Parent $OutputFile
    if ($parent) { New-Item -ItemType Directory -Force -Path $parent | Out-Null }
    [System.IO.File]::WriteAllText($OutputFile, $notes, (New-Object System.Text.UTF8Encoding($false)))
    Write-Host "Notas da versão $Version gravadas em $OutputFile"
} else {
    Write-Output $notes
}
