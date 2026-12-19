using namespace System.Windows
using namespace System.Windows.Media
using namespace System.Windows.Media.Imaging
using namespace System.IO

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName PresentationCore

$mark = [xml][File]::ReadAllText((Join-Path $PSScriptRoot 'mark.svg'))
$letter = [Geometry]::Parse($mark.svg.path[0].d)
$steam = [Geometry]::Parse($mark.svg.path[1].d)

function New-CaffeineFrame([int]$size, [bool]$active) {
    $visual = [DrawingVisual]::new()
    $drawing = $visual.RenderOpen()
    $scale = $size / 48
    $drawing.PushTransform([ScaleTransform]::new($scale, $scale))

    $green = [Brush]'#11664E'
    $porcelain = [Brush]'#FAFAF7'
    $tile = if ($active) { $green } else { $porcelain }
    $ink = if ($active) { $porcelain } else { $green }
    $edge = if ($active) { [Brush]'#388368' } else { [Brush]'#B9CAC1' }
    $drawing.DrawRoundedRectangle($tile, [Pen]::new($edge, 1), [Rect]::new(1, 1, 46, 46), 11, 11)
    $drawing.PushTransform([TranslateTransform]::new(8, 4))
    $drawing.DrawGeometry($ink, $null, $letter)
    $width = if ($size -le 24) { 3.8 } else { [double]$mark.svg.path[1].'stroke-width' }
    $pen = [Pen]::new($ink, $width)
    $pen.StartLineCap = $pen.EndLineCap = 'Round'
    $drawing.DrawGeometry($null, $pen, $steam)
    $drawing.Pop()
    $drawing.Pop()
    $drawing.Close()

    $bitmap = [RenderTargetBitmap]::new($size, $size, 96, 96, [PixelFormats]::Pbgra32)
    $bitmap.Render($visual)
    $encoder = [PngBitmapEncoder]::new()
    $encoder.Frames.Add([BitmapFrame]::Create($bitmap))
    $stream = [MemoryStream]::new()
    $encoder.Save($stream)
    return ,$stream.ToArray()
}

function Write-CaffeineIcon([string]$name, [bool]$active) {
    $sizes = 16, 20, 24, 28, 32, 40, 48, 64, 96, 128, 256
    $frames = foreach ($size in $sizes) { New-CaffeineFrame $size $active }
    $writer = [BinaryWriter]::new([MemoryStream]::new())
    $writer.Write([uint16]0)
    $writer.Write([uint16]1)
    $writer.Write([uint16]$sizes.Count)
    $offset = 6 + 16 * $sizes.Count
    for ($index = 0; $index -lt $sizes.Count; $index++) {
        $dimension = [byte]($sizes[$index] % 256)
        $writer.Write([byte[]]@($dimension, $dimension, 0, 0))
        $writer.Write([uint16]1)
        $writer.Write([uint16]32)
        $writer.Write([uint32]$frames[$index].Length)
        $writer.Write([uint32]$offset)
        $offset += $frames[$index].Length
    }
    foreach ($frame in $frames) { $writer.Write($frame) }
    [File]::WriteAllBytes((Join-Path $PSScriptRoot $name), $writer.BaseStream.ToArray())
    $writer.Dispose()
}

Write-CaffeineIcon 'app.ico' $true
Write-CaffeineIcon 'inactive.ico' $false
