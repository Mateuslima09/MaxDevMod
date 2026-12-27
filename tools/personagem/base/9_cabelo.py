# Hair in strands: narrow cards with a strand picture, grown from the scalp, combed; the clipped hair painted beneath closes gaps.
import bpy,sys,math,numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree
S=sys.argv[-1]; b=bpy.data.objects['corpo']; arm=[a for a in bpy.data.objects if a.type=='ARMATURE'][0]; rg=np.random.RandomState(11)
import os; LV=os.environ.get('LEVE')=='1'; PD=S+('/leve/pecas/' if LV else '/pecas/')   # LEVE=1: fewer, wider cards for the game
line=lambda y: float(np.interp(y,[-.10,-.078,-.062,-.047,-.034,-.024,-.010,.006,.030,.045,.075,.12],[1.698,1.697,1.692,1.676,1.655,1.622,1.622,1.644,1.638,1.590,1.560,1.553]))
V=[v.co.copy() for v in b.data.vertices]; b.data.calc_loop_triangles(); tr=[t.vertices[:] for t in b.data.loop_triangles]; bv=BVHTree.FromPolygons(V,tr)
ss=lambda t:(lambda u:u*u*(3-2*u))(min(max(t,0),1))
def ok(c): return c.z>line(c.y) and not (abs(c.x)>.0755 and -.010<c.y<.046 and c.z<1.654) and not (c.y>.030 and c.z<1.565+.003*math.sin(c.x*300))
F=[t for t in tr if ok((V[t[0]]+V[t[1]]+V[t[2]])/3) and (V[t[0]]+V[t[1]]+V[t[2]]).z/3>1.535]; ar=np.array([((V[t[1]]-V[t[0]]).cross(V[t[2]]-V[t[0]])).length/2 for t in F]); print('V couro',ar.sum())
def sorte(n,dmin,cond):
    if LV: n,dmin=int(n*.42),dmin*1.45
    out=[]; i=0
    while len(out)<n and i<n*14:
        i+=1; t=F[rg.choice(len(F),p=ar/ar.sum())]; u,v=rg.rand(2)
        if u+v>1: u,v=1-u,1-v
        c=V[t[0]]+(V[t[1]]-V[t[0]])*u+(V[t[2]]-V[t[0]])*v
        if ok(c) and cond(c) and all((c-o).length>dmin for o in out): out.append(c)
    return out
co=[];fc=[];uv=[];nr=[]; TX=8
def mecha(c,topo,camada,nuca=False):
    p,n,_,_=bv.find_nearest(c); top=ss((c.z-1.672)/.045); fr=ss((-.015-c.y)/.055); part=c.x+.028  # parting on his right
    lado=1 if part>0 else -1
    if topo:   # combed across from the parting, lifted at the front
        at=ss((c.y-.035)/.05); d=Vector((lado*(.80 if part>0 else .75)*(1-.75*at),-.25+.45*(1-fr)+.40*fr+.75*at,.05-.35*at)); L=(.040+.020*fr+.006*rg.rand())*(1 if part>0 else .62)*(1-.18*camada); lift=(.0055+.0060*fr+.0025*rg.rand())*(1-.30*camada); lift*=(1-.70*at)*(.55 if abs(part)<.008 else 1)*(1-.45*ss((c.z-1.722)/.012)*(1-fr)); w=.0085+.004*rg.rand(); k=5
    else:
        d=Vector((0,.55 if c.y<.05 else .15,-1)); L=.008+.019*ss((c.z-1.585)/.085)+.004*rg.rand(); lift=.0012+.0042*ss((c.z-1.615)/.06); w=.0075+.003*rg.rand(); k=3
        if c.y>.030: L=min(L,max(.007,c.z-1.557+.006*rg.rand()))
        if nuca: L=max(L,.010); lift*=.55; w*=1.15
    if LV: k=3 if topo else 2; w*=1.65
    d+=Vector(rg.normal(0,.16 if topo else .12,3)); d-=n*d.dot(n); d.normalize(); P=[p-n*.0012]; q=p.copy(); tw=rg.normal(0,.10); bend=rg.normal(0,.35)
    for i in range(1,k+1):
        t=i/k; q=q+d*(L/k); a,m,_,_=bv.find_nearest(q); h=lift*(1.30*math.sin(min(1,t*1.25)*math.pi*.62))*(1-.42*t*t); q=a+m*max(h,.0021); P.append(q.copy()); d=d+Vector((0,0,-.22*t if topo else -.1))+m.cross(d)*bend/k*.5; d-=m*d.dot(m); d.normalize(); q=a+m*max(h,.0021)
    o=len(co); u0=(rg.randint(TX-3,TX-1) if nuca else rg.randint(TX-3))/TX; fl=rg.rand()<.5
    for i,x in enumerate(P):
        t=i/k; e=(P[min(i+1,k)]-P[max(i-1,0)]).normalized(); a,m,_,_=bv.find_nearest(x); sd=e.cross(m); sd.normalize(); sd=(sd+m*tw).normalized(); ww=w*(.80+.30*math.sin(t*math.pi))*(1-.25*t)
        for s in (-1,1): co.append(x+sd*ww*s*.5+m*(-.0009*abs(s)*(0 if i==0 else 1))); nr.append(((m*.80+sd*s*.28+e*.22+Vector((0,0,.12))).normalized()))
    for i in range(k):
        a=o+i*2; fc.append((a,a+1,a+3,a+2)); l,r=(u0+.004,u0+1/TX-.004); l,r=(r,l) if fl else (l,r); uv.extend([(l,i/k),(r,i/k),(r,(i+1)/k),(l,(i+1)/k)])
