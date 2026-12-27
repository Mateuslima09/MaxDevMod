param($b,$ref)
Add-Type -AssemblyName System.Drawing
$f=New-Object Drawing.Font 'Segoe UI',20; $w=[Drawing.Brushes]::White
$c=New-Object Drawing.Bitmap 2240,1560; $g=[Drawing.Graphics]::FromImage($c); $g.InterpolationMode='HighQualityBicubic'; $g.Clear([Drawing.Color]::FromArgb(24,26,30))
$g.DrawString('Sua foto',$f,$w,20,10); $r=[Drawing.Image]::FromFile($ref); $g.DrawImage($r,(New-Object Drawing.Rectangle 480,50,1280,700),(New-Object Drawing.Rectangle 0,30,679,350),'Pixel')
$g.DrawString('O nosso',$f,$w,20,770); 0..4|%{$i=[Drawing.Image]::FromFile(("$b\bk_{0:00}.jpg" -f $_)); $g.DrawImage($i,$_*448,825,444,714)}; $c.Save("$b\bico\bico_novo.jpg",[Drawing.Imaging.ImageFormat]::Jpeg)
$c=New-Object Drawing.Bitmap 1680,1680; $g=[Drawing.Graphics]::FromImage($c); $g.InterpolationMode='HighQualityBicubic'; 0..3|%{$i=[Drawing.Image]::FromFile(("$b\bm_{0:00}.jpg" -f $_)); $g.DrawImage($i,($_%2)*840,[Math]::Floor($_/2)*840,836,836)}; $c.Save("$b\bico\bico_na_mao.jpg",[Drawing.Imaging.ImageFormat]::Jpeg)
