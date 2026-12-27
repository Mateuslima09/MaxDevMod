param($saida)
# drawings of the straw hat: the brim's lining (blue with palm trees) and the round patch
Add-Type -AssemblyName System.Drawing
$rnd=New-Object Random 7
$b=New-Object Drawing.Bitmap 1024,1024; $g=[Drawing.Graphics]::FromImage($b); $g.SmoothingMode='AntiAlias'; $g.Clear([Drawing.Color]::FromArgb(30,150,190))
$cores=@(@(56,186,214),@(20,112,158),@(44,168,204),@(14,92,140))
for($i=0;$i -lt 420;$i++){ $c=$cores[$rnd.Next(4)]; $p=New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(150,$c[0],$c[1],$c[2])); $w=$rnd.Next(40,150); $g.FillEllipse($p,$rnd.Next(-60,1024),$rnd.Next(-20,1024),$w,$rnd.Next(8,30)) }
function Draw-Palm($x,$y,$t,$rot){
  $e=$g.Save(); $g.TranslateTransform($x,$y); $g.RotateTransform($rot); $k=[Drawing.Color]::FromArgb(225,20,30,46); $br=New-Object Drawing.SolidBrush $k
  $tr=New-Object Drawing.Drawing2D.GraphicsPath; $tr.AddBezier([single](-.035*$t),0,[single](-.01*$t),[single](.35*$t),[single](.06*$t),[single](.6*$t),[single](.02*$t),[single](1.0*$t)); $tr.AddLine([single](.02*$t),[single](1.0*$t),[single](.10*$t),[single](1.0*$t)); $tr.AddBezier([single](.10*$t),[single](1.0*$t),[single](.12*$t),[single](.6*$t),[single](.05*$t),[single](.3*$t),[single](.03*$t),0); $tr.CloseFigure(); $g.FillPath($br,$tr)
  foreach($a in -172,-140,-112,-84,-58,-30,-4,28,152){
    $q=$g.Save(); $g.RotateTransform($a+$rnd.Next(-7,7)); $L=$t*(.55+.12*$rnd.NextDouble()); $s=1; if([math]::Abs($a) -gt 90){$s=-1}
    $f=New-Object Drawing.Drawing2D.GraphicsPath; $f.AddBezier(0,0,[single]($L*.3),[single](-$s*$L*.16),[single]($L*.75),[single](-$s*$L*.10),[single]$L,[single]($s*$L*.16)); $n=9
    for($i=$n;$i -ge 1;$i--){ $u=$i/$n; $f.AddLine([single]($L*$u),[single]($s*$L*(.16*$u+.10*(1-[math]::Abs(2*$u-1)))),[single]($L*($u-.07)),[single]($s*$L*(-.05+.10*$u))) }
    $f.CloseFigure(); $g.FillPath($br,$f); $g.Restore($q) }
  $g.Restore($e) }
$pts=@(); $tent=0
while($pts.Count -lt 30 -and $tent -lt 5000){ $tent++; $x=$rnd.Next(20,1004); $y=$rnd.Next(20,1004); $ok=$true; foreach($p in $pts){ if([math]::Pow($p[0]-$x,2)+[math]::Pow($p[1]-$y,2) -lt 24000){$ok=$false;break} }; if($ok){ $pts+=,@($x,$y) } }
foreach($p in $pts){ Draw-Palm $p[0] $p[1] ($rnd.Next(150,215)) ($rnd.Next(-50,50)) }
$b.Save("$saida\palha_forro.png"); $g.Dispose()
$b=New-Object Drawing.Bitmap 512,512; $g=[Drawing.Graphics]::FromImage($b); $g.SmoothingMode='AntiAlias'; $g.TextRenderingHint='AntiAliasGridFit'; $g.Clear([Drawing.Color]::FromArgb(30,33,40)); $cl=[Drawing.Color]::FromArgb(205,208,212)
$g.DrawEllipse((New-Object Drawing.Pen ([Drawing.Color]::FromArgb(14,15,19)),16),10,10,492,492); $g.DrawEllipse((New-Object Drawing.Pen $cl,5),52,52,408,408); 
$sf=New-Object Drawing.StringFormat; $sf.Alignment='Center'; $sf.LineAlignment='Center'; $br=New-Object Drawing.SolidBrush $cl; $fp=New-Object Drawing.Font 'Rockwell',22,([Drawing.FontStyle]::Bold),([Drawing.GraphicsUnit]::Pixel)
$pn=New-Object Drawing.Pen $cl,3; $pn.DashPattern=@(3,2.4); $g.DrawEllipse($pn,30,30,452,452)
function Draw-Arc([string]$t,[double]$ini,[double]$passo,[double]$raio,[bool]$baixo){ for($i=0;$i -lt $t.Length;$i++){ $e=$g.Save(); $g.TranslateTransform(256,256); $an=$ini+$i*$passo; $g.RotateTransform($an); if($baixo){ $g.TranslateTransform(0,$raio) } else { $g.TranslateTransform(0,-$raio) }; $g.DrawString([string]$t[$i],$fp,$br,[single]0,[single]0,$sf); $g.Restore($e) } }
$fp=New-Object Drawing.Font 'Segoe UI',34,([Drawing.FontStyle]::Bold),([Drawing.GraphicsUnit]::Pixel)
Draw-Arc -t 'MAXDEVMOD' -ini (-48) -passo 12 -raio 178 -baixo $false; Draw-Arc -t 'CAMINHONEIRO' -ini 60.5 -passo (-11) -raio 178 -baixo $true
$g.DrawEllipse((New-Object Drawing.Pen $cl,4),106,106,300,300); $g.FillRectangle((New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(30,33,40))),60,184,392,144); $g.DrawLine((New-Object Drawing.Pen $cl,5),62,184,450,184); $g.DrawLine((New-Object Drawing.Pen $cl,5),62,328,450,328)
$g.DrawString('CABS',(New-Object Drawing.Font 'Arial Black',118,([Drawing.FontStyle]::Bold),([Drawing.GraphicsUnit]::Pixel)),$br,256,264,$sf); $b.Save("$saida\palha_escudo.png")
