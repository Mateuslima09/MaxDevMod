# natural skin tone: blender -b --python pele.py -- <base> <in.blend> <out.blend>
import sys; S,I,O=sys.argv[-3:]; sys.path.insert(0,S)
from pecas_np import *
mn=lambda a,r:mx(a,r,np.minimum); bpy.ops.wm.open_mainfile(filepath=I); o=bpy.data.objects['corpo']; ims=[]
for m in o.data.materials:
    for n in m.node_tree.nodes:
        if n.type=='TEX_IMAGE' and n.image and n.image not in ims: ims.append(n.image)
def lê(im): w,h=im.size; X=np.empty(w*h*4,np.float32); im.pixels.foreach_get(X); return X.reshape(h,w,4)
def masc(C): r,g,b=C[...,0],C[...,1],C[...,2]; t=lambda x,a,b_:np.clip((x-a)/(b_-a),0,1); return t((r-b)/r.clip(.02),.07,.17)*t(r,.18,.32)*t(r-g,.005,.03)
D=[lê(i) for i in ims]; px=np.concatenate([d[...,:3][masc(d)>.95][::7] for d in D]); med=np.median(px,0); alvo=np.array([.745,.545,.425]); k=alvo/med; print('W pele media',med.round(3),'fator',k.round(3),[i.name for i in ims])
me=o.data; ul=me.uv_layers.active.data
def olhos(im):   # where the eyes are in this picture
    h,w=im.size[1],im.size[0]; E=np.zeros((h,w),np.float32); ok=[k for k,m in enumerate(me.materials) if any(n.type=='TEX_IMAGE' and n.image==im for n in m.node_tree.nodes)]
    q=np.array([[*ul[l].uv[:],v.x,v.z] for p in me.polygons if p.material_index in ok for l in p.loop_indices for v in [me.vertices[me.loops[l].vertex_index].co] if v.y<-.075 and abs(v.x)<.065 and 1.735<v.z<1.80])
    A=np.linalg.lstsq(np.c_[q[:,2:],np.ones(len(q))],q[:,:2],rcond=None)[0]; yy,xx=np.mgrid[0:h,0:w]
    for cx in (-.0386,.0446):
        c=np.array([cx,1.7685,1])@A; ru=abs(A[0,0])*.0165; rv=abs(A[1,1])*.0080; print('W olho',c.round(3),round(ru,3),round(rv,3)); E=np.maximum(E,np.clip(3-2.6*np.sqrt(((xx/w-c[0])/ru)**2+((yy/h-c[1])/rv)**2),0,1).astype(np.float32))
    return E
for im,d in zip(ims,D):
    C=d[...,:3].copy(); m0=masc(C).astype(np.float32); rosto='rosto' in im.name
    m=np.ones_like(m0) if rosto else mn(mx(m0,14),14)
    m=np.maximum(m0,m)
    if rosto: E=olhos(im); m=m*(1-E)+m0*E
    m=bl(m,2)[...,None]; l=C.mean(-1,keepdims=True); cr=C/l.clip(.02); good=(m0>.95).astype(np.float32)+1e-5
    g0=(m0>.95).astype(np.float32); esc=(24,60,140) if rosto else (12,24,48)
    def cheio(A):   # fill from the skin around, near first, far where there is none near: no visible border
        F=nb(A,g0+1e-6,esc[2])
        for r_ in esc[1::-1]: c_=np.clip(bl(g0,r_)*3,0,1)[...,None]; F=F*(1-c_)+nb(A,g0+1e-6,r_)*c_
        return bl(F,6)
    cb=cheio(cr.astype(np.float32)); falta=np.repeat(((1-m0)*(1-E if rosto else 1))[...,None],3,2); falta=np.clip(bl(falta.astype(np.float32),14 if rosto else 4)*1.8,0,1); cr=cr*(1-falta)+cb*falta
    L3=np.repeat(l,3,2).astype(np.float32); lb=cheio(L3)[...,:1]; lf=bl(L3,9 if rosto else 4)[...,:1]; w_=(1-E)[...,None] if rosto else falta[...,:1]
    l2=l-np.clip(lf-lb,0,None)*w_*.85; pico=np.clip(l2-lb-.05,0,None); l2=l2-pico*.6*w_
    if rosto: f2=np.clip(bl(falta[...,0],10)*2.2,0,1)[...,None]*w_*np.clip((l-lb+.10)/.05,0,1); L2=np.repeat(l2,3,2).astype(np.float32); l2=l2*(1-f2)+(bl(L2,16)+(L2-bl(L2,2)))[...,:1]*f2
    N=cr*l2*k; q=N.mean(-1,keepdims=True); N=np.clip(alvo.mean()+(q-alvo.mean())*.88+(N-q),0,1); d[...,:3]=C*(1-m)+N*m; im.pixels.foreach_set(d.ravel().astype(np.float32)); im.update(); im.pack(); print('W',im.name,'pele %.0f%%'%(100*m.mean()))
