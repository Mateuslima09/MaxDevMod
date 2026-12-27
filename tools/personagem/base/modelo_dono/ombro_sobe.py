# the shoulder rises with the arm, as a person's does: Mixamo's stays still, and the arm looked out of its place with the hands up.
# -- <out.blend> <degrees at most> <frames: all | a,b,c> <actions,...>   (the arm keeps its own direction; the hands go up with the shoulder)
import bpy,sys,math
from mathutils import Matrix,Quaternion,Vector
a=sys.argv[sys.argv.index('--')+1:]; saida,graus,quais,acoes=a[0],float(a[1]),a[2],a[3].split(','); P='mixamorig:'
arm=[o for o in bpy.data.objects if o.type=='ARMATURE'][0]; arm.data.pose_position='POSE'; arm.animation_data_create(); sc=bpy.context.scene; pb=arm.pose.bones; mw=arm.matrix_world.to_3x3().normalized(); cima=mw.inverted()@Vector((0,0,1))
def sv(x,a_,b): t=min(1,max(0,(x-a_)/(b-a_))); return t*t*(3-2*t)
for n in acoes:
    A=bpy.data.actions[n]; arm.animation_data.action=A; fs=range(int(A.frame_range[0]),int(A.frame_range[1])+1) if quais=='all' else [int(x) for x in quais.split(',')]; out=[]
    for f in fs:
        sc.frame_set(f); r=[]
        for l in ('Left','Right'):
            s,b,c=pb[P+l+'Shoulder'],pb[P+l+'Arm'],pb[P+l+'ForeArm']; u=(c.head-b.head).normalized(); alt=math.degrees(math.asin(max(-1,min(1,u.dot(cima))))); g=graus*sv(alt,-35,30)
            d=(b.head-s.head).normalized(); eixo=d.cross(cima).normalized(); R=Matrix.Rotation(math.radians(g),3,eixo).to_4x4()
            ms=Matrix.Translation(s.head)@R@Matrix.Translation(-s.head)@s.matrix; mb=b.matrix.copy(); mb.translation=ms@s.matrix.inverted()@b.head
            # each bone's own turn from its new place and its parent's
            pai=s.parent.matrix; rs=(s.parent.bone.matrix_local.inverted()@s.bone.matrix_local); q1=(rs.inverted()@pai.inverted()@ms).to_quaternion(); rb=(s.bone.matrix_local.inverted()@b.bone.matrix_local); q2=(rb.inverted()@ms.inverted()@mb).to_quaternion(); r+=[(s.name,q1),(b.name,q2)]
        out.append((f,r))
    for nome in {x for _,r in out for x,_ in r}:
        pb[nome].rotation_mode='QUATERNION'; ca='pose.bones["%s"].rotation_quaternion'%nome; ant=None; q=[]
        for f,r in out:
            v=dict(r)[nome].copy()
            if ant and ant.dot(v)<0: v.negate()
            ant=v; q.append((f,v))
        for i in range(4):
            fc=A.fcurves.find(ca,index=i)
            if fc: A.fcurves.remove(fc)
            fc=A.fcurves.new(ca,index=i,action_group=nome); fc.keyframe_points.add(len(q)); fc.keyframe_points.foreach_set('co',[z for f,v in q for z in (f,v[i])]); 
            for k in fc.keyframe_points: k.interpolation='LINEAR'
            fc.update()
    sc.frame_set(fs[0]); print('O',n,len(q),[round(x,3) for x in arm.matrix_world@pb[P+'LeftArm'].head])
bpy.ops.wm.save_as_mainfile(filepath=saida,compress=True); print('O salvo')
