# Peeing and smoking, for each person (owner 2026-12-28): the tenth and eleventh gestures, put after sitting in `gesture1` (the
# way back) and `gesture2` (raised, then going on), written straight in the game's .pma files.
#   blender -t 2 -b <player.blend> --python fuma_todos.py -- <pis> <old anim dir> <new anim dir> <picture prefix or -> <who>
# The body's tools (IK, skin, writing) are sitting's (`../cadeira/senta_todos.py`). Says where the cigarette, the mouth and the
# stream are, in the person's own space (x right, y up, z back), for `tabela_fumo.js`.
import sys,os,json,math
CAD=os.path.dirname(os.path.abspath(__file__))+'/../cadeira'
t=open(CAD+'/senta_todos.py',encoding='utf-8').read().replace('os.path.dirname(os.path.abspath(__file__))','CAD').replace('(2384,716)','(2434,834)')
ini,resto=t.split('P0=dict(')[0],t.split('# the mesh, to fit each body to the cloth')[1]
exec(ini); exec(resto.split('def folga(W)')[0]); exec('def grava'+resto.split('def grava')[1].split("grava('gesture1.pma'")[0])
XIXI=(30,24,360); FUMO=(34,26,720)   # raised, lowered, and going on (the cigarette: four breaths of it, `CICLO` each; no
CICLO=180                                # loop in the file is gone round: sending it back takes the game too long)
Y0=pele(W0); mist=lambda a,b,k:a+(b-a)*k
def frente(z,l=.05,h=.02,lim=None):
    k=(abs(Y0[:,0]-CX)<l)&(abs(Y0[:,2]-z)<h); return Y0[k,1].min()
cab=W0['head'][:3,3]; topo=Y0[:,2].max()
HZ=hip[2]-.045; FR=min(frente(HZ,.07,.03),frente(HZ+.06,.07,.03))
PAL={}
for l in ('l_','r_'):   # where the palm faces, in the hand's own space: down, at rest (arms out)
    M=C@R[l+'hand']; f=u((C@R[l+'index1'])[:3,3]-M[:3,3]); p=V(0,0,-1); PAL[l]=np.linalg.inv(M[:3,:3])@u(p-f*(p@f)); print('Q palma',l,'dedos no repouso',f.round(2))
def palma_dos_ossos(l):
    # square to the hand's own bones, to the side its fingers curl to
    h,a=W0[l+'hand'][:3,3],W0[l+'index1'][:3,3]; ult=next((d for d in ('pinky','ring','middle') if l+d+'1' in W0),None)
    if ult is None: return None
    n=u(np.cross(a-h,W0[l+ult+'1'][:3,3]-h)); c=V(0,0,0)
    for d in ('index',ult):
        j=sorted(k for k in nn if k.startswith(l+d)); c=c+W0[j[-1]][:3,3]-W0[j[0]][:3,3]
    return n if n@(c-u(a-h)*(c@u(a-h)))>0 else -n
for l in PAL:   # (one whose rest is with the arms down had it a quarter turn off: owner 2026-12-29, "the hand isn't holding it right")
    n=palma_dos_ossos(l); M=W0[l+'hand'][:3,:3]
    if n is not None:
        g=math.degrees(math.acos(max(-1,min(1,n@u(M@PAL[l]))))); print('Q palma',l,'pelos ossos: muda',round(g),'graus')
        if g>40: PAL[l]=np.linalg.inv(M)@n
