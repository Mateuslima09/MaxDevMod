# hands up: the thumb opens to the side of the palm; it stuck out to the front.   -- <out> <frames: all | a,b> <actions>
import bpy,sys
from mathutils import Matrix,Vector
a=sys.argv[sys.argv.index('--')+1:]; saida,quais,acoes=a[0],a[1],a[2].split(','); P='mixamorig:'
arm=[o for o in bpy.data.objects if o.type=='ARMATURE'][0]; arm.data.pose_position='POSE'; arm.animation_data_create(); sc=bpy.context.scene; pb=arm.pose.bones; mw=arm.matrix_world
def sv(x,a_,b): t=min(1,max(0,(x-a_)/(b-a_))); return t*t*(3-2*t)
for n in acoes:
    A=bpy.data.actions[n]; arm.animation_data.action=A; fs=range(int(A.frame_range[0]),int(A.frame_range[1])+1) if quais=='all' else [int(x) for x in quais.split(',')]; out={}
    for f in fs:
        sc.frame_set(f); cab=(mw@pb[P+'Head'].head).z
        for l in ('Left','Right'):
            h=pb[P+l+'Hand']; g=sv((mw@h.head).z-cab,.09,.17); H=P+l+'Hand'; T=[pb[H+'Thumb%d'%i] for i in (1,2,3)]
            u=((pb[H+'Index1'].head+pb[H+'Ring1'].head)/2-h.head).normalized(); v=pb[H+'Index1'].head-pb[H+'Ring1'].head; v=(v-u*v.dot(u)).normalized(); pr=u.cross(v)
            if pr.dot(T[2].head-T[0].head)<0: pr.negate()
            alvo=[(v*.72+u*.66+pr*.22).normalized(),(v*.50+u*.85+pr*.12).normalized(),(v*.38+u*.92+pr*.08).normalized()]; velho=[t.matrix.copy() for t in T]; pai0=h.matrix.copy(); pai=pai0; novo=pai0
            for i,t in enumerate(T):
                m=novo@pai.inverted()@velho[i]; dr=(m.to_3x3()@Vector((0,1,0))).normalized(); R=dr.rotation_difference(alvo[i]); R=Matrix.Identity(4) if g<=0 else R.__class__((1,0,0,0)).slerp(R,g).to_matrix().to_4x4()
                c=m.translation.copy(); nv=Matrix.Translation(c)@R@Matrix.Translation(-c)@m; rs=t.parent.bone.matrix_local.inverted()@t.bone.matrix_local; q=(rs.inverted()@novo.inverted()@nv).to_quaternion(); out.setdefault(t.name,[]).append((f,q)); pai=velho[i]; novo=nv
    for nome,q in out.items():
        pb[nome].rotation_mode='QUATERNION'; ca='pose.bones["%s"].rotation_quaternion'%nome
        for i in range(1,len(q)):
            if q[i-1][1].dot(q[i][1])<0: q[i][1].negate()
        for i in range(4):
            fc=A.fcurves.find(ca,index=i)
            if fc: A.fcurves.remove(fc)
            fc=A.fcurves.new(ca,index=i,action_group=nome); fc.keyframe_points.add(len(q)); fc.keyframe_points.foreach_set('co',[z for f,v in q for z in (f,v[i])])
            for k in fc.keyframe_points: k.interpolation='LINEAR'
            fc.update()
    print('D',n,len(fs))
bpy.ops.wm.save_as_mainfile(filepath=saida,compress=True); print('D salvo')
