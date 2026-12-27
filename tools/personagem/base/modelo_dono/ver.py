# a scene for the owner: the game's model with the walking gestures, from arms down to raised and back
import bpy,sys
a=sys.argv[sys.argv.index('--')+1:]
with bpy.data.libraries.load(a[0]) as (s,d): d.actions=['gandar_previa']
arm=[o for o in bpy.data.objects if o.type=='ARMATURE'][0]; arm.data.pose_position='POSE'; arm.animation_data_create(); arm.animation_data.action=d.actions[0]; arm.hide_set(True); sc=bpy.context.scene
P='mixamorig:'
for f in range(700,1267,30): sc.frame_set(f); print('V',f,round((arm.matrix_world@arm.pose.bones[P+'LeftHand'].head).z-(arm.matrix_world@arm.pose.bones[P+'Head'].head).z,2),[round(x,2) for x in (arm.matrix_world@arm.pose.bones[P+'Hips'].head)])
sc.frame_start=760; sc.frame_end=1260; sc.render.fps=30; sc.frame_set(760); bpy.ops.wm.save_as_mainfile(filepath=a[1],compress=True); print('V salvo')