def palma(s,l): f=u(s.p(l+'index1')-s.p(l+'hand')); p=s.W[l+'hand'][:3,:3]@PAL[l]; return u(p-f*(p@f))
def braco(s,l,x,alvo,cot,f1,pal1,m,pega=None):
    """The hand `m` of the way to `alvo` (its wrist, or what `pega` gives of it), fingers along `f1`, palm facing `pal1`."""
    if m<=0: return
    livre=s.p(l+'hand'); e=u(livre-s.p(l+'arm')); c0=s.p(l+'forearm')-s.p(l+'arm'); c0=c0-e*(c0@e); c0=u(c0) if np.linalg.norm(c0)>1e-4 else V(0,1,0)
    f=u(s.p(l+'index1')-s.p(l+'hand')); F0,P0_=f,palma(s,l); ft=u(mist(F0,f1,m)); pt=mist(P0_,pal1,m); pt=u(pt-ft*(pt@ft)); w=alvo.copy()
    for k in range(5 if pega else 1):
        s.ik(l+'arm',l+'forearm',l+'hand',mist(livre,w,m),mist(c0,u(cot),m))
        for metade in (.5,1.):
            f=u(s.p(l+'index1')-s.p(l+'hand')); s.gira(l+'hand',leva(f,ft)); f=u(s.p(l+'index1')-s.p(l+'hand')); a=palma(s,l); g=math.atan2(f@np.cross(a,pt),a@pt)
            if metade==.5 and k==0:
                eixo=s.p(l+'hand')-s.p(l+'forearm'); s.gira(l+'forearm',rot(eixo,g*.55*(1 if u(eixo)@f>-.2 else 0)))
            else: s.gira(l+'hand',rot(f,g))
        if pega: w=w+(alvo-pega(s))
def entre(s):
    # between the first two fingers, by their middle joint
    f,p=u(s.p('r_index1')-s.p('r_hand')),palma(s,'r_'); lado=np.cross(f,p); polegar=s.p('r_thumb1')-s.p('r_hand'); lado=lado*(-1 if lado@polegar>0 else 1); return s.p('r_index2')*.6+s.p('r_index3')*.4+lado*.011
def cigarro(s):
    return entre(s),-palma(s,'r_')   # out of the back of the hand
def xixi(t,sopro=0.):
    s=Corpo(); d=sm(t/.8); alvo=hip+V(0,-.022,-.006)*d
    for n in desc['hips']: s.W[n][:3,3]+=alvo-hip
    s.gira('hips',rx(-4*d),alvo)
    for n,q in (('spine',3),('spine1',3),('spine2',2)): s.gira(n,rx(q*d-.35*sopro))
    s.gira('neck',rx(7*d+.4*sopro)); s.gira('head',rx(11*d+.6*sopro))
    for l,x in LADO:
        pe=W0[l+'foot'][:3,3]; p=pe+V(x*.045,0,0)*d; p[2]+=.03*math.sin(math.pi*min(1,t/.7))*(l=='r_'); s.ik(l+'upleg',l+'leg',l+'foot',p,polo0(l+'upleg',l+'leg',l+'foot'))
        T=W0[l+'foot'].copy(); T[:3,3]=s.p(l+'foot'); M=T@np.linalg.inv(s.W[l+'foot'])
        for n in desc[l+'foot']: s.W[n]=M@s.W[n]
        y=.012*(l=='l_')
        braco(s,l,x,V(CX+x*.088,FR-.062-y,HZ+.062+y),V(x*.9,.55,-.35),u(V(-x*.74,-.18,-.62)),V(0,1,-.12),sm((t-.12)/.88))
    if REF: axilas(s)
    return s.W
BZ=cab[2]+.0; BOCA=None
MEDIDA=dict(woman=.045,obra=.026,chapeu=.021,tatuado=.014)
def acha_boca():
    # the lips: under the nose's tip, the most forward place between it and the chin
    k=(abs(Y0[:,0]-CX)<.015)&(Y0[:,2]>cab[2]-.03)&(Y0[:,2]<cab[2]+.14); P=Y0[k]; z=np.arange(cab[2]-.01,cab[2]+.125,.004)
    y=np.array([P[abs(P[:,2]-q)<.007,1].min() if (abs(P[:,2]-q)<.007).any() else 9 for q in z]); print('Q perfil',round(cab[2],3),[(round(a-cab[2],3),round(b,3)) for a,b in zip(z,y)][::2])
    # the nose's tip: the first place, going up, more forward than what's 2 cm over and under it
    c=[i for i in range(6,len(z)-6) if y[i]<=y[i-5:i+6].min() and y[i]<y[i+5]-.004]; nariz=z[c[-1]] if c else z[y.argmin()]
    # glasses or a brim over it: as measured on the face
    q=cab[2]+MEDIDA[QUEM] if QUEM in MEDIDA else nariz-.034; return V(CX,y[abs(z-q).argmin()],q),nariz
