param($o)
# the hoodie's cloth in its four colours, over the panels moletom.py cut (metres on a sheet of 1.6)
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System;using System.Drawing;using System.Drawing.Imaging;using System.Runtime.InteropServices;
public static class Tec{
 public static void Malha(Bitmap b,int x0,int y0,int x1,int y1,double forca,double mescla,int tipo,int sem){
  var r=new Random(sem);int W=b.Width,H=b.Height;var d=b.LockBits(new Rectangle(0,0,W,H),ImageLockMode.ReadWrite,PixelFormat.Format32bppArgb);var a=new byte[W*H*4];Marshal.Copy(d.Scan0,a,0,a.Length);
  int cw=W/8+2;var g=new double[cw,cw];for(int i=0;i<cw;i++)for(int j=0;j<cw;j++)g[i,j]=r.NextDouble()-.5;double fio=0;
  for(int y=Math.Max(0,y0);y<Math.Min(H,y1);y++)for(int x=Math.Max(0,x0);x<Math.Min(W,x1);x++){
   double q=0;if(tipo==0){double u=x/8.0,v=y/8.0;int i=(int)u,j=(int)v;u-=i;v-=j;q=1.0*(g[i,j]*(1-u)*(1-v)+g[i+1,j]*u*(1-v)+g[i,j+1]*(1-u)*v+g[i+1,j+1]*u*v);q+=.45*(((x+(y%6<3?0:1))%3==0)?-.5:.25);if(r.Next(9)==0)fio=(r.NextDouble()-.5);q+=(r.NextDouble()-.5)*.8+fio*mescla;}
   else{double s=Math.Sin((x-x0)*Math.PI*2/11.0);q=s*1.9+(r.NextDouble()-.5)*.7+fio*mescla*.6;if(r.Next(9)==0)fio=(r.NextDouble()-.5);}
   int k=(y*W+x)*4;for(int c=0;c<3;c++){double z=a[k+c]+q*forca;a[k+c]=(byte)Math.Max(0,Math.Min(255,z));}}
  Marshal.Copy(a,0,d.Scan0,a.Length);b.UnlockBits(d);}}
