param($tex,$o)
# black, blond, ginger and grey hair and beard: the brown strands' own light and dark, in another colour; half the size, as the black ones
Add-Type -TypeDefinition @'
using System;using System.IO;
public static class Pe{
 public static void Cor(string de,string pa,double R,double G,double B,double forca,double sal){
  var a=File.ReadAllBytes(de);int W=BitConverter.ToUInt16(a,12),H=BitConverter.ToUInt16(a,14),w=W/2,h=H/2;var r=new byte[18+w*h*4];Array.Copy(a,r,18);r[12]=(byte)w;r[13]=(byte)(w>>8);r[14]=(byte)h;r[15]=(byte)(h>>8);
  var L=new double[w*h];double s=0,n=0;var rnd=new Random(5);
  for(int y=0;y<h;y++)for(int x=0;x<w;x++){double l=0,al=0,l0=0;for(int d=0;d<4;d++){int k=18+((y*2+d/2)*W+x*2+d%2)*4;double v=a[k]*.11+a[k+1]*.59+a[k+2]*.30;l+=v*a[k+3];l0+=v;al+=a[k+3];}
   L[y*w+x]=al>0?l/al:l0/4;r[18+(y*w+x)*4+3]=(byte)Math.Round(al/4);s+=L[y*w+x]*al;n+=al;}
  double m=Math.Max(1,s/Math.Max(1,n)),f=0;
  for(int i=0;i<w*h;i++){if(i%7==0)f=rnd.NextDouble()-.5;double q=Math.Pow(Math.Max(.15,Math.Min(3,L[i]/m)),forca)*(1+sal*(f+(rnd.NextDouble()-.5)));int k=18+i*4;r[k]=(byte)Math.Max(0,Math.Min(255,B*q));r[k+1]=(byte)Math.Max(0,Math.Min(255,G*q));r[k+2]=(byte)Math.Max(0,Math.Min(255,R*q));}
  File.WriteAllBytes(pa,r);Console.WriteLine(Path.GetFileName(pa)+" media "+m.ToString("0"));}}
'@
foreach($n in 'cabelo','cabelo_curto','cabelo_fio','barba_rala','cavanhaque','bigode','barba_curta','barba_cheia','barba_fio'){
 [Pe]::Cor("$tex\wb_$n.tga","$o\wb_${n}_2.tga",21,19,19,.8,0);[Pe]::Cor("$tex\wb_$n.tga","$o\wb_${n}_3.tga",150,118,76,.8,0);[Pe]::Cor("$tex\wb_$n.tga","$o\wb_${n}_4.tga",104,50,27,.9,0);[Pe]::Cor("$tex\wb_$n.tga","$o\wb_${n}_5.tga",118,116,115,.95,.6)}
