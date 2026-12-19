using namespace System.Windows
using namespace System.Windows.Media
using namespace System.Windows.Media.Imaging
using namespace System.IO

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName PresentationCore

function New-CupFrame([int]$size, [bool]$active) {
    $visual = [DrawingVisual]::new()
    $drawing = $visual.RenderOpen()
    $scale = $size / 64
    $drawing.PushTransform([ScaleTransform]::new($scale, $scale))

    function New-CupBrush($warm, $gray) {
        $colors = if ($active) { $warm } else { $gray }
        if ($colors -is [string]) { return [Brush]$colors }
        return [LinearGradientBrush]::new([Color]$colors[0], [Color]$colors[1], 75)
    }

    $tile = New-CupBrush ('#FFF5DD', '#FFD893') ('#F5F6F8', '#D3D8DF')
    $edge = New-CupBrush '#DDA362' '#A6ADB7'
    $cup = New-CupBrush ('#B9652C', '#713315') ('#818B98', '#505965')
    $dark = New-CupBrush '#602B12' '#4B5562'
    $shine = New-CupBrush '#E9A568' '#B4BDC7'
    $small = $size -le 24
    $border = if ($small) { 2 } else { 1.2 }
    $drawing.DrawRoundedRectangle($tile, [Pen]::new($edge, $border), [Rect]::new(2, 2, 60, 60), 13, 13)

    if ($active) {
        $width = if ($small) { 4.5 } else { 3.3 }
        $steam = [Pen]::new([Brush]'#D3671E', $width)
        $steam.StartLineCap = $steam.EndLineCap = 'Round'
        foreach ($center in 19, 28, 37) {
            $top = if ($center -eq 28) { 8 } else { 10 }
            $drawing.PushTransform([TranslateTransform]::new($center, 0))
            $drawing.DrawGeometry($null, $steam, [Geometry]::Parse("M0 18 C4.5 14 -4.5 14 0 $top"))
            $drawing.Pop()
        }
    } else {
        $drawing.PushTransform([TranslateTransform]::new(0, -5))
    }

    $drawing.DrawGeometry($dark, $null, [Geometry]::Parse(
        'M41 27 H48 C62 27 59 46 37 46 L37 41 C54 41 54 32 48 32 H41 Z'))
    $drawing.DrawGeometry($cup, $null, [Geometry]::Parse(
        'M12 25 Q12 23 14 23 H42 Q44 23 44 25 V34 C44 44 38 50 28 50 C18 50 12 44 12 34 Z'))
    if (!$small) {
        $drawing.DrawGeometry($shine, $null, [Geometry]::Parse(
            'M16 29 Q16 27.5 17.5 27.5 Q19 27.5 19 29 V34 Q19 39 22 42 Q23 43 22 44 Q21 45 19.5 43.5 Q16 40 16 34 Z'))
    }
    $drawing.DrawGeometry($dark, $null, [Geometry]::Parse(
        'M9 52 H47 Q49 52 48 54 Q46 57 41 57 H15 Q10 57 8 54 Q7 52 9 52 Z'))
    if (!$active) { $drawing.Pop() }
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

function Write-CupIcon([string]$name, [bool]$active) {
    $sizes = 16, 20, 24, 28, 32, 40, 48, 64, 96, 128, 256
    $frames = foreach ($size in $sizes) { New-CupFrame $size $active }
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

Write-CupIcon 'app.ico' $true
Write-CupIcon 'inactive.ico' $false
