import bpy,sys,numpy as np
S=sys.argv[-1]
P=np.load(S+'/pos.npy'); NR=np.load(S+'/nor.npy')[:,:,:3]; AO=np.load(S+'/ao.npy')[:,:,0]; N=P.shape[0]
ok=P[:,:,3]>.5; x,y,z=[P[:,:,k].astype(np.float64) for k in range(3)]; ax=np.abs(x)
def noise(f,seed,sc=(1,1,1)):
    q=[c*f*s+seed*7.13 for c,s in zip((x,y,z),sc)]; i=[np.floor(c).astype(np.int64) for c in q]; u=[c-k for c,k in zip(q,i)]; u=[t*t*(3-2*t) for t in u]
    def h(a,b,c):
        v=(a*73856093)^(b*19349663)^(c*83492791)^(seed*2654435761); v=(v^(v>>13))*1274126177; v&=0xffffffff; v=(v^(v>>16))&0xffff; return v/65535.
    r=0
    for a in (0,1):
        for b in (0,1):
            for c in (0,1): r=r+h(i[0]+a,i[1]+b,i[2]+c)*(u[0] if a else 1-u[0])*(u[1] if b else 1-u[1])*(u[2] if c else 1-u[2])
    return r*2-1
ss=lambda v,a,b: (lambda t:t*t*(3-2*t))(np.clip((v-a)/(b-a),0,1))
blob=lambda cx,cy,cz,r: np.exp(-(((ax-cx)**2+(y-cy)**2+(z-cz)**2)/r**2))
C=np.empty((N,N,3)); C[:]=(.735,.525,.41)
def mix(col,k): 
    global C; k=np.clip(k,0,1)[:,:,None]; C=C*(1-k)+np.array(col)*k
