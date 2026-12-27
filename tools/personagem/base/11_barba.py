# Beards, by level: short hairs painted on a thin shell (soft edge) and, from "curta" on, strands grown from the skin.
import bpy,sys,math,numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree
S=sys.argv[-1]; b=bpy.data.objects['corpo']; arm=[a for a in bpy.data.objects if a.type=='ARMATURE'][0]
V=[v.co.copy() for v in b.data.vertices]; b.data.calc_loop_triangles(); tr=[t.vertices[:] for t in b.data.loop_triangles]; bv=BVHTree.FromPolygons(V,tr); GN={g.index:g.name for g in b.vertex_groups}
P=np.array([v[:] for v in V]); st=lambda x,a,b_:(lambda u:u*u*(3-2*u))(np.clip((np.asarray(x,float)-a)/(b_-a),0,1)); I=np.interp
import os; LV=os.environ.get('LEVE')=='1'; PD=S+('/leve/pecas/' if LV else '/pecas/')   # LEVE=1: fewer, wider cards for the game
def area(x,y,z,tipo,e=.004):   # 0..1: where the beard grows; e = how soft its edge is
    ax=np.abs(x); top=I(y,[-.075,-.055,-.045,-.030,-.018,-.005],[1.5785,1.575,1.573,1.584,1.610,1.634]); bot=I(ax,[0,.02,.04,.055,.07],[1.507,1.509,1.521,1.541,1.553])
    m=st(top-z,-e*.3,e)*st(z-bot,-e*.3,e)*st(I(z,[1.540,1.555,1.580,1.605,1.625],[.004,.012,.007,.000,-.004])-y,-e*.3,e*2.2)
    lab=np.sqrt((x/.029)**2+((z-1.556)/.0120)**2); m=m*np.where(y<-.045,st(lab,.98,1.14),1)
    if tipo=='cavanhaque': m=m*(1-st(ax,.026,.034))*st(-.022-y,0,.01)
    m=m*np.where((ax<.045)&(z>1.560)&(y<-.045)&(tipo!='barba'),st(I(ax,[0,.010,.024,.036],[1.5775,1.578,1.574,1.565])-z,-e*.3,e),1)   # a moustache thins toward its ends
    if tipo=='bigode': m=m*(1-st(ax,.030,.037))*st(z-1.5545,0,.004)
    return m
TH,Z0,Z1=2.0,1.495,1.650; N=2048; ang=lambda x,y:np.arctan2(x,-(y-.03))
# where the skin is, for each point of the painted sheet
g=96; gy=np.zeros((g,g)); gx=np.zeros((g,g))
for i in range(g):
    for j in range(g):
        t=(j/(g-1)*2-1)*TH; z=Z0+(Z1-Z0)*i/(g-1); d=Vector((math.sin(t),-math.cos(t),0)); h=bv.ray_cast(Vector((0,.03,z))+d*.3,-d); p=h[0] if h[0] else Vector((0,.03,z)); gx[i,j],gy[i,j]=p.x,p.y
def cresce(a):
    u=np.linspace(0,g-1,N); a=np.stack([I(u,np.arange(g),r) for r in a]); return np.stack([I(u,np.arange(g),c) for c in a.T],1)
GX,GY=cresce(gx),cresce(gy); GZ=np.repeat(np.linspace(Z0,Z1,N)[:,None],N,1)
fx=np.concatenate([np.arange(8)/8]); TX=8; mecha_img=None
def folha():   # strand picture, once
    global mecha_img
    if mecha_img: return mecha_img
    rg=np.random.RandomState(5); A=np.zeros((1024,1024)); C=np.zeros((1024,1024,3)); C[:]=(.13,.088,.060); cw=128
    for q in range(TX):
        for i in range(9):
            x0=q*cw+cw*(.12+.76*rg.rand()); x1=x0+rg.normal(0,cw*.08); en=.60+.39*rg.rand(); ini=.22*rg.rand(); am=rg.normal(0,cw*.03); ph=rg.rand()*6; to=np.array([.255,.165,.105])*(.45+.95*rg.rand()**1.4)
            for r in range(int(1024*ini),int(1024*en)):
                t=r/1024; x=min(max(x0+(x1-x0)*t+am*math.sin(ph+t*5),q*cw+6),(q+1)*cw-8); w=2.6*(1-.8*max(0,(t/en-.45)/.55))*min(1,.35+(t-ini)*6); a=int(x-w); e=int(x+w)+1; A[r,a:e+1]=1; C[r,a:e+1]=to*(.65+.4*min(1,t*2))
    im=bpy.data.images.new('barba_fio',1024,1024,alpha=True); d=np.ones((1024,1024,4),np.float32); d[...,:3]=C; d[...,3]=A; im.pixels.foreach_set(d.ravel()); im.filepath_raw=PD+'barba_fio.png'; im.file_format='PNG'; im.save(); im.pack(); mecha_img=im; return im
