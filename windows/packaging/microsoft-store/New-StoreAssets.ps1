param([Parameter(Mandatory)][string]$OutputDirectory)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$source = [Drawing.Image]::FromFile((Join-Path $root 'apps/powerwatch/src-tauri/icons/icon.png'))
try {
    New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
    foreach ($entry in @(@('StoreLogo',50),@('Square44x44Logo',44),@('Square150x150Logo',150))) {
        foreach ($scale in @(1,2,4)) {
            $size = [int]$entry[1] * $scale
            $image = [Drawing.Bitmap]::new($size,$size)
            $graphics = [Drawing.Graphics]::FromImage($image)
            try {
                $graphics.Clear([Drawing.Color]::Transparent)
                $graphics.CompositingQuality = [Drawing.Drawing2D.CompositingQuality]::HighQuality
                $graphics.InterpolationMode = [Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
                $graphics.PixelOffsetMode = [Drawing.Drawing2D.PixelOffsetMode]::HighQuality
                $padding = [int][Math]::Round($size*0.08)
                $graphics.DrawImage($source,$padding,$padding,$size-2*$padding,$size-2*$padding)
                $suffix = if ($scale -eq 1) { '' } else { ".scale-$($scale*100)" }
                $image.Save((Join-Path $OutputDirectory "$($entry[0])$suffix.png"),[Drawing.Imaging.ImageFormat]::Png)
            } finally { $graphics.Dispose(); $image.Dispose() }
        }
    }
    # Explicit unplated variants prevent the shell's accent-coloured backplate.
    foreach ($size in @(16,20,24,30,32,36,40,48,60,64,72,80,96,256)) {
        $image = [Drawing.Bitmap]::new($size,$size)
        $graphics = [Drawing.Graphics]::FromImage($image)
        try {
            $graphics.Clear([Drawing.Color]::Transparent)
            $graphics.CompositingQuality = [Drawing.Drawing2D.CompositingQuality]::HighQuality
            $graphics.InterpolationMode = [Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
            $graphics.PixelOffsetMode = [Drawing.Drawing2D.PixelOffsetMode]::HighQuality
            $graphics.DrawImage($source,0,0,$size,$size)
            foreach ($variant in @('','_altform-unplated','_altform-lightunplated')) {
                $image.Save((Join-Path $OutputDirectory "Square44x44Logo.targetsize-$size$variant.png"),[Drawing.Imaging.ImageFormat]::Png)
            }
        } finally { $graphics.Dispose(); $image.Dispose() }
    }
} finally { $source.Dispose() }