def mul(r,g,b_): C[:,:,0]*=r; C[:,:,1]*=g; C[:,:,2]*=b_
l1,l2,l3,l4=noise(9,1),noise(38,2),noise(160,3),noise(700,4); l5=noise(1500,5)
v=1+.035*l1+.03*l2+.022*l3+.03*l4+.02*l5; mul(v,v*(1-.02*l2-.015*l3),v*(1-.03*l2-.02*l3))
head=z>1.50; face=head&(y<-.02)
# blood under the skin
red=.55*blob(.045,-.065,1.595,.022)+.55*blob(0,-.108,1.60,.014)+.5*(ax>.078)*(z>1.55)*(z<1.66)*(ax<.10)+.35*blob(.425,.12,1.35,.04)+.35*blob(.14,-.03,.50,.05)+.5*(1-ss(z,.03,.07))*ss(-y,.03,.13)+.45*ss(ax,.68,.80)*(z>1.2)
mix((.72,.40,.31),red*.36)
sun=ss(z,.95,1.2)*.0+ss(ax,.24,.40)*(z>1.1)*.5+ss(z,1.47,1.52)*.45; mul(1-.06*sun,1-.10*sun,1-.13*sun)
# vertical shade of shape: folds
a=np.clip(AO,0,1)**.8; mul(.50+.50*a,.42+.58*a,.38+.62*a)
# chest
k=(1-ss(np.hypot(ax-.112,(z-1.258)*1.15),.0055,.0125))*(y<0)*(ax<.13); mix((.60,.385,.31),k*.62)
# muscle: soft shade where one ends and another starts
bo=np.interp(ax,[0,.015,.035,.065,.095,.120,.140,.155,.168],[1.250,1.240,1.231,1.226,1.226,1.231,1.245,1.272,1.315]); fr=ss(-NR[:,:,1],.02,.45); wd=ss(ax,.010,.045)*(1-ss(ax,.128,.158)); q=z-bo
sd=(.085*np.exp(-((q+.004)/.010)**2)+.055*np.exp(-((q+.020)/.024)**2))*wd
sd+=.060*np.exp(-(ax/.011)**2)*ss(z,1.215,1.27)*(1-ss(z,1.34,1.41))+.030*np.exp(-(ax/.011)**2)*ss(z,1.02,1.09)*(1-ss(z,1.17,1.22))
sd+=.030*np.exp(-((ax-.078-.16*(z-1.1))/.022)**2)*ss(z,.99,1.09)*(1-ss(z,1.15,1.22))
sd=sd*fr*(1+.35*l2)-.045*fr*ss(q,.02,.07)*(1-ss(z,1.33,1.42))*ss(ax,.02,.06)*(1-ss(ax,.12,.17))
mul(1-sd,1-1.22*sd,1-1.30*sd)
# lips
u=np.clip(ax/.0245,0,1); bow=1-.16*np.exp(-(ax/.0035)**2)
top=1.5575+.0082*(1-u**2)**.75*bow; bot=1.5570-.0088*(1-u**2.2)**.7
lip=(y<-.05)*(ax<.0255)*ss(top-z,-.0008,.0010)*ss(z-bot,-.0010,.0012); mix((.60,.335,.30),lip*(.80+.12*l3)); mix((.27,.12,.11),(y<-.05)*(ax<.0245)*np.exp(-((z-1.5573)/.0007)**2)*.55)
# hair: strokes
st=noise(900,6,(1,1,.22)); st2=noise(520,7,(1,.35,1))
hx=np.interp(y,[-.10,-.078,-.062,-.047,-.034,-.024,-.010,.006,.030,.045,.075,.12],[1.698,1.697,1.692,1.676,1.655,1.612,1.606,1.636,1.632,1.592,1.560,1.553])+.0022*noise(260,8)+.0012*l3
ear=(ax>.0755)&(y>-.004)&(y<.036)&(z<1.642)
hair=ss(z+.0016*noise(1000,14),hx-.007,hx+.014)*(z>1.54)*~ear; fade=ss(z,1.585,1.672)*.62+.38
# clipped with the number 1: the scalp seen between short hairs, thinner at the sides, the temples and the crown's whorl
rg=np.random.RandomState(3).rand(N,N); rg=(rg+np.roll(rg,1,0))/2; gr=ss(rg+.16*noise(1500,15)+.05*l2,.30,.72)
thin=1-.18*np.exp(-((x-.008)**2+(y-.075)**2+(z-1.70)**2)/.012**2)-.16*(y<-.045)*ss(ax,.030,.055)
hair=hair*np.where(y>-.05,fade,.55+.45*fade)*thin
mix((.40,.30,.245),hair*.62); mix((.135,.098,.078),np.clip(hair*(.34+.52*gr),0,.9))
# brows
bz=np.interp(ax,[.010,.020,.034,.046,.054],[1.6400,1.6425,1.6452,1.6425,1.6370]); th=np.interp(ax,[.010,.016,.034,.050,.055],[.0022,.0034,.0032,.0016,.0004])
br=(y<-.035)*ss(ax,.0095,.0135)*(1-ss(ax,.050,.056))*(1-ss(np.abs(z-bz),th*.35,th*1.45)); mix((.13,.09,.07),br*np.clip(.66+.16*noise(1500,9,(.6,1,.6))+.06*l3,0,.9))
# lashes: the lid's edge
ed=np.hypot((ax-.0318)/.0121,(z-1.6265)/np.where(z>1.6265,.0046,.0040)); fr=(y<-.045)*(np.abs(ed-1.02)<.6)
mix((.12,.08,.07),fr*np.exp(-((ed-1.03)/.13)**2)*np.where(z>1.6265,.85,.38)); mix((.55,.36,.30),(y<-.045)*np.exp(-((ed-1.7)/.5)**2)*.22)
# shaved beard
jaw=(y<.0)*ss(-z,-1.583+0,-1.566)*ss(z,1.492,1.512)*(1-lip); line=np.interp(y,[-.11,-.07,-.03,0],[1.573,1.572,1.578,1.600]); jaw=ss(line-z,-.004,.022)*ss(z,1.494,1.530)*ss(-y,.004,.042)*(1-lip)*(ax<.085)
mous=(y<-.07)*(1-ss(ax,.022,.032))*ss(z,1.560,1.565)*(1-ss(z,1.570,1.576))*(1-lip)
bd=np.clip(np.maximum(jaw,mous),0,1); dots=ss(noise(1300,10),.05,.55); mix((.30,.225,.19),bd*(.20+.10*dots))
# body hair, barely
mix((.30,.21,.16),((z<.78)*(z>.12)*.5+(ax>.45)*(ax<.62)*(z>1.2)*.5)*ss(noise(800,11,(1,1,.18)),.35,.8)*.28)
# boxer shorts, part of the body
hem=.795+.0*x; bx=(ax<.30)*ss(z,hem-.0012,hem+.0012)*(1-ss(z,.984,.9865)); fab=1+.05*noise(1200,12,(1,1,.2))+.05*l3
sh=np.clip(.45+.55*a,0,1)*fab
for q in range(3): C[:,:,q]=C[:,:,q]*(1-bx)+bx*(.135,.14,.155)[q]*sh
wb=(ax<.30)*ss(z,.951,.953)*(1-ss(z,.984,.9865)); 
for q in range(3): C[:,:,q]=C[:,:,q]*(1-wb)+wb*(.065,.066,.072)[q]*fab
for zz in (.956,.980): mix((.50,.50,.52),(ax<.30)*np.exp(-((z-zz)/.0012)**2)*.7)
for zz in (hem+.018,): mix((.07,.07,.08),(ax<.30)*np.exp(-((z-zz)/.0009)**2)*.6)
C=np.clip(C,0,1); C[~ok]=(.6,.43,.34)
def save(name,c):
    n=c.shape[0]; i=bpy.data.images.new(name,n,n); d=np.ones((n,n,4),np.float32); d[:,:,:3]=c; i.pixels.foreach_set(d.ravel()); i.filepath_raw=S+'/'+name+'.png'; i.file_format='PNG'; i.save()
