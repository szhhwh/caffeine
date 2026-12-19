using namespace System.Windows
using namespace System.Windows.Media
using namespace System.Windows.Media.Imaging
using namespace System.IO

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName PresentationCore

$mark = [xml][File]::ReadAllText((Join-Path $PSScriptRoot 'mark.svg'))
$viewWidth = [double]($mark.svg.viewBox -split '\s+')[2]

function New-CaffeineFrame([int]$size, [bool]$active) {
    $visual = [DrawingVisual]::new()
    $drawing = $visual.RenderOpen()
    $resolution = 4 * $size
    $scale = $resolution / $viewWidth
    $drawing.PushTransform([ScaleTransform]::new($scale, $scale))
    foreach ($path in $mark.svg.path) {
        $geometry = [Geometry]::Parse($path.d)
        $fill = $pen = $null
        if ($path.stroke) {
            $color = if ($active) { $path.stroke } else { $path.'data-inactive' }
            $pen = [Pen]::new([Brush]$color, [double]$path.'stroke-width')
            $pen.StartLineCap = $pen.EndLineCap = $path.'stroke-linecap'
        } else {
            $color = if ($active) { $path.fill } else { $path.'data-inactive' }
            $fill = [Brush]$color
        }
        $drawing.DrawGeometry($fill, $pen, $geometry)
    }
    $drawing.Pop()
    $drawing.Close()

    $bitmap = [RenderTargetBitmap]::new($resolution, $resolution, 96, 96, [PixelFormats]::Pbgra32)
    $bitmap.Render($visual)
    if (!$active) {
        $opacityVisual = [DrawingVisual]::new()
        $opacityDrawing = $opacityVisual.RenderOpen()
        $opacityDrawing.PushOpacity(180 / 255)
        $opacityDrawing.DrawImage($bitmap, [Rect]::new(0, 0, $resolution, $resolution))
        $opacityDrawing.Pop()
        $opacityDrawing.Close()
        $faded = [RenderTargetBitmap]::new($resolution, $resolution, 96, 96, [PixelFormats]::Pbgra32)
        $faded.Render($opacityVisual)
        $bitmap = $faded
    }
    $frame = [TransformedBitmap]::new($bitmap, [ScaleTransform]::new(0.25, 0.25))
    $encoder = [PngBitmapEncoder]::new()
    $encoder.Frames.Add([BitmapFrame]::Create($frame))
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
