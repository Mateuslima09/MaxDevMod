# Smoking, eating and drinking sitting on the beach chair, for each person (owner 2026-12-31): the body is sitting's own (the
# frame `../cadeira/senta_todos.py` left it at), the right arm goes from the chair's arm to what's held and back to it.
# Raised and going on: put last in `gesture1`, for sitting plays in the other. Lowered: last in `gesture2`, from which they go
# on sitting (`Gesturing::With`, `Without`). Runs after `../comer/todos.sh`.
#   blender -t 2 -b <player.blend> --python fuma_come_sentado.py -- <pis> <old anim dir> <new anim dir> <picture prefix or -> <who>
#   env TAB: where the tables of what's in the hand go (<TAB>_seat.bin the cigarette's, <TAB>_seat_eat.bin, <TAB>_seat_drink.bin)
import os
EU=os.path.dirname(os.path.abspath(__file__)).replace('\\','/'); __file__=EU+'/../comer/come_bebe.py'
t_eu=open(__file__,encoding='utf-8').read().split('ANDA=open(')[0].replace("'(2496,1982)')","'(2560,2774)')"); assert "'(2560,2774)')" in t_eu
# (the cigarette held a little higher than standing: clear of the thigh)
t_eu=t_eu.replace(".replace('(2434,834)'",".replace('o[2]-.30)','o[2]-.25)').replace('(2434,834)'"); assert "'o[2]-.25)'" in t_eu
A_eu,B_eu=t_eu.split("# the grip of the cab's hand"); exec(A_eu)
# sitting, as the file has it: 52 frames down, after the wheel's eight
BASE={n:C@m for n,m in corpo(F2[716+52].astype(float),ix2).items()}
assert W0['head'][2,3]-BASE['head'][2,3]>.2
def _comeca(s): s.W={n:np.array(m) for n,m in BASE.items()}
Corpo.__init__=_comeca
# the front of the body, as far before the shoulder as it is standing
FR+=BASE['r_arm'][1,3]-W0['r_arm'][1,3]
def confere(nome,seq):
    for q in (seq[0],): e=max((np.abs(q[n]-BASE[n]).max(),n) for n in nn); assert e[0]<2e-3,e
    q=np.array([[w[n][:3,3] for n in nn] for w in seq]); d=np.linalg.norm(np.diff(q,axis=0),axis=2); i=np.unravel_index(d.argmax(),d.shape); print('Q',QUEM,nome,'maior passo',round(d.max()*100,1),'cm em',nn[i[1]],'quadro',i[0])
V1,V2,CENAS=[],[],[]; jg=lambda v:[-v[0],v[2],v[1]]
bl=lambda v:[v[0]]*2+v[1:]+[v[-1]]*4
sobe,desce,volta=34,26,720
F_=[fuma(f/sobe,**{**ciclo(0),'sopro':0}) for f in range(sobe)]+[fuma(1,**ciclo(f%CICLO)) for f in range(volta+2)]; v=[fuma(1-f/desce)[0] for f in range(desce+1)]
confere('fuma',[w for w,_ in F_]); V1+=[w for w,_ in F_]; V2+=bl(v)
H=F_[sobe+155][0]['head']@np.linalg.inv(W0['head']); L=[jg((H@np.r_[BOCA,1])[:3])+[0,0,0]]
for w,s in F_[:sobe+CICLO+1]: p,d=cigarro(s); L.append(jg(p)+jg(d))
open(os.environ['TAB']+'_seat.bin','wb').write(b''.join(struct.pack('<6h',*[round(float(x)*1000) for x in l]) for l in L))
bo=[np.linalg.norm(np.array(l[:3])-np.array(jg((w['head']@np.linalg.inv(W0['head'])@np.r_[BOCA,1])[:3]))) for l,(w,_) in zip(L[1:],F_)]; print('Q',QUEM,'cigarro-boca minimo',round(min(bo),3),'no quadro',int(np.argmin(bo)))
for f in (20,sobe+20,sobe+110): CENAS.append((F_[f][0],)+tuple(cigarro(F_[f][1]))+(.005,.084))
exec("# the grip of the cab's hand"+B_eu)
for tipo in ('eat','drink'):
    prepara(tipo)
    N_=[parado(f/SOBE,0) for f in range(SOBE)]+[parado(1,f) for f in range(VOLTA+2)]; v=[parado(1-f/DESCE,0).W for f in range(DESCE+1)]
    confere(tipo,[s.W for s in N_]); V1+=[s.W for s in N_]; V2+=bl(v)
    T_=[linha(s) for s in N_[:SOBE+CICLO+1]]; assert len(T_)==215; open('%s_seat_%s.bin'%(os.environ['TAB'],tipo),'wb').write(b''.join(T_))
    for f in (20,SOBE+20,SOBE+(125 if tipo=='drink' else 90)): p,M=na_mao(N_[f]); CENAS.append((N_[f].W,p,M[:,2],TIPOS[tipo]['r'],.12 if tipo=='drink' else .07))