save('base_pele',C)
q=np.arctan2(x,-(y-.055)); d=np.hypot(x,y-.055); k1=np.sin(q*95+14*l2+6*l3)*.5+np.sin(q*230+22*l2)*.3+st*.5
HR=np.empty((N,N,3)); HR[:]=(.150,.108,.082); HR*=(1+.55*np.clip(k1,-1,1)+.10*l3)[:,:,None]*(.55+.45*a)[:,:,None]; save('base_cabelo',np.clip(HR,0,1))
# an eye: looked at from the front
n=256; g=(np.mgrid[0:n,0:n]+.5)/n*2-1; Y,X=g; r=np.hypot(X,Y); th=np.arctan2(Y,X); R=np.random.RandomState(4)
E=np.empty((n,n,3)); E[:]=(.83,.79,.76); E*=(1-.22*ss(r,.55,1))[:,:,None]; E[:,:,1:]*=(1-.10*ss(np.abs(X),.55,1))[:,:,None]
f=sum(np.sin(th*k+R.rand()*6)*R.rand() for k in (17,29,41,53,67))/3; ir=np.stack([.30+.07*f,.175+.05*f,.09+.03*f],2)*(1.25-.6*ss(r,.30,.47))[:,:,None]
kk=(1-ss(r,.445,.475))[:,:,None]; E=E*(1-kk)+ir*kk; kk=(np.exp(-((r-.455)/.03)**2)*.65)[:,:,None]; E*=1-kk; kk=(1-ss(r,.175,.20))[:,:,None]; E=E*(1-kk)+.02*kk
kk=(np.exp(-(((X+.14)/.06)**2+((Y-.17)/.06)**2))*.85)[:,:,None]; E=E*(1-kk)+kk; E*=(1-.35*ss(Y,.05,.6))[:,:,None]; save('base_olho',np.clip(E,0,1))
