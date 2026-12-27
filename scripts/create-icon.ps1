using namespace System.Drawing
using namespace System.Drawing.Drawing2D
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$assets = Join-Path $PSScriptRoot '../src/assets'

function Get-InkColor([string]$Hex) {
    [ColorTranslator]::FromHtml("#$Hex")
}

function Add-StoneFace([int]$Radius, [int]$Y, [string]$Top, [string]$Bottom) {
    $a = $Radius
    $b = [math]::Round($Radius * 0.419)
    $face = [GraphicsPath]::new()
    foreach ($xy in @(@(-$b,-$a),@($b,-$a),@($a,-$b),@($a,$b),@($b,$a),@(-$b,$a),@(-$a,$b),@(-$a,-$b))) {
        $x1 = 128 + $xy[0]
        $y1 = $Y + $xy[1]
        $face.AddLine($x1,$y1,$x1,$y1)
    }
    $face.CloseFigure()
    $fill = [LinearGradientBrush]::new([Point]::new(106,($Y-$a-1)),[Point]::new(150,($Y+$a+1)),(Get-InkColor $Top),(Get-InkColor $Bottom))
    $fill.WrapMode = [WrapMode]::TileFlipXY
    $g.FillPath($fill, $face)
    $fill.Dispose()
    $face.Dispose()
}

# 게임판과 같은 글씨 표의 첫째 줄 첫 칸에서 초 궁의 붓글씨를 읽는다.
$mask = [IO.File]::ReadAllBytes((Join-Path $assets 'pieces/brush.alpha'))
if ($mask.Length -ne 448*128) { throw '장기알 글씨 크기를 확인하세요.' }
$glyph = [Bitmap]::new(64,64)
$ink = Get-InkColor '091CD7'
for ($y = 0; $y -lt 64; $y++) {
    for ($x = 0; $x -lt 64; $x++) {
        $glyph.SetPixel($x,$y,[Color]::FromArgb($mask[$y*448+$x],$ink))
    }
}

function New-StoneIcon([int]$Size) {
    # 네 배 이상 크게 그린 다음 가장자리를 부드럽게 축소한다.
    $canvas = [Bitmap]::new(1024,1024)
    $g = [Graphics]::FromImage($canvas)
    $g.SmoothingMode = [SmoothingMode]::AntiAlias
    $g.ScaleTransform(4,4)
    $tile = [GraphicsPath]::new()
    $tile.AddArc(0,0,104,104,180,90)
    $tile.AddArc(152,0,104,104,270,90)
    $tile.AddArc(152,152,104,104,0,90)
    $tile.AddArc(0,152,104,104,90,90)
    $tile.CloseFigure()
    $fill = [LinearGradientBrush]::new([Point]::new(80,0),[Point]::new(176,256),(Get-InkColor '138470'),(Get-InkColor '003B33'))
    $fill.WrapMode = [WrapMode]::TileFlipXY
    $g.FillPath($fill,$tile)
    $fill.Dispose()
    $tile.Dispose()
    Add-StoneFace 106 137 '074C40' '00352D'
    Add-StoneFace 105 133 'F8D482' 'A55F25'
    Add-StoneFace 105 122 'FFF7D0' 'E6AE58'
    Add-StoneFace 100 122 'F9DB95' 'FFF4C2'
    Add-StoneFace 96 122 'FFFEF0' 'FFE6AF'
    if ($Size -ge 40) {
        Add-StoneFace 91 122 'D99B42' 'E4B15E'
        Add-StoneFace 89 122 'FFFDF0' 'FFEDC0'
    }
    $g.InterpolationMode = [InterpolationMode]::HighQualityBicubic
    $g.PixelOffsetMode = [PixelOffsetMode]::HighQuality
    $width = if ($Size -le 32) { 178 } else { 158 }
    $g.DrawImage($glyph, [Rectangle]::new((128-$width/2),(122-$width/2),$width,$width))
    $g.Dispose()
    $bitmap = [Bitmap]::new($Size,$Size)
    $scaled = [Graphics]::FromImage($bitmap)
    $scaled.InterpolationMode = [InterpolationMode]::HighQualityBicubic
    $scaled.PixelOffsetMode = [PixelOffsetMode]::HighQuality
    $scaled.DrawImage($canvas,0,0,$Size,$Size)
    $scaled.Dispose()
    $canvas.Dispose()
    $stream = [IO.MemoryStream]::new()
    $bitmap.Save($stream,[Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
    $data = $stream.ToArray()
    $stream.Dispose()
    return ,$data
}

$sizes = 16,20,24,32,40,48,64,96,128,256
$offset = 6 + 16*$sizes.Length
$bytes = @{}
$writer = [IO.BinaryWriter]::new([IO.File]::Create((Join-Path $assets 'janggi-maru.ico')))
try {
    $writer.Write([uint16]0)
    $writer.Write([uint16]1)
    $writer.Write([uint16]$sizes.Length)
    foreach ($size in $sizes) {
        $bytes[$size] = New-StoneIcon $size
        $writer.Write([byte]($size % 256))
        $writer.Write([byte]($size % 256))
        $writer.Write([uint16]0)
        $writer.Write([uint16]1)
        $writer.Write([uint16]32)
        $writer.Write([uint32]$bytes[$size].Length)
        $writer.Write([uint32]$offset)
        $offset += $bytes[$size].Length
    }
    foreach ($size in $sizes) { $writer.Write($bytes[$size]) }
    [IO.File]::WriteAllBytes((Join-Path $assets 'janggi-maru.png'),$bytes[256])
}
finally { $writer.Dispose(); $glyph.Dispose() }
