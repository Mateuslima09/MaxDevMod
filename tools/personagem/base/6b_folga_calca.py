# The trousers' cut, after the photo the owner sent (2026-12-25): a low crotch, a narrow V between the legs, each leg
# falling straight and smooth to the hem. The cloth's own creases are evened out, then each height gets the photo's width.
#   blender -b --python 6b_folga_calca.py -- <calca.blend as the cloth fell> <out calca.blend>
import bpy,sys,os,numpy as np
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__))); from campos import vinco
de,para=sys.argv[-2:]
with bpy.data.libraries.load(de) as (a,b): b.objects=['calca']
o=b.objects[0]; m=o.data; n=len(m.vertices); P=np.empty(n*3,np.float32); m.vertices.foreach_get('co',P); P=P.reshape(-1,3).astype(float); z=P[:,2].copy()
ss=lambda v,a,b:(lambda t:t*t*(3-2*t))(np.clip((v-a)/(b-a),0,1))
E=np.array([e.vertices[:] for e in m.edges]); dg=np.bincount(E.ravel(),minlength=n).clip(1); k=ss(z,.055,.085)*(1-ss(z,.74,.83))
for i in range(70):
    for c in (0,1): P[:,c]+=((np.bincount(E[:,0],P[E[:,1],c],n)+np.bincount(E[:,1],P[E[:,0],c],n))/dg-P[:,c])*.5*k
Z=[.045,.15,.25,.35,.45,.55,.65,.72,.78,.84]
DENTRO=[.093,.087,.077,.066,.053,.0375,.0230,.0130,.005,.000]; FORA=[.250,.246,.241,.235,.229,.223,.218,.214,.210,.202]
par=lambda q,x:np.polyval(np.polyfit(Z,q,5),x); mu=1-ss(z,.79,.87)
lv=np.linspace(.05,.88,48)
for s in (-1,1):
    q=P[:,0]*s>0; X=P[:,0]*s
    def faixa(v): 
        lo=[];hi=[]
        for l in lv: j=q&(np.abs(z-l)<.013); lo.append(v[j].min()); hi.append(v[j].max())
        return [np.convolve(np.pad(w,1,'edge'),np.ones(3)/3,'valid') for w in (lo,hi)]
    X2=X
    for volta in range(4): lo,hi=faixa(X2); t=(X2-np.interp(z,lv,lo))/(np.interp(z,lv,hi)-np.interp(z,lv,lo)); X2=par(DENTRO,z)+np.clip(t,0,1)*(par(FORA,z)-par(DENTRO,z))
    fr,tr=faixa(P[:,1]); r_=lv<.80; f2,t2=[np.polyval(np.polyfit(lv[r_],w[r_],2),z) for w in (fr,tr)]; u=(P[:,1]-np.interp(z,lv,fr))/(np.interp(z,lv,tr)-np.interp(z,lv,fr)); f2=f2-.013*(1-ss(z,.45,.75))-.004*(1-ss(z,.05,.3)); t2=t2+.014*(1-ss(z,.40,.72)); Y2=f2+u*(t2-f2)
    P[:,0]=np.where(q,(X+(X2-X)*mu)*s,P[:,0]); P[:,1]=np.where(q,P[:,1]+(Y2-P[:,1])*mu,P[:,1])
    # loose cloth folds: a few natural creases, out from the middle of the leg
    cx=(par(DENTRO,z)+par(FORA,z))/2; cy=(f2+t2)/2; dx=P[:,0]*s-cx; dy=P[:,1]-cy; a_=np.arctan2(dy,dx); v_=(vinco(a_,z,P[:,0]*s,s)-.22)*.0085*ss(z,.05,.075)*(1-ss(z,.82,.88)); r_=np.hypot(dx,dy).clip(.02)
    P[:,0]+=np.where(q,dx/r_*v_*s*ss(P[:,0]*s,.004,.03),0); P[:,1]+=np.where(q,dy/r_*v_,0)
    print('V perna',s,[(l,round(float(par(FORA,l)-par(DENTRO,l)),3)) for l in (.05,.2,.35,.5,.65,.75)])
# the crotch, where the legs meet
DESCE=.092; w=1-ss(np.abs(P[:,0]),.008,np.where(P[:,1]>.03,.045,.065))
P[:,2]=z-DESCE*w*np.where(z>.845,1-ss(z,.845,.965),ss(z,.50,.845))
# the hem goes with the shin, not with the foot turning under it: it bulged over the ankle
for s_ in ('Left','Right'):
    vg={x:o.vertex_groups.get('mixamorig:'+s_+x) for x in ('Leg','Foot','ToeBase')}; pe=[vg[x].index for x in ('Foot','ToeBase') if vg[x]]
    for v in m.vertices:
        w_={g.group:g.weight for g in v.groups}; t_=sum(w_.get(i,0) for i in pe)*.8
        if t_>0:
            for i in pe:
                if i in w_: o.vertex_groups[i].add([v.index],w_[i]*.2,'REPLACE')
            vg['Leg'].add([v.index],w_.get(vg['Leg'].index,0)+t_,'REPLACE')
m.vertices.foreach_set('co',P.astype(np.float32).ravel()); m.update(); bpy.data.libraries.write(para,{o})