BOCA,NARIZ=acha_boca()
def fuma(t,b=0.,sopro=0.,cabeca=0.,falta=0.):
    """`t` raised, `b` of the way to the mouth."""
    s=Corpo()
    for n,q in (('spine',.3),('spine1',.4),('spine2',.4)): s.gira(n,rx(-1.3*q*sopro))
    s.gira('neck',rx(-2*cabeca+1.5*b)); s.gira('head',rx(-7*cabeca+3*b))
    m=sm(t); H=s.W['head']@np.linalg.inv(W0['head']); boca=(H@np.r_[BOCA,1])[:3]
    o=s.p('r_arm'); baixo=V(o[0]+.055,min(o[1]-.27,FR-.09),o[2]-.30); q=sm(b); alto=boca+V(-.004,-.024,.002)
    alvo=mist(baixo,alto,q)+V(-.02,-.07,0)*math.sin(math.pi*q)
    f1=u(mist(u(V(.42,-.80,.36)),u(V(.62,.16,.72)),q)); pal=u(mist(u(V(.80,.40,-.30)),V(.12,1,-.12),q))
    braco(s,'r_',-1,alvo+falta,mist(V(-.45,.45,-.8),V(-.62,-.10,-.75),q),f1,pal,m,entre)
    if REF:
        axilas(s)   # which moves the arm a little: once more, by what it's off
        if type(falta) is float and m>0: return fuma(t,b,sopro,cabeca,(alvo-entre(s))*m)
    return s.W,s
def ciclo(f):
    b=sm((f-70)/25) if f<125 else 1-sm((f-125)/27); puxa=sm((f-92)/28)*(1-sm((f-148)/26)); cab_=sm((f-146)/14)*(1-sm((f-164)/16)); return dict(b=b,sopro=puxa+.18*math.sin(math.tau*f/90)*(1-puxa),cabeca=cab_)
sobe,desce,volta=XIXI; X_n=[xixi(f/sobe) for f in range(sobe)]+[xixi(1,math.sin(math.tau*f/72)) for f in range(volta+2)]; X_v=[xixi(1-f/desce) for f in range(desce+1)]
sobe,desce,volta=FUMO; F_=[fuma(f/sobe,**{**ciclo(0),'sopro':0}) for f in range(sobe)]+[fuma(1,**ciclo(f%CICLO)) for f in range(volta+2)]; F_n=[w for w,_ in F_]; F_v=[fuma(1-f/desce)[0] for f in range(desce+1)]
for q in (xixi(0),fuma(0)[0]): e=max((np.abs(q[n]-W0[n]).max(),n) for n in nn); assert e[0]<2e-3,e
for nome,seq in (('xixi',X_n),('xixi volta',X_v),('fuma',F_n),('fuma volta',F_v)):
    q=np.array([[w[n][:3,3] for n in nn] for w in seq]); s=np.linalg.norm(np.diff(q,axis=0),axis=2); i=np.unravel_index(s.argmax(),s.shape); print('Q',nome,'maior passo',round(s.max()*100,1),'cm em',nn[i[1]],'quadro',i[0])
# the way back from each of a gesture's eight eighths, as the file has them (`Gesture::goes`): one kept uses the first alone
bloco=lambda v:[v[0]]*2+v[1:]+[v[-1]]*4
# (sitting's block, the last there, is its first eighth alone: the rest of its eight don't exist, `Gesture::goes` knows)
grava('gesture1.pma',b1,n1,k1,at1,ix1,F1,bloco(X_v)+bloco(F_v)); grava('gesture2.pma',b2,n2,k2,at2,ix2,F2,X_n+F_n)
jogo=lambda v:[round(float(-(v[0])),4),round(float(v[2]),4),round(float(v[1]),4)]
tab=[]
for w,s in F_[:sobe+CICLO+1]:
    p,d=cigarro(s); tab.append(jogo(p)+jogo(d))