tz=lambda c:c.z>1.688 or (c.z>1.678 and c.y<-.02)
for c in sorted(sorte(900,.0038,lambda c:not tz(c)),key=lambda c:c.z): mecha(c,False,0)
for c in sorted(sorte(1150,.0019,lambda c:c.y>.026 and c.z<1.640),key=lambda c:c.z): mecha(c,False,0,True)
for cam in (1,0):
    for c in sorted(sorte(430,.0046,tz),key=lambda c:-abs(c.x+.028)): mecha(c,True,cam)
for c in sorte(110,.0020,lambda c:c.y<-.048 and abs(c.x+.028)<.022): mecha(c,True,1)
for c in sorte(150,.0030,lambda c:tz(c) and abs(c.x+.028)<.0055 or (c.y>.05 and 1.682<c.z<1.712)): mecha(c,True,0)
# fine short hairs along the forehead: the hairline fades in instead of starting as a cut
for c in sorte(420,.0016,lambda c:c.y<-.012 and c.z<line(c.y)+.007 and c.z>1.634): mecha(c,c.z>1.668,1,False)
for c in sorte(130,.0014,lambda c:c.y<-.040 and abs(c.x+.028)<.012 and c.z<line(c.y)+.016): mecha(c,True,1)   # the front of the parting stays closed
# a thin cap of hair under the strands: no gap shows the scalp
ix={}
def capa(j):
    if j not in ix: a,mm,_,_=bv.find_nearest(V[j]); ix[j]=len(co); co.append(V[j]+mm*.0013); nr.append((mm*.85+Vector((0,0,.15))).normalized())
    return ix[j]
dentro=lambda c:c.z>line(c.y)+(-.001 if c.y<-.045 and abs(c.x+.028)<.020 else .009 if c.y<-.045 else .008 if c.y<-.005 else .006) and not (abs(c.x)>.073 and -.014<c.y<.050 and c.z<1.660) and not (c.y>.030 and c.z<1.568)
for t in tr:
    if all(dentro(V[j]) for j in t):
        fc.append(tuple(capa(j) for j in t)); uv.extend([((TX-1+.06+.88*abs((math.atan2(V[j].x,V[j].y-.02)*2.5)%2-1))/TX,min(.98,max(.02,(1.74-V[j].z)/.21))) for j in t])
print('V capa',len(ix))
m=bpy.data.meshes.new('cabelo'); m.from_pydata(co,[],fc); u=m.uv_layers.new(name='UVMap'); u.data.foreach_set('uv',np.array(uv,np.float32).ravel()); m.polygons.foreach_set('use_smooth',[True]*len(fc)); m.use_auto_smooth=True; m.normals_split_custom_set_from_vertices([tuple(n) for n in nr])
# strands
H,Wd=1024,1024; A=np.zeros((H,Wd)); C=np.zeros((H,Wd,3)); C[:]=(.13,.088,.060); D=np.zeros((H,Wd)); cw=Wd//TX; Y=np.arange(H)/H
for q in range(TX):
    for i in range(74 if q<TX-3 else 150):
        x0=q*cw+cw*(.10+.80*rg.rand()); x1=x0+rg.normal(0,cw*.06); en=.50+.49*rg.rand()**.75 if q<TX-3 else .30+.69*rg.rand()**.6; amp=rg.normal(0,cw*.025); ph=rg.rand()*6; to=np.array([.235,.155,.102])*(.62+.62*rg.rand()**1.2); wd=.55+.55*rg.rand() if q<TX-3 else .4+.5*rg.rand()
        for r in range(int(H*(.16*rg.rand()**1.5 if q<TX-3 else 0)),int(H*en)):
            t=r/H; x=x0+(x1-x0)*t+amp*math.sin(ph+t*5); x=min(max(x,q*cw+4),(q+1)*cw-5); w=wd*(1-ss((t/en-.72)/.28)*.85); a=int(x-w);e=int(x+w)+1; A[r,a:e+1]=1; C[r,a:e+1]=to*(.62+.42*min(1,t*2.2))
a0=(TX-1)*cw; A[:,a0:]=1; ru=np.repeat(rg.rand(1,cw),H,0); ru=.6*ru+.4*np.repeat(rg.rand(H//16,cw),16,0); C[:,a0:]=np.array([.235,.152,.098])*(.55+.60*ru)[...,None]
im=bpy.data.images.new('cabelo',Wd,H,alpha=True); d=np.ones((H,Wd,4),np.float32); d[...,:3]=C; d[...,3]=A; im.pixels.foreach_set(d.ravel()); im.filepath_raw=PD+'cabelo.png'; im.file_format='PNG'; im.save(); im.pack()
t=bpy.data.materials.new('cabelo'); t.use_nodes=True; k=t.node_tree; p=k.nodes['Principled BSDF']; i=k.nodes.new('ShaderNodeTexImage'); i.image=im; k.links.new(i.outputs[0],p.inputs[0]); k.links.new(i.outputs[1],p.inputs['Alpha']); p.inputs['Roughness'].default_value=.85; p.inputs['Specular'].default_value=.06; t.use_backface_culling=True; t.blend_method='CLIP'; t.alpha_threshold=.5; t.shadow_method='CLIP'; m.materials.append(t)
o=bpy.data.objects.new('cabelo',m); bpy.context.scene.collection.objects.link(o); o.vertex_groups.new(name='mixamorig:Head').add(list(range(len(co))),1,'REPLACE'); a=o.modifiers.new('a','ARMATURE'); a.object=arm
bpy.data.libraries.write(PD+'cabelo.blend',{o}); print('V cabelo tri',sum(len(x)-2 for x in fc))
