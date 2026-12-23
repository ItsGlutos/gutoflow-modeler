#Requires -Version 5.1
# SPDX-License-Identifier: MIT
<#
    Gera o ícone do instalador (installer\gutoflow.ico) a partir do mesmo
    desenho procedural usado na janela do app: quadrado escuro arredondado,
    triângulo amarelo e três nós coloridos. Nenhum arquivo de terceiros é usado.

    Uso (na raiz do repositório):
        powershell -ExecutionPolicy Bypass -File scripts\make-icon.ps1

    O .ico gerado deve ser versionado. Só rode de novo se o logotipo mudar.
#>
param(
    [string]$Output = "",
    [string]$PreviewPng = ""
)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
if (-not $Output) { $Output = Join-Path $root "installer\gutoflow.ico" }
Add-Type -AssemblyName System.Drawing

function New-IconBitmap {
    param([int]$Size)
    $bmp = New-Object System.Drawing.Bitmap($Size, $Size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
    $g.Clear([System.Drawing.Color]::Transparent)
    $scale = $Size / 256.0
    $g.ScaleTransform($scale, $scale)

    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    $diameter = 104.0
    $path.AddArc(0.0, 0.0, $diameter, $diameter, 180.0, 90.0)
    $path.AddArc(152.0, 0.0, $diameter, $diameter, 270.0, 90.0)
    $path.AddArc(152.0, 152.0, $diameter, $diameter, 0.0, 90.0)
    $path.AddArc(0.0, 152.0, $diameter, $diameter, 90.0, 90.0)
    $path.CloseFigure()
    $bounds = New-Object System.Drawing.RectangleF(0.0, 0.0, 256.0, 256.0)
    $background = New-Object -TypeName System.Drawing.Drawing2D.LinearGradientBrush -ArgumentList @(
        $bounds,
        [System.Drawing.Color]::FromArgb(255, 35, 32, 23),
        [System.Drawing.Color]::FromArgb(255, 48, 42, 30),
        90.0
    )
    $g.FillPath($background, $path)

    $line_pen = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(255, 244, 198, 78), 7.6)
    $line_pen.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
    $line_pen.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    $line_pen.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round
    $g.DrawLine($line_pen, 72.0, 88.0, 184.0, 88.0)
    $g.DrawLine($line_pen, 184.0, 88.0, 128.0, 184.0)
    $g.DrawLine($line_pen, 128.0, 184.0, 72.0, 88.0)

    $nodes = @(
        @{ X = 72.0;  Y = 88.0;  R = 21.6; Color = @(102, 207, 149) },
        @{ X = 184.0; Y = 88.0;  R = 21.6; Color = @(255, 214, 107) },
        @{ X = 128.0; Y = 184.0; R = 21.6; Color = @(242, 189, 88) }
    )
    foreach ($node in $nodes) {
        $c = $node.Color
        $brush = New-Object -TypeName System.Drawing.SolidBrush -ArgumentList @(
            [System.Drawing.Color]::FromArgb(255, $c[0], $c[1], $c[2])
        )
        $g.FillEllipse($brush, [single]($node.X - $node.R), [single]($node.Y - $node.R), [single]($node.R * 2), [single]($node.R * 2))
        $brush.Dispose()
    }

    $line_pen.Dispose()
    $background.Dispose()
    $path.Dispose()
    $g.Dispose()
    return $bmp
}

function ConvertTo-PngBytes {
    param([System.Drawing.Bitmap]$Bitmap)
    $stream = New-Object System.IO.MemoryStream
    $Bitmap.Save($stream, [System.Drawing.Imaging.ImageFormat]::Png)
    $bytes = $stream.ToArray()
    $stream.Dispose()
    return $bytes
}

$sizes = @(16, 24, 32, 48, 64, 128, 256)
$entries = @()
foreach ($size in $sizes) {
    $bitmap = New-IconBitmap -Size $size
    if ($PreviewPng -and $size -eq 256) {
        $parent = Split-Path -Parent $PreviewPng
        if ($parent) { New-Item -ItemType Directory -Force -Path $parent | Out-Null }
        $bitmap.Save($PreviewPng, [System.Drawing.Imaging.ImageFormat]::Png)
    }
    $entries += ,@($size, (ConvertTo-PngBytes -Bitmap $bitmap))
    $bitmap.Dispose()
}

$parent = Split-Path -Parent $Output
if ($parent -and -not (Test-Path $parent)) { New-Item -ItemType Directory -Force -Path $parent | Out-Null }
$file = [System.IO.File]::Open($Output, [System.IO.FileMode]::Create)
$writer = New-Object System.IO.BinaryWriter($file)
$writer.Write([uint16]0)
$writer.Write([uint16]1)
$writer.Write([uint16]$entries.Count)
$offset = 6 + (16 * $entries.Count)
foreach ($entry in $entries) {
    $size = [int]$entry[0]
    $png = [byte[]]$entry[1]
    if ($size -ge 256) { $writer.Write([byte]0) } else { $writer.Write([byte]$size) }
    if ($size -ge 256) { $writer.Write([byte]0) } else { $writer.Write([byte]$size) }
    $writer.Write([byte]0)
    $writer.Write([byte]0)
    $writer.Write([uint16]1)
    $writer.Write([uint16]32)
    $writer.Write([uint32]$png.Length)
    $writer.Write([uint32]$offset)
    $offset += $png.Length
}
foreach ($entry in $entries) {
    $writer.Write([byte[]]$entry[1])
}
$writer.Flush()
$writer.Dispose()
$file.Dispose()
Write-Host "Ícone gerado: $Output ($($entries.Count) tamanhos, $((Get-Item $Output).Length) bytes)"
