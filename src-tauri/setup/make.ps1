Add-Type -AssemblyName System.Drawing
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force -Path src-tauri\setup | Out-Null

$bgTop    = [System.Drawing.Color]::FromArgb(255,   8,   8,  12)
$bgBottom = [System.Drawing.Color]::FromArgb(255,  22,  10,  26)
$accent1  = [System.Drawing.Color]::FromArgb(255, 255,  78, 205)  # ff4ecd
$accent2  = [System.Drawing.Color]::FromArgb(255, 139,  92, 246)  # 8b5cf6
$text     = [System.Drawing.Color]::FromArgb(255, 242, 242, 245)

function LerpColor([System.Drawing.Color]$a, [System.Drawing.Color]$b, [double]$t) {
  $t = [Math]::Min(1.0, [Math]::Max(0.0, $t))
  $r = [int]($a.R + ($b.R - $a.R) * $t)
  $g = [int]($a.G + ($b.G - $a.G) * $t)
  $bl = [int]($a.B + ($b.B - $a.B) * $t)
  return [System.Drawing.Color]::FromArgb(255, $r, $g, $bl)
}

function New-SetupBitmap([string]$outPath, [int]$W, [int]$H, [string]$kind) {
  $bmp = New-Object System.Drawing.Bitmap($W, $H)
  $g   = [System.Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
  $g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAliasGridFit

  # фон: вертикальный градиент #08080c → #160a1a
  $bgRect = New-Object System.Drawing.Rectangle(0, 0, $W, $H)
  $bgBrush = New-Object System.Drawing.Drawing2D.LinearGradientBrush($bgRect, $bgTop, $bgBottom, 90)
  $g.FillRectangle($bgBrush, $bgRect)

  # акцентная волна (полупрозрачные градиентные полосы)
  $waveAngle = if ($kind -eq 'header') { 20.0 } else { 55.0 }
  $waves = 3
  for ($wi = 0; $wi -lt $waves; $wi++) {
    $alpha = [int](28 - $wi * 8)
    $waveRect = New-Object System.Drawing.Rectangle(0, 0, $W, $H)
    $c1 = [System.Drawing.Color]::FromArgb($alpha, $accent1.R, $accent1.G, $accent1.B)
    $c2 = [System.Drawing.Color]::FromArgb(0, $accent2.R, $accent2.G, $accent2.B)
    $waveBrush = New-Object System.Drawing.Drawing2D.LinearGradientBrush($waveRect, $c1, $c2, $waveAngle)
    $g.FillRectangle($waveBrush, $waveRect)
  }

  # аврора-полоса внизу (как aurora в приложении)
  $auroraH = [int]([Math]::Max(3, $H * 0.012))
  for ($x = 0; $x -lt $W; $x++) {
    $t = $x / [Math]::Max(1, $W)
    $c = LerpColor $accent1 $accent2 $t
    $c = [System.Drawing.Color]::FromArgb(220, $c.R, $c.G, $c.B)
    $pen = New-Object System.Drawing.Pen($c, $auroraH)
    $yy = $H - $auroraH
    $g.DrawLine($pen, $x, $yy, $x + 1, $yy)
    $pen.Dispose()
  }

  # свечение под авророй
  $glowRect = New-Object System.Drawing.Rectangle(0, [int]($H - $auroraH - [Math]::Max(6, $H * 0.05)), $W, [int]([Math]::Max(6, $H * 0.05)))
  $glowBrush = New-Object System.Drawing.Drawing2D.LinearGradientBrush($glowRect, [System.Drawing.Color]::FromArgb(0, $accent1), [System.Drawing.Color]::FromArgb(70, $accent1), 90)
  $g.FillRectangle($glowBrush, $glowRect)

  # логотип
  $logoPath = Join-Path (Get-Location) 'src-tauri\icons\icon.png'
  if (Test-Path $logoPath) {
    $logo = [System.Drawing.Image]::FromFile($logoPath)
    $size = if ($kind -eq 'header') { [int]($H * 0.78) } else { [int]($W * 0.5) }
    $lx = [int]($W * 0.09)
    $ly = if ($kind -eq 'header') { [int](($H - $size) / 2) } else { [int](($H - $size) * 0.5) }
    $g.DrawImage($logo, $lx, $ly, $size, $size)
    $logo.Dispose()
  }

  # текст бренда
  $fontScale = if ($kind -eq 'header') { 0.42 } else { 0.085 }
  $font = New-Object System.Drawing.Font('Segoe UI', ([float]($H * $fontScale)), [System.Drawing.FontStyle]::Bold)
  $brushT = New-Object System.Drawing.SolidBrush($text)
  if ($kind -eq 'header') {
    $g.DrawString('Anix', $font, $brushT, [float]($W * 0.09 + $H * 0.82), [float]($H * 0.28))
  } else {
    $fmt = New-Object System.Drawing.StringFormat
    $fmt.Alignment = [System.Drawing.StringAlignment]::Center
    $g.DrawString('Anix', $font, $brushT, [float]($W / 2), [float]($H * 0.86), $fmt)
  }

  $bmp.Save($outPath, [System.Drawing.Imaging.ImageFormat]::Bmp)
  $g.Dispose(); $bmp.Dispose(); $font.Dispose(); $brushT.Dispose()
}

New-SetupBitmap "$PWD\src-tauri\setup\header.bmp"  150  57 'header'
New-SetupBitmap "$PWD\src-tauri\setup\sidebar.bmp" 164 314 'sidebar'
Write-Output ("header=" + (Get-Item 'src-tauri\setup\header.bmp').Length + "B sidebar=" + (Get-Item 'src-tauri\setup\sidebar.bmp').Length + "B")
