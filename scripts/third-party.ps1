# SPDX-License-Identifier: MIT
# Gera THIRD_PARTY_NOTICES.md com as licenças dos pacotes em Cargo.lock e das
# fontes embutidas. Rode de novo sempre que mudar Cargo.toml/Cargo.lock:
#   powershell -ExecutionPolicy Bypass -File scripts\third-party.ps1
param([string]$OutFile)
$ErrorActionPreference = "Stop"
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch { }

$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
if (-not $OutFile) { $OutFile = Join-Path $root "THIRD_PARTY_NOTICES.md" }

$cargo = (Get-Command cargo -ErrorAction SilentlyContinue).Source
if (-not $cargo) { $cargo = Join-Path $env:USERPROFILE ".cargo\bin\cargo.exe" }
if (-not (Test-Path $cargo)) { throw "cargo nao encontrado no PATH nem em ~/.cargo/bin" }

$json = (& $cargo metadata --format-version 1 2>$null | Out-String)
if ($LASTEXITCODE -ne 0 -or -not $json) { throw "cargo metadata falhou" }
$meta = $json | ConvertFrom-Json

$pkgs = @($meta.packages | Where-Object { $_.name -ne "gutoflow-modeler" } | Sort-Object name, version -Unique)

# Junta os textos de licença publicados dentro de cada pacote (e as fontes do
# epaint_default_fonts), agrupando textos idênticos.
$groups = @{}
foreach ($p in $pkgs) {
    $dir = Split-Path $p.manifest_path
    $files = @(Get-ChildItem $dir -File -ErrorAction SilentlyContinue | Where-Object {
            $_.Name -match "^(LICEN[CS]E|COPYING|UNLICENSE)" -and $_.Length -ge 300 -and $_.Length -le 60000
        })
    $fontsDir = Join-Path $dir "fonts"
    if (Test-Path $fontsDir) {
        $files += @(Get-ChildItem $fontsDir -File -ErrorAction SilentlyContinue | Where-Object {
                $_.Extension -eq ".txt" -and $_.Length -ge 300
            })
    }
    foreach ($f in $files) {
        $raw = [IO.File]::ReadAllText($f.FullName, [Text.Encoding]::UTF8)
        $raw = ($raw -replace "`r`n", "`n") -replace "`r", "`n"
        $raw = $raw.Trim()
        $key = ($raw -replace "\s+", " ").Trim()
        if (-not $groups.ContainsKey($key)) {
            $label = ($raw -split "`n" | Where-Object { $_.Trim() } | Select-Object -First 1)
            $label = ($label -replace "^[#*=\-\s]+", "").Trim()
            if ($label.Length -gt 70) { $label = $label.Substring(0, 70) }
            $groups[$key] = [pscustomobject]@{
                Text  = $raw
                Label = $label
                Files = New-Object System.Collections.ArrayList
                Pkgs  = New-Object System.Collections.ArrayList
            }
        }
        $g = $groups[$key]
        if (-not $g.Files.Contains($f.Name)) { [void]$g.Files.Add($f.Name) }
        $pv = "$($p.name) $($p.version)"
        if (-not $g.Pkgs.Contains($pv)) { [void]$g.Pkgs.Add($pv) }
    }
}

$texts = @($groups.Values | Sort-Object @{ Expression = { $_.Pkgs.Count }; Descending = $true }, @{ Expression = { $_.Label } })

$sb = New-Object System.Text.StringBuilder
function Add-Line([string]$line = "") { [void]$sb.Append($line + "`n") }