# the face picture's edge takes the colour the head has right beside it
ir=[k for k,i in enumerate(ims) if 'rosto' in i.name][0]; ic=1-ir; mt={}
for k,m in enumerate(me.materials):
    for n in m.node_tree.nodes:
        if n.type=='TEX_IMAGE' and n.image in ims: mt[k]=ims.index(n.image)
ar_={0:{},1:{}}; ch=lambda v:tuple(np.round(np.array(me.vertices[v].co[:])*2e4).astype(int))
for p in me.polygons:
    ls=list(p.loop_indices); 
    for a,b in zip(ls,ls[1:]+ls[:1]):
        ka,kb=ch(me.loops[a].vertex_index),ch(me.loops[b].vertex_index); ua,ub=np.array(ul[a].uv[:]),np.array(ul[b].uv[:]); ar_[mt[p.material_index]][(min(ka,kb),max(ka,kb))]=(ua,ub) if ka<kb else (ub,ua)
co_=[k for k in ar_[ir] if k in ar_[ic]]; F_=D[ir][...,:3]; G_=D[ic][...,:3]; h,w=F_.shape[:2]; am=lambda X,u:X[int(np.clip(u[1]*X.shape[0],0,X.shape[0]-1)),int(np.clip(u[0]*X.shape[1],0,X.shape[1]-1))]; Fb,Gb=bl(F_.copy(),2),bl(G_.copy(),2); Z=np.zeros((h,w,3),np.float32); P_=np.zeros((h,w),np.float32); dif=[]
for k in co_:
    (a,b),(c,e)=ar_[ir][k],ar_[ic][k]; n=max(2,int(np.hypot(*((b-a)*[w,h])))+1)
    for t in np.linspace(0,1,n):
        u=a+(b-a)*t; r=am(Gb,c+(e-c)*t)/am(Fb,u).clip(.03); dif.append(abs(r-1).mean()); y_,x_=int(np.clip(u[1]*h,0,h-1)),int(np.clip(u[0]*w,0,w-1)); Z[y_,x_]+=np.clip(r,.6,1.6); P_[y_,x_]+=1
Z/=P_[...,None].clip(1); P_=(P_>0).astype(np.float32); s_=w/1024; r1,r2,r3=int(6*s_),int(22*s_),int(60*s_); cor=nb(Z,P_+1e-9,r3)
for r_ in (r2,r1): c_=np.clip(bl(P_,r_)*r_*1.2,0,1)[...,None]; cor=cor*(1-c_)+nb(Z,P_+1e-9,r_)*c_
yy,xx=np.nonzero(P_); from mathutils.kdtree import KDTree; kd=KDTree(len(yy)); [kd.insert((float(x),float(y),0),i) for i,(y,x) in enumerate(zip(yy,xx))]; kd.balance(); g=256; ds=np.array([[kd.find((x*w/g,y*h/g,0))[2] for x in range(g)] for y in range(g)],np.float32); ds=ds[(np.arange(h)*g//h)][:,(np.arange(w)*g//w)]; ds=bl(ds,4); pe_=(1-ss(ds,0,95*s_))[...,None]
if len(co_): F_[:]=np.clip(F_*(1+(cor-1)*pe_),0,1); ims[ir].pixels.foreach_set(D[ir].ravel().astype(np.float32)); ims[ir].update(); ims[ir].pack()
print('W emenda',len(co_),'arestas, diferenca media %.3f'%np.mean(dif))
bpy.ops.wm.save_as_mainfile(filepath=O)
