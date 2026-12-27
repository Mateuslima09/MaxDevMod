# last touches for the game: the head's pieces marked (first person leaves them out), one picture for the four beards' hairs, and a
# triangle inside the hips whose see-through material stands for every piece taken off.   -- <texture folder> <out>
import bpy,sys,os
pasta,saida=sys.argv[-2:]; o=bpy.data.objects['base']; m=o.data
for x in m.materials:
    if x.name.startswith(('cabelo','barba','bigode','cavanhaque','chapeu','oculos')): x['westplay_cabeca']=1
    if x.name in ('barba_curta_fio','barba_cheia_fio','cavanhaque_fio','bigode_fio'): x['westplay_tex']='barba_fio'
a=pasta+'/wb_barba_curta_fio.tga'; open(pasta+'/wb_barba_fio.tga','wb').write(open(a,'rb').read())
open(pasta+'/wb_nada.tga','wb').write(bytes([0,0,2,0,0,0,0,0,0,0,0,0,16,0,16,0,32,8])+bytes(16*16*4))
h=bpy.data.objects['esqueleto'].data.bones['mixamorig:Hips'].head_local; c=o.matrix_world.inverted()@(bpy.data.objects['esqueleto'].matrix_world@h)
t=bpy.data.meshes.new('nada'); t.from_pydata([c,c+type(c)((.002,0,0)),c+type(c)((0,0,.002))],[],[(0,1,2)]); t.uv_layers.new(name=m.uv_layers[0].name); n=bpy.data.materials.new('nada'); n.use_nodes=True; n['westplay_tex']='nada'; n['westplay_effect']='eut2.dif.spec.a'; n['westplay_spec']=0.03; n['westplay_shine']=8.0; t.materials.append(n); q=bpy.data.objects.new('nada',t); bpy.context.scene.collection.objects.link(q); q.vertex_groups.new(name='mixamorig:Hips').add([0,1,2],1,'REPLACE')
for x in bpy.context.view_layer.objects: x.select_set(False)
t.use_auto_smooth=True; q.select_set(True); o.select_set(True); bpy.context.view_layer.objects.active=o; bpy.ops.object.join(); print('F',[x.name for x in m.materials]); bpy.ops.wm.save_as_mainfile(filepath=saida)