assert (len(V1),len(V2))==(756+2*396,96),(len(V1),len(V2))
grava('gesture1.pma',b1,n1,k1,at1,ix1,F1,V1); grava('gesture2.pma',b2,n2,k2,at2,ix2,F2,V2)
if FOTO!='-':
    from mathutils import Matrix,Vector
    for a in list(o.modifiers): o.modifiers.remove(a)
    sc=bpy.context.scene
    for a in list(sc.objects):
        if a is not o: a.hide_render=True
    for a in [a for a in sc.objects if a.type=='LIGHT']: bpy.data.objects.remove(a)
    for i in range(len(m.materials)): m.materials[i]=cadeira.mat('liso%d'%i,((.55,.33,.22),(.16,.22,.34),(.42,.40,.36),(.12,.12,.13))[i%4],.75)
    o.parent=None; o.matrix_world=Matrix.Identity(4); m.use_auto_smooth=False
    if m.shape_keys: o.shape_key_clear()
    for q in cadeira.faz(1.0): q.location=(CX,D0,0)
    sc.render.engine='BLENDER_EEVEE'; sc.view_settings.view_transform='Standard'; w=bpy.data.worlds.new('w'); w.color=(.3,.31,.33); w.use_nodes=False; sc.world=w; sc.eevee.use_gtao=True; sc.render.film_transparent=False
    for e,r in ((2.4,(.9,0,-.5)),(1.2,(1.1,0,2.4)),(1.0,(1.2,0,.6))): l=bpy.data.objects.new('l',bpy.data.lights.new('l','SUN')); l.data.energy=e; l.rotation_euler=r; sc.collection.objects.link(l)
    c=bpy.data.objects.new('c',bpy.data.cameras.new('c')); sc.collection.objects.link(c); sc.camera=c; c.data.type='ORTHO'; c.data.clip_start=.01; sc.render.image_settings.file_format='JPEG'; sc.render.resolution_x=sc.render.resolution_y=420; sc.render.resolution_percentage=100
    bpy.ops.mesh.primitive_cylinder_add(radius=1,depth=1); cg=bpy.context.object; cg.data.materials.append(cadeira.mat('cig',(.95,.95,.92),.8)); cg.rotation_mode='QUATERNION'
    for i,(W,p,d,r,h) in enumerate(CENAS):
        m.vertices.foreach_set('co',pele(W).ravel()); m.update(); cg.location=p+(d*.017 if i<3 else 0); cg.rotation_quaternion=Vector(d).to_track_quat('Z','Y'); cg.scale=(r,r,h)
        for j,g in enumerate((-40,) if i%3==0 else (-40,-90)):
            g,e=math.radians(g),math.radians(8); c.data.ortho_scale=1.15; c.location=(CX+math.sin(g)*4*math.cos(e),D0+.1-math.cos(g)*4*math.cos(e),.86+4*math.sin(e)); c.rotation_euler=(math.pi/2-e,0,g); sc.render.filepath='%s_%02d%d.jpg'%(FOTO,i,j); bpy.ops.render.render(write_still=True)
print('Q FIM',QUEM)
