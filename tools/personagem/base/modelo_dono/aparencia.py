# only what one look shows, for a picture: blender -b tudo.blend --python aparencia.py -- <head 0-4> <beard 0-5> <glasses> <shirt> <trousers> <shoes> <watch> <out>
import bpy,sys,bmesh
c,b,o,ca,cl,te,re=map(int,sys.argv[-8:-1]); B=['','barba_rala','barba_curta','barba_cheia','cavanhaque','bigode']
def ve(n):
    if n in ('corpo','rosto'): return True
    if n.startswith('pele_tronco'): return not ca
    if n.startswith('pele_pernas'): return not cl
    if n.startswith('pele_pes'): return not te
    if n in ('camisa','camisa_gola'): return ca
    if n=='calca': return cl
    if n=='tenis': return te
    if n.startswith('oculos'): return o
    if n in ('pulseira','caixa','mostrador'): return re and not ca
    if n=='cabelo_maquina1': return c in (1,3,4)
    if n in ('cabelo_base','cabelo_fio'): return c==2
    if n=='chapeu': return c==3
    if n=='chapeu_palha': return c==4
    return n.replace('_fio','')==B[b]
m=bpy.data.objects['base'].data; k=[bool(ve(x.name)) for x in m.materials]; bm=bmesh.new(); bm.from_mesh(m); bmesh.ops.delete(bm,geom=[f for f in bm.faces if not k[f.material_index]],context='FACES'); bm.to_mesh(m); bm.free(); bpy.ops.wm.save_as_mainfile(filepath=sys.argv[-1])