'@
function C($q,$a=255){[Drawing.Color]::FromArgb($a,$q[0],$q[1],$q[2])}
function B($q,$a=255){New-Object Drawing.SolidBrush (C $q $a)}
function P($q,$w,$a=255){New-Object Drawing.Pen (C $q $a),([single]$w)}
function Pol($q,$cx,$cy,$k,$br){$l=New-Object 'System.Collections.Generic.List[Drawing.PointF]';for($i=0;$i -lt $q.Count;$i+=2){$l.Add((New-Object Drawing.PointF ([single]($cx+($q[$i]-264)*$k)),([single]($cy+($q[$i+1]-254)*$k))))};$g.FillPolygon($br,$l.ToArray())}
function Ret($x0,$y0,$x1,$y1){,@(($x0*1280),(2048-$y1*1280),(($x1-$x0)*1280),(($y1-$y0)*1280))}
$j=Get-Content "$o\ac_moletom.json" -Raw|ConvertFrom-Json
# cloth, lining and strings, stitches, chest mark's letters, its accent, zip, melange
$cores=@(@((30,30,32),(188,20,28),(58,58,62),(214,214,216),(214,28,34),(70,70,74),5),@((142,144,148),(38,38,42),(104,106,110),(34,34,38),(196,26,32),(66,66,70),9),@((26,38,66),(206,208,212),(60,76,112),(226,228,232),(214,28,34),(170,172,176),5),@((74,82,54),(206,104,26),(104,112,80),(232,226,206),(222,112,30),(60,62,54),6))
for($n=0;$n -lt 4;$n++){$q=$cores[$n];$T,$F,$Q2,$L,$V,$ZP,$me=$q
 $b=New-Object Drawing.Bitmap 2048,2048;$g=[Drawing.Graphics]::FromImage($b);$g.SmoothingMode='AntiAlias';$g.InterpolationMode='HighQualityBicubic';$g.TextRenderingHint='AntiAlias';$g.Clear((C $T))
 $r=Ret .57 1.37 .95 1.58;$g.FillRectangle((B $F),$r[0],$r[1],$r[2],$r[3]);$r=Ret 1.25 1.37 1.288 1.58;$g.FillRectangle((B $F),$r[0],$r[1],$r[2],$r[3])
 $fo=if($n -eq 1){15}else{9}
 $g.Flush();[Tec]::Malha($b,0,0,2048,2048,$fo,($me/6.0),0,(7+$n));$r=Ret .955 1.375 1.195 1.575;$g.FillRectangle((B $T),$r[0],$r[1],$r[2],$r[3]);$g.Flush();[Tec]::Malha($b,[int]$r[0],[int]$r[1],[int]($r[0]+$r[2]),[int]($r[1]+$r[3]),$fo,($me/6.0),1,3)
 # zip: cloth tape, metal teeth
 $r=Ret 1.20 1.37 1.249 1.58;$g.FillRectangle((B @(([int]($T[0]*.7)),([int]($T[1]*.7)),([int]($T[2]*.7)))),$r[0],$r[1],$r[2],$r[3]);$r=Ret 1.205 1.38 1.245 1.57;$xm=$r[0]+$r[2]/2
 for($y=$r[1];$y -lt $r[1]+$r[3];$y+=$r[3]/40){$i=[Math]::Round(($y-$r[1])/($r[3]/40));$dx=if($i%2){-3}else{3};$g.FillRectangle((B $ZP),[single]($xm-7+$dx),[single]($y+.8),[single]14,[single]4.4);$g.FillRectangle((B @(190,190,196) 150),[single]($xm-6+$dx),[single]($y+1),[single]12,[single]1.3)}
 # string's end
 $r=Ret 1.289 1.37 1.32 1.58;$g.FillRectangle((B @(44,44,48)),$r[0],$r[1],$r[2],$r[3])
 # flag of Brazil
 $r=Ret 1.35 1.38 1.45 1.45;$g.FillRectangle((B @(0,124,56)),[single]($r[0]-3),[single]($r[1]-3),[single]($r[2]+6),[single]($r[3]+6));$x=$r[0];$y=$r[1];$w=$r[2];$h=$r[3]
 $g.FillPolygon((B @(250,206,20)),[Drawing.PointF[]]@((New-Object Drawing.PointF ([single]($x+$w*.085)),([single]($y+$h/2))),(New-Object Drawing.PointF ([single]($x+$w/2)),([single]($y+$h*.12))),(New-Object Drawing.PointF ([single]($x+$w*.915)),([single]($y+$h/2))),(New-Object Drawing.PointF ([single]($x+$w/2)),([single]($y+$h*.88)))))
 $d=$h*.50;$g.FillEllipse((B @(16,38,112)),[single]($x+$w/2-$d/2),[single]($y+$h/2-$d/2),[single]$d,[single]$d);$g.DrawArc((P @(244,246,248) 3.4),[single]($x+$w/2-$d*.72),[single]($y+$h/2-$d*.16),[single]($d*1.3),[single]($d*1.3),232,74)
 foreach($s in @(-.2,.16),@(.05,.22),@(.18,.1),@(-.05,.3),@(-.28,.05),@(.0,.1)){$g.FillEllipse((B @(240,240,244)),[single]($x+$w/2+$s[0]*$d-1),[single]($y+$h/2+$s[1]*$d),2.4,2.4)}
 for($yy=$y;$yy -lt $y+$h;$yy+=3){$g.DrawLine((P @(0,0,0) 1 26),$x,$yy,($x+$w),$yy)};$g.DrawRectangle((P @(0,92,42) 2.5),[single]$x,[single]$y,[single]$w,[single]$h)
 # pocket: double stitch along its top and slanted side
 $r=Ret 1.43 .60 1.57 .80;foreach($k in 7,14){$pe=P $Q2 2;$pe.DashPattern=[single[]]@(4,2);$g.DrawLine($pe,[single]$r[0],[single]($r[1]+$k),[single]($r[0]+$r[2]-$k),[single]($r[1]+$k));$g.DrawLine($pe,[single]($r[0]+$r[2]-$k),[single]($r[1]+$k),[single]($r[0]+$r[2]-$k),[single]($r[1]+$r[3]))}
 $g.DrawLine((P @(0,0,0) 4 60),[single]$r[0],[single]($r[1]+1),[single]($r[0]+$r[2]),[single]($r[1]+1));$g.DrawLine((P @(0,0,0) 4 60),[single]($r[0]+$r[2]-1),[single]$r[1],[single]($r[0]+$r[2]-1),[single]($r[1]+$r[3]))
 # hood: seams by its edge and down its middle
 $r=Ret .02 1.38 .56 1.57;$pe=P $Q2 2;$pe.DashPattern=[single[]]@(4,2);foreach($k in 22,($r[2]-22),($r[2]/2-5),($r[2]/2+5)){$g.DrawLine($pe,[single]($r[0]+$k),[single]$r[1],[single]($r[0]+$k),[single]($r[1]+$r[3]))};$g.DrawLine((P @(0,0,0) 2.5 90),[single]($r[0]+$r[2]/2),[single]$r[1],[single]($r[0]+$r[2]/2),[single]($r[1]+$r[3]))
 # the mod's own mark on the chest
 $p=$j.peitoE;$cx=$p[0]-30;$cy=$p[1];$k=.17
 Pol @(195,178,252,178,278,232,332,178,388,178,352,238,230,305,222,250,170,330,113,330) $cx $cy $k (B $L);Pol @(392,178,420,178,346,318,286,318) $cx $cy $k (B $V);Pol @(95,342,350,334,440,343,340,346) $cx $cy $k (B $V)
 $ft=New-Object Drawing.Font 'Arial',([single]17),([Drawing.FontStyle]'Bold,Italic'),([Drawing.GraphicsUnit]::Pixel);$g.DrawString('MAXDEV',$ft,(B $L),[single]($cx+28),[single]($cy-16));$g.DrawString('MOD',$ft,(B $V),[single]($cx+28),[single]($cy))
 $g.Dispose();$nm=if($n){"ac_moletom_$n.png"}else{'ac_moletom.png'};$b.Save("$o\$nm");$b.Dispose()}
