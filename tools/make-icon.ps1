# Generates FluxIsland.ico (16-256 px, PNG-compressed entries); build.rs embeds it in the exe and the
# setup, and the Qt bridge uses it for the windows and the tray.
# The mark is the one in the README banner and the video (tools/media/stills.html, compose.html): a
# black pill with a violet → pink → cyan rim, a pink square on the left and a cyan dot on the right.
# At 24 px and below the pill is a little taller (2:1 instead of 2.5:1), so the two dots stay visible.
# Usage: powershell -NoProfile -ExecutionPolicy Bypass -File tools\make-icon.ps1 [-Preview <png>]
param([string] $Preview)
Add-Type -AssemblyName System.Drawing
$out = Join-Path (Split-Path $PSScriptRoot -Parent) 'FluxIsland.ico'

function Hex([string]$h, [int]$a = 255) {
    [Drawing.Color]::FromArgb($a, [Convert]::ToInt32($h.Substring(1, 2), 16), [Convert]::ToInt32($h.Substring(3, 2), 16), [Convert]::ToInt32($h.Substring(5, 2), 16))
}

function RoundRect([float]$x, [float]$y, [float]$w, [float]$h, [float]$r) {
    $p = New-Object Drawing.Drawing2D.GraphicsPath
    $d = [Math]::Min(2 * $r, [Math]::Min($w, $h))
    $p.AddArc($x, $y, $d, $d, 180, 90); $p.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
    $p.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90); $p.AddArc($x, $y + $h - $d, $d, $d, 90, 90)
    $p.CloseFigure(); return $p
}

function Draw([int]$s) {
    $bmp = New-Object Drawing.Bitmap $s, $s, ([Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'; $g.PixelOffsetMode = 'HighQuality'; $g.CompositingQuality = 'HighQuality'
    $small = $s -le 24
    $ratio = if ($small) { 2.0 } else { 2.5 }
    # the pill fills the width, centred, with room for half the rim. No shadow: GDI+ can't blur, and
    # the clean mark reads on light and dark taskbars alike.
    $pad = [Math]::Max(0.75, $s * 0.03)
    $w = $s - 2 * $pad; $h = $w / $ratio
    $rim = [Math]::Max(1.0, $h * 0.06)
    $x = $pad; $y = ($s - $h) / 2
    $pill = RoundRect $x $y $w $h ($h / 2)

    $g.FillPath((New-Object Drawing.SolidBrush ([Drawing.Color]::Black)), $pill)
    # the rim: a diagonal violet → pink → cyan gradient, like the canvas one (corner to corner)
    $lg = New-Object Drawing.Drawing2D.LinearGradientBrush ([Drawing.PointF]::new($x, $y)), ([Drawing.PointF]::new($x + $w, $y + $h)), (Hex '#a78bfa'), (Hex '#22d3ee')
    $blend = New-Object Drawing.Drawing2D.ColorBlend 3
    $blend.Colors = @((Hex '#a78bfa'), (Hex '#f472b6'), (Hex '#22d3ee')); $blend.Positions = @([single]0, [single]0.5, [single]1)
    $lg.InterpolationColors = $blend; $lg.WrapMode = [Drawing.Drawing2D.WrapMode]::TileFlipXY
    $g.DrawPath((New-Object Drawing.Pen $lg, $rim), $pill)
    # pink square (an album cover) on the left, cyan live dot on the right
    $q = RoundRect ($x + $h * 0.38) ($y + $h * 0.3) ($h * 0.4) ($h * 0.4) ($h * 0.1)
    $g.FillPath((New-Object Drawing.SolidBrush (Hex '#f472b6')), $q)
    $r = $h * 0.16
    $g.FillEllipse((New-Object Drawing.SolidBrush (Hex '#22d3ee')), ($x + $w - $h * 0.5 - $r), ($y + $h / 2 - $r), 2 * $r, 2 * $r)
    $g.Dispose(); return $bmp
}

$sizes = 16, 20, 24, 32, 40, 48, 64, 128, 256
$pngs = foreach ($s in $sizes) { $b = Draw $s; $ms = New-Object IO.MemoryStream; $b.Save($ms, [Drawing.Imaging.ImageFormat]::Png); $b.Dispose(); , $ms.ToArray() }

$fs = [IO.File]::Create($out); $w = New-Object IO.BinaryWriter $fs
$w.Write([UInt16]0); $w.Write([UInt16]1); $w.Write([UInt16]$sizes.Count)
$off = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
    $s = $sizes[$i]; $d = if ($s -ge 256) { 0 } else { $s }
    $w.Write([byte]$d); $w.Write([byte]$d); $w.Write([byte]0); $w.Write([byte]0)
    $w.Write([UInt16]1); $w.Write([UInt16]32); $w.Write([UInt32]$pngs[$i].Length); $w.Write([UInt32]$off)
    $off += $pngs[$i].Length
}
foreach ($p in $pngs) { $w.Write($p) }
$w.Close()
"wrote $out"

if ($Preview) {
    # every size side by side at 1:1 on a dark and a light strip, then the 256 px one alone
    $W = [int](($sizes | Measure-Object -Sum).Sum + 12 * ($sizes.Count + 1)); $H = [int](2 * (256 + 24))
    $sheet = New-Object Drawing.Bitmap ([int]$W), ([int]$H)
    $sg = [Drawing.Graphics]::FromImage($sheet)
    $sg.FillRectangle((New-Object Drawing.SolidBrush (Hex '#1c1c22')), 0, 0, $W, $H / 2)
    $sg.FillRectangle((New-Object Drawing.SolidBrush (Hex '#f3f3f3')), 0, $H / 2, $W, $H / 2)
    foreach ($row in 0, 1) {
        $cx = 12
        foreach ($s in $sizes) { $b = Draw $s; $sg.DrawImage($b, $cx, $row * ($H / 2) + 12 + (256 - $s) / 2, $s, $s); $b.Dispose(); $cx += $s + 12 }
    }
    $sg.Dispose(); $sheet.Save($Preview); $sheet.Dispose()
    "preview $Preview"
}