Add-Line "# Avisos de terceiros — GutoFlow Modeler"
Add-Line
Add-Line "O GutoFlow Modeler é distribuído sob a licença MIT (veja ``LICENSE``). Este arquivo reúne"
Add-Line "as licenças e os avisos de terceiros incluídos no aplicativo e em suas dependências:"
Add-Line "$($pkgs.Count) pacotes Rust registrados em ``Cargo.lock`` e as fontes embutidas pela"
Add-Line "biblioteca ``epaint_default_fonts`` (Ubuntu, Hack, Noto Emoji e Emoji Icon Font)."
Add-Line
Add-Line "A coluna **Licença declarada** reproduz a expressão SPDX do ``Cargo.toml`` de cada pacote"
Add-Line "(``OR`` = escolha uma das licenças; ``AND`` = todas se aplicam). Quando o pacote publicado"
Add-Line "não traz o arquivo de licença, vale a licença declarada e o texto padrão correspondente."
Add-Line "Os textos completos publicados pelos pacotes estão na seção final."
Add-Line
Add-Line "Arquivo gerado automaticamente; para refazer depois de mudar dependências:"
Add-Line
Add-Line '```powershell'
Add-Line "powershell -ExecutionPolicy Bypass -File scripts\third-party.ps1"
Add-Line '```'
Add-Line
Add-Line "## Resumo por licença declarada"
Add-Line
Add-Line "| Licença declarada | Pacotes |"
Add-Line "| --- | ---: |"
foreach ($grp in ($pkgs | Group-Object { if ($_.license) { $_.license } else { "não declarada" } } | Sort-Object @{ Expression = { $_.Count }; Descending = $true }, Name)) {
    Add-Line "| ``$($grp.Name)`` | $($grp.Count) |"
}
Add-Line
Add-Line "Total: $($pkgs.Count) pacotes."
Add-Line
Add-Line "## Pacotes"
Add-Line
Add-Line "| Pacote | Versão | Licença declarada | Repositório |"
Add-Line "| --- | --- | --- | --- |"
foreach ($p in $pkgs) {
    $lic = if ($p.license) { "``$($p.license)``" } else { "não declarada" }
    $repo = if ($p.repository) { "<$($p.repository)>" } else { "—" }
    Add-Line "| $($p.name) | $($p.version) | $lic | $repo |"
}
Add-Line
Add-Line "## Fontes embutidas"
Add-Line
Add-Line "A feature ``default_fonts`` do egui embute estas fontes no executável (pacote"
Add-Line "``epaint_default_fonts``). Os textos completos das licenças estão na seção seguinte."
Add-Line
Add-Line "| Arquivo da fonte | Licença | Texto incluído |"
Add-Line "| --- | --- | --- |"
Add-Line "| ``Ubuntu-Light.ttf`` | Ubuntu Font Licence 1.0 | ``UFL.txt`` |"
Add-Line "| ``Hack-Regular.ttf`` | MIT (Hack) + Bitstream Vera / DejaVu | ``Hack-Regular.txt`` |"
Add-Line "| ``NotoEmoji-Regular.ttf`` | SIL Open Font License 1.1 | ``OFL.txt`` |"
Add-Line "| ``emoji-icon-font.ttf`` | MIT | ``emoji-icon-font-mit-license.txt`` |"
Add-Line
Add-Line "## Textos das licenças"
Add-Line
Add-Line "$($texts.Count) textos distintos publicados pelos pacotes (textos idênticos aparecem uma vez só)."
Add-Line
$n = 0
foreach ($t in $texts) {
    $n++
    $example = $t.Pkgs | Select-Object -First 3
    $more = if ($t.Pkgs.Count -gt 3) { " e outros" } else { "" }
    $names = ($t.Files -join ", ")
    Add-Line "### Texto $n — $($t.Label)"
    Add-Line
    Add-Line "Publicado em $($names) por $($t.Pkgs.Count) pacote(s)" + $(if ($t.Pkgs.Count -le 3) { " ($($t.Pkgs -join '; '))." } else { " (por exemplo: $($example -join '; ')$more)." })
    Add-Line
    Add-Line '````text'
    Add-Line $t.Text
    Add-Line '````'
    Add-Line
}

$out = ($sb.ToString() -replace "`r`n", "`n").TrimEnd() + "`n"
[IO.File]::WriteAllText($OutFile, $out, (New-Object System.Text.UTF8Encoding($false)))
Write-Host "Avisos gerados: $OutFile ($($pkgs.Count) pacotes, $($texts.Count) textos, $([Math]::Round($out.Length / 1024)) KB)"
