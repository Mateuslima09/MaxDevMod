# puts the file's two skeletons in a pose: 'mov' plays the action, its bones are worked out, and 'esqueleto' copies them
import bpy,json,numpy as np,osso_axila as X_; from mathutils import Matrix; P='mixamorig:'
def pose(ac,f):
    arm,mov=bpy.data.objects['esqueleto'],bpy.data.objects['mov']; mov.animation_data_create(); arm.animation_data_clear(); REF={l:{k:np.array(v) for k,v in q.items()} for l,q in json.loads(mov['axila']).items()}
    am=lambda n:np.array(mov.pose.bones[n].matrix@mov.data.bones[n].matrix_local.inverted())
    for b in mov.pose.bones: b.matrix_basis.identity()
    mov.animation_data.action=ac; bpy.context.scene.frame_set(f); mov.animation_data.action=None
    for l,q in REF.items():
        b=mov.pose.bones[P+l+'Arm']; M=np.array(b.matrix); M[:3,3]+=X_.estica(q,[am(n) for n in X_.nomes(l)]); b.matrix=Matrix(M.tolist()); bpy.context.view_layer.update(); r=X_.move(q,[am(n) for n in X_.nomes(l)])
        for x in X_.tipos(q): mov.pose.bones[P+l+x].matrix=Matrix((r[x]@np.array(mov.data.bones[P+l+x].matrix_local)).tolist())
    bpy.context.view_layer.update(); G={b.name:b.matrix.copy() for b in mov.pose.bones}
    for b in arm.data.bones:      # parents first
        L=b.matrix_local; pb=arm.pose.bones[b.name]
        pb.matrix_basis=L.inverted()@G[b.name] if not b.parent else (b.parent.matrix_local.inverted()@L).inverted()@(G[b.parent.name].inverted()@G[b.name])
    bpy.context.view_layer.update()