def mat(n,im,suave=False):
    t=bpy.data.materials.new(n); t.use_nodes=True; k=t.node_tree; p=k.nodes['Principled BSDF']; i=k.nodes.new('ShaderNodeTexImage'); i.image=im; i.extension='EXTEND'; k.links.new(i.outputs[0],p.inputs[0]); k.links.new(i.outputs[1],p.inputs['Alpha']); p.inputs['Roughness'].default_value=.85; p.inputs['Specular'].default_value=.06; t.blend_method='BLEND' if suave else 'CLIP'; t.alpha_threshold=.5; t.shadow_method='NONE'; return t
def faz(nome,tipo,cob,nf,comp,lift0,seed):
    if LV: nf=int(nf*.44)
    rg=np.random.RandomState(seed); co=[];fc=[];uv=[];nr=[];mi=[]
    # shell
    AM=np.array([(i/6,j/6,1-(i+j)/6) for i in range(7) for j in range(7-i)]); ce=[t for t in tr if all(1.46<V[j].z<1.69 and V[j].y<.060 for j in t) and area(*(AM@np.array([V[j][:] for j in t])).T,tipo,.010).max()>.01]; ix={}
    for t in ce:
        for j in t:
            if j not in ix: n=bv.find_nearest(V[j])[1]; ix[j]=len(co); co.append(V[j]+n*.0006); nr.append(n)
        fc.append(tuple(ix[j] for j in t)); mi.append(0); uv+=[(float((ang(V[j].x,V[j].y)/TH+1)/2),(V[j].z-Z0)/(Z1-Z0)) for j in t]
    # each hair is drawn: thin, tapering, leaning its own way; a faint shade beneath, in uneven patches like real growth
    M=area(GX,GY,GZ,tipo,.009); u=np.linspace(0,1,N); no=np.zeros((N,N))
    for f_ in (14,40): r_=rg.rand(f_,f_); k_=np.linspace(0,f_-1,N); t_=np.stack([I(k_,np.arange(f_),x) for x in r_]); no+=np.stack([I(k_,np.arange(f_),x) for x in t_.T],1)/2
    ma=.72+.56*(no-.0); curta=not nf and cob>1; fundo=(.50 if curta else .20) if not nf else min(.90,.30+.28*cob); A=np.clip(M**1.2*fundo*(ma if not nf else 1),0,1); C=np.ones((N,N,3))*np.array([.125,.085,.062] if curta else [.150,.105,.080] if not nf else [.120,.080,.056])
    q=int(N*N*(.075 if curta else .021 if not nf else .040)); yy=rg.randint(24,N-24,q); xx=rg.randint(16,N-18,q); ok=rg.rand(q)<np.clip(M[yy,xx]**1.4*(ma[yy,xx] if not nf else 1),0,1); yy,xx=yy[ok],xx[ok]; q=len(yy); L_=rg.randint(9,17,q)+(4 if curta else 0); inc=rg.normal(0,.28,q)
    gx_,gz_=GX[yy,xx],GZ[yy,xx]; big=(gz_>1.5545)&(np.abs(gx_)<.037)&(GY[yy,xx]<-.050); inc=np.where(big,np.sign(gx_)*(.35+.75*np.clip(np.abs(gx_)/.02,0,1))+inc*.6,inc); cr=np.array([.150,.098,.066])*((.25+.95*rg.rand(q)**1.2) if curta else (.40+.85*rg.rand(q)**1.3) if not nf else (.35+.95*rg.rand(q)))[:,None]
    for r in range(22):
        v=r<L_; x_=xx+inc*r; c0=np.floor(x_).astype(int); f1=x_-c0; al=.92*(1-(r/L_)**2)
        for d_,w_ in ((0,1-f1*.6),(1,.4+f1*.6)):
            i_,j_,a_=(yy-r)[v],np.clip(c0+d_,0,N-1)[v],(al*w_)[v]; m_=a_>A[i_,j_]; A[i_[m_],j_[m_]]=a_[m_]; C[i_[m_],j_[m_]]=cr[v][m_]
    im=bpy.data.images.new(nome,N,N,alpha=True); d=np.ones((N,N,4),np.float32); d[...,:3]=C; d[...,3]=A; im.pixels.foreach_set(d.ravel()); im.filepath_raw=PD+''+nome+'.png'; im.file_format='PNG'; im.save(); im.pack()
    # strands
    if nf:
        F=[t for t in tr if area(*(P[list(t)].mean(0)),tipo,.004)>.25]; Q=P[np.array(F)]; ar=np.linalg.norm(np.cross(Q[:,1]-Q[:,0],Q[:,2]-Q[:,0]),axis=1); cm=Q.mean(1); lb=(cm[:,2]>1.5545)&(cm[:,1]<-.055)&(np.abs(cm[:,0])<.036); dm=.55*math.sqrt(ar.sum()/2/nf); ar=ar*np.where(lb,2.6,1); pts=np.zeros((0,3))
        for i in range(nf*12):
            if len(pts)>=nf: break
            t=Q[rg.choice(len(F),p=ar/ar.sum())]; u,v=rg.rand(2); u,v=(1-u,1-v) if u+v>1 else (u,v); c=t[0]+(t[1]-t[0])*u+(t[2]-t[0])*v
            if rg.rand()<area(*c,tipo,.005) and (len(pts)==0 or ((pts-c)**2).sum(1).min()>(dm*(.55 if c[2]>1.5545 and c[1]<-.055 and abs(c[0])<.036 else 1))**2): pts=np.vstack([pts,c])
        for c in pts[np.argsort(pts[:,2])]:
            p,n,_,_=bv.find_nearest(Vector(c)); bi=c[2]>1.5545 and c[1]<-.055 and abs(c[0])<.036; qx=(1-st(abs(c[0]),.012,.045))*(1-st(c[2],1.530,1.548)); borda=float(area(*c,tipo,.012)); k=2 if LV else 3
            if bi: d=Vector((math.copysign(.35+.65*min(1,abs(c[0])/.012),c[0]),-.10,-.80)); L=min(comp*.70,.0105)*(.80+.35*rg.rand())*(.62+.38*min(1,abs(c[0])/.016)); lf=min(lift0,.0026)*.75
            else: d=Vector((-.10*c[0]/.05,-.25*qx,-1)); L=comp*(.55+.75*qx)*(.75+.5*rg.rand())*(.30+.70*borda); lf=lift0*(.7+.9*qx)*(.4+.6*borda)
            if not bi and L<(.0052 if comp<.01 else .0062): continue   # too short to be a strand: it would show as a dot; the drawn hairs do it
            d+=Vector(rg.normal(0,.055 if bi else .13,3)); d-=n*d.dot(n); d.normalize(); X=[p-n*.0008]; q=p.copy()
            for i in range(1,k+1):
                t=i/k; q=q+d*(L/k); a,m,_,ds=bv.find_nearest(q); s_=(q-a).dot(m); h=lf*math.sin(min(1,t*1.2)*math.pi*.6)
                q=a+m*max(h,.0012) if ds<.010 and c[2]>1.522 else (q+n*lf*.35 if s_>.0012 else a+m*.0014); X.append(q.copy()); m2=n if ds>.010 else m; d-=m2*d.dot(m2)*.8; d+=Vector((0,0,-.25)); d.normalize()
            o=len(co); u0=rg.randint(TX)/TX; w=(1.35 if LV else 1)*(.0050+.0022*rg.rand())*(.62 if bi else 1)*(1.15 if comp>.012 else .72); fl=rg.rand()<.5
            for i,x in enumerate(X):
                t=i/k; e=(X[min(i+1,k)]-X[max(i-1,0)]).normalized(); sd=e.cross(n).normalized(); ww=w*(.55+.45*borda)*(1-.72*t)
                for s in (-1,1): co.append(x+sd*ww*s*.5); nr.append((n*.85+sd*s*.25+e*.15).normalized())
            for i in range(k):
                a=o+i*2; fc.append((a,a+1,a+3,a+2)); mi.append(1); l,r=u0+.006,u0+1/TX-.006; l,r=(r,l) if fl else (l,r); uv.extend([(l,i/k),(r,i/k),(r,(i+1)/k),(l,(i+1)/k)])
    m=bpy.data.meshes.new(nome); m.from_pydata(co,[],fc); u=m.uv_layers.new(name='UVMap'); u.data.foreach_set('uv',np.array(uv,np.float32).ravel()); m.polygons.foreach_set('use_smooth',[True]*len(fc)); m.materials.append(mat(nome,im,True))
    if nf: m.materials.append(mat(nome+'_fio',folha()))
    m.polygons.foreach_set('material_index',mi); m.use_auto_smooth=True; m.normals_split_custom_set_from_vertices([tuple(n) for n in nr])
    o=bpy.data.objects.new(nome,m); bpy.context.scene.collection.objects.link(o)
    for i,c in enumerate(co):   # moves with the skin it grows from
        j=int(((P-np.array(c[:]))**2).sum(1).argmin())
        for q in b.data.vertices[j].groups:
            if q.weight>.004: (o.vertex_groups.get(GN[q.group]) or o.vertex_groups.new(name=GN[q.group])).add([i],q.weight,'REPLACE')
    a=o.modifiers.new('a','ARMATURE'); a.object=arm; bpy.data.libraries.write(PD+''+nome+'.blend',{o}); print('V',nome,'tri',sum(len(x)-2 for x in fc))
faz('barba_rala','barba',.55,0,0,0,1)
faz('barba_curta','barba',1.7,0,0,0,2)
faz('barba_cheia','barba',2.4,2500,.0190,.0060,3)
faz('cavanhaque','cavanhaque',2.0,1500,.0120,.0040,4)
faz('bigode','bigode',2.0,900,.0140,.0032,5)
