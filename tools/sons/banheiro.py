# The bathroom's sounds (owner 2026-12-31: "the flush is nothing like a flush, the shower only a hiss"): from two recordings
# of Freesound (CC0; THIRD_PARTY_NOTICES.md), cut, their loudness evened, mono, 16 bits, 24 kHz.
#   blender -b --factory-startup --python banheiro.py -- <folder with 71218.ogg and 371906.ogg> <out folder> [folder for .wav]
import aud,sys,os,wave,numpy as np
D,O,*W=sys.argv[sys.argv.index('--')+1:]; R=24000
def le(n):
    s=aud.Sound.file(D+'/'+n); r=int(s.specs[0]); x=s.data().mean(1).astype(float); m=len(x)//r*r+r; X=np.fft.rfft(np.r_[x,np.zeros(m-len(x))]); return np.fft.irfft(X[:m//r*R//2+1],m//r*R)*R/r
def filtra(x,g):   # `g`: decibels at each frequency
    X=np.fft.rfft(np.r_[x,np.zeros(R)]); f=np.fft.rfftfreq(len(x)+R,1/R); return np.fft.irfft(X*10**(np.interp(np.log2(f+1),[np.log2(a+1) for a,_ in g],[b for _,b in g])/20))[:len(x)]
def nivela(x,quanto,janela=.45):   # the loudness brought part of the way to an even one
    k=int(janela*R); e=np.sqrt(np.convolve(x*x,np.hanning(k)/np.hanning(k).sum(),'same')+1e-9); return x*(np.sqrt(np.mean(e**2))/e)**quanto
def pontas(x,a,b): n=len(x); t=np.arange(n)/R; return x*np.clip(t/a,0,1)*np.clip((n/R-1/R-t)/b,0,1)**1.5
def junta(a,b,s): k=int(s*R); t=np.linspace(0,np.pi/2,k); return np.r_[a[:-k],a[-k:]*np.cos(t)+b[:k]*np.sin(t),b[k:]]
def volume(x,rms,pico=.62):   # (the few peaks over it rounded off)
    x=x*rms/np.sqrt(np.mean(x*x)); return np.tanh(x/pico)*pico
c=lambda x,a,b:x[int(a*R):int(b*R)]
d=filtra(le('71218.ogg'),[(0,-40),(50,-24),(110,0),(2500,0),(4000,3),(9000,4),(12000,0)])
# the button and the rush, then the last of it gurgling away (what's between, more of the same, left out)
d=junta(c(d,.36,4.4),nivela(c(d,7.7,9.25),.5),.5); d=pontas(d,.004,.7)
h=filtra(c(le('371906.ogg'),3,12.5),[(0,-50),(70,-20),(160,2),(300,8),(900,8),(2000,3),(4000,-3),(7000,-10),(12000,-16)])
h=pontas(h,.25,.6)
for n,x,v in (('flush',d,.12),('shower',h,.11)):
    x=volume(x,v); b=(x*32767).astype('<i2').tobytes(); open(O+'/'+n+'.raw','wb').write(b)
    if W: w=wave.open(W[0]+'/'+n+'.wav','wb'); w.setparams((1,2,R,0,'NONE','')); w.writeframes(b); w.close()
    X=abs(np.fft.rfft(x))**2; f=np.fft.rfftfreq(len(x),1/R); k=R//2
    print('Q',n,round(len(x)/R,2),'s pico',round(abs(x).max(),2),'<300',round(X[f<300].sum()/X.sum(),2),'300-2k',round(X[(f>=300)&(f<2000)].sum()/X.sum(),2),'2k-6k',round(X[(f>=2000)&(f<6000)].sum()/X.sum(),2),'>6k',round(X[f>=6000].sum()/X.sum(),2),'dB',[int(20*np.log10(np.sqrt(np.mean(x[i:i+k]**2))+1e-9)) for i in range(0,len(x)-k+1,k)])