H=[(lambda H:jogo((H@np.r_[BOCA,1])[:3]))(w['head']@np.linalg.inv(W0['head'])) for w,_ in F_]
print('Q FUMO',QUEM,json.dumps(dict(cig=tab,boca=H[sobe+155],xixi=jogo(V(CX,FR-.075,HZ-.012)))))
d=[np.linalg.norm(np.array(a[:3])-np.array(b)) for a,b in zip(tab,H)]; print('Q boca',BOCA.round(3),'nariz',round(NARIZ,3),'cigarro-boca minimo',round(min(d),3),'no quadro',int(np.argmin(d)),'direcao la',tab[int(np.argmin(d))][3:])
if FOTO!='-':
    from mathutils import Matrix
    for a in list(o.modifiers): o.modifiers.remove(a)
    sc=bpy.context.scene
    for a in list(sc.objects):
        if a is not o: a.hide_render=True
    for a in [a for a in sc.objects if a.type=='LIGHT']: bpy.data.objects.remove(a)
    for i in range(len(m.materials)): m.materials[i]=cadeira.mat('liso%d'%i,((.55,.33,.22),(.16,.22,.34),(.42,.40,.36),(.12,.12,.13))[i%4],.75)
    o.parent=None; o.matrix_world=Matrix.Identity(4); m.use_auto_smooth=False
    if m.shape_keys: o.shape_key_clear()
    bpy.ops.mesh.primitive_cylinder_add(radius=.004,depth=.084); cg=bpy.context.object; cg.data.materials.append(cadeira.mat('cig',(.95,.95,.92),.8))
    sc.render.engine='BLENDER_EEVEE'; sc.view_settings.view_transform='Standard'; w=bpy.data.worlds.new('w'); w.color=(.3,.31,.33); w.use_nodes=False; sc.world=w; sc.eevee.use_gtao=True; sc.render.film_transparent=False
    for e,r in ((2.4,(.9,0,-.5)),(1.2,(1.1,0,2.4)),(1.0,(1.2,0,.6))): l=bpy.data.objects.new('l',bpy.data.lights.new('l','SUN')); l.data.energy=e; l.rotation_euler=r; sc.collection.objects.link(l)
    c=bpy.data.objects.new('c',bpy.data.cameras.new('c')); sc.collection.objects.link(c); sc.camera=c; c.data.type='ORTHO'; c.data.clip_start=.01; sc.render.image_settings.file_format='JPEG'; sc.render.resolution_x=sc.render.resolution_y=420; sc.render.resolution_percentage=100
    from mathutils import Vector
    if os.environ.get('ROSTO'):   # the face alone, a line each 2 cm from the head's joint
        m.vertices.foreach_set('co',Y0.ravel()); m.update(); cg.hide_render=True; c.data.ortho_scale=.3
        for k in range(-1,9): bpy.ops.mesh.primitive_cube_add(size=1,location=(CX+.12,Y0[:,1].min()-.1,cab[2]+k*.02)); q=bpy.context.object; q.scale=(.06 if k%5 else .12,.001,.0012); q.data.materials.append(cadeira.mat('r',(1,0,0),.9))
        for i,g in enumerate((0,-90)): g=math.radians(g); c.location=(CX+math.sin(g)*4,D0-math.cos(g)*4 if i==0 else BOCA[1]+.05,cab[2]+.07); c.rotation_euler=(math.pi/2,0,g); sc.render.filepath='%s_rosto%d.jpg'%(FOTO,i); bpy.ops.render.render(write_still=True)
        sys.exit()
    fb=sobe+110; fr=sobe+20
    for i,(W,cs,g,e,z,t) in enumerate(((X_n[-1],None,-35,8,1.0,1.95),(X_n[-1],None,-90,4,1.0,1.1),(X_n[-1],None,155,8,1.0,1.95),(F_n[fr],F_[fr][1],-40,8,1.25,1.2),(F_n[fb],F_[fb][1],-40,6,1.45,.8),(F_n[fb],F_[fb][1],0,4,1.45,.8))):
        m.vertices.foreach_set('co',pele(W).ravel()); m.update(); cg.hide_render=cs is None
        if cs:
            p,d=cigarro(cs); cg.location=p+d*.017; cg.rotation_mode='QUATERNION'; cg.rotation_quaternion=Vector(d).to_track_quat('Z','Y')
        g,e=math.radians(g),math.radians(e); c.data.ortho_scale=t; c.location=(CX+math.sin(g)*4*math.cos(e),D0-.05-math.cos(g)*4*math.cos(e),z+4*math.sin(e)); c.rotation_euler=(math.pi/2-e,0,g); sc.render.filepath='%s_%02d.jpg'%(FOTO,i); bpy.ops.render.render(write_still=True)
