# WestPlay: exports one person (or its headless body, or a variant with a second material such as the phone) to
# SCS's source formats, headless, with SCS Blender Tools 2.4.1 in Blender 3.6
# (docs/personagem/INCLUIR_PERSONAGEM.md, step 5). Then SCS's converter makes the game's files.
#
#   blender -b <x_animada.blend> --python exportar_scs.py -- <mesh> <dir> <model> "<anims>" [<skeleton model>] [headless]
#   e.g. the person:        -- mulher woman wm_player "walk:andar,run:correr,idle:parado"
#        its headless body: -- mulher woman wm_body "" wm_player headless
#        with the phone:    -- mulher woman wm_phone "" wm_player        (from the scene with the phone joined)
#
# <dir> is the folder under model/westplay/, <model> the file name (prefix_player / prefix_body / prefix_phone /
# prefix_phbody), "<anims>" game_name:action pairs (empty for a model that uses another's skeleton and animations).
# The SCS project folder: WESTPLAY_SCS_BASE, or personagem_scs\base beside the repo.
import bpy, math, os, sys, traceback
A=sys.argv[sys.argv.index("--")+1:]
MESH, DIR, MODEL = A[0], A[1], A[2]
ANIMS=[tuple(x.split(":")) for x in A[3].split(",") if x]
TEX=A[4] if len(A)>4 else MODEL
HEADLESS=len(A)>5 and A[5]=="headless"
BASE=os.path.normpath(os.environ.get("WESTPLAY_SCS_BASE") or os.path.join(os.path.dirname(os.path.abspath(__file__)),"..","..","..","personagem_scs","base"))
import addon_utils
addon_utils.enable("io_scs_tools", default_set=True)
from io_scs_tools.utils import get_scs_globals
from io_scs_tools.utils import material as mu
g=get_scs_globals()
g.scs_project_path=BASE
print("PROJECT", g.scs_project_path)
arm=bpy.data.objects["esqueleto"]; mesh=bpy.data.objects[MESH]
# drop preview helpers
for n in ["sol","camera"]:
    if n in bpy.data.objects: bpy.data.objects.remove(bpy.data.objects[n])
arm.animation_data.action=None
bpy.context.scene.frame_set(1)
# headless: the vertices that follow the head most (face, hair, cap, glasses) taken away
if HEADLESS:
    import bmesh
    heads={g.index for g in mesh.vertex_groups if g.name.split(":")[-1] in ("Head","HeadTop_End","Neck")}
    bm=bmesh.new(); bm.from_mesh(mesh.data); dl=bm.verts.layers.deform.active
    gone=[]
    # (a chain or a shirt's collar goes round the neck: it stays whole)
    whole={i for i,m in enumerate(mesh.data.materials) if m.get("westplay_inteira")}
    for v in bm.verts:
        if v.link_faces and all(f.material_index in whole for f in v.link_faces): continue
        w=v[dl]
        if w and max(w.items(), key=lambda kv: kv[1])[0] in heads: gone.append(v)
    # the base (his skin is cut away under the clothes): the neck closed, or the ground shows through the collar
    dressed=any("westplay_effect" in m for m in mesh.data.materials)
    lost=set(gone)
    rim=[(e, [f for f in e.link_faces if not lost.intersection(f.verts)]) for e in bm.edges if dressed and not lost.intersection(e.verts)]
    rim=[(e, k[0]) for e,k in rim if len(k)==1 and len(e.link_faces)==2 and k[0].material_index==0]
    if rim:
        ring={v for e,_ in rim for v in e.verts}; middle=bm.verts.new(sum((v.co for v in ring), next(iter(ring)).co*0)/len(ring)); middle.co.z-=0.015
        by=max(ring, key=lambda v: v.co.z)
        for g_,w_ in by[dl].items(): middle[dl][g_]=w_
        for e,k in rim:
            l=next(l for l in k.loops if l.edge==e); a,b=l.vert,l.link_loop_next.vert
            n=bm.faces.new((b,a,middle)); n.material_index=0; n.smooth=True
            for uv in bm.loops.layers.uv.values():
                ua,ub=l[uv].uv.copy(),l.link_loop_next[uv].uv.copy()
                n.loops[0][uv].uv=ub; n.loops[1][uv].uv=ua; n.loops[2][uv].uv=(ua+ub)/2
        # behind, the skin is gone under the shirt: half a ring from one end of the rim to the other
        ends=[v for v in ring if sum(v in e.verts for e,_ in rim)==1]
        if len(ends)==2:
            a,b=ends; c=(a.co+b.co)/2; front=sum((v.co for v in ring), c*0)/len(ring)-c; front.z=0; front.normalize(); half=(b.co-a.co)/2; back=[a]
            for i in range(1,8):
                t=math.pi*i/8; v=bm.verts.new(c-half*math.cos(t)-front*half.length*math.sin(t))
                for g_,w_ in a[dl].items(): v[dl][g_]=w_
                back.append(v)
            back.append(b); la=next(l for e,k in rim for l in k.loops if l.vert==a)
            for p,q in zip(back,back[1:]):
                n=bm.faces.new((p,q,middle)); n.normal_update()
                if n.normal.z<0: n.normal_flip()
                n.material_index=0; n.smooth=True
                for uv in bm.loops.layers.uv.values():
                    for l in n.loops: l[uv].uv=la[uv].uv
        print("HEADLESS neck closed with", len(rim), "faces, open ends", len(ends))
    # (the hats' cords and the long beards reach the chest: a piece of the head goes whole)
    head={i for i,m in enumerate(mesh.data.materials) if m.get("westplay_cabeca")}
    gone=list(set(gone)|{v for f in bm.faces if f.material_index in head for v in f.verts})
    bmesh.ops.delete(bm, geom=gone, context='VERTS')
    bm.to_mesh(mesh.data); bm.free(); mesh.data.update()
    print("HEADLESS removed", len(gone), "verts; left", len(mesh.data.vertices))
    # a material left without faces (the base's hair, eyes, beard) goes too
    used={p.material_index for p in mesh.data.polygons}
    for i in reversed(range(1,len(mesh.data.materials))):
        if i not in used and "westplay_effect" in mesh.data.materials[i]: mesh.data.materials.pop(index=i)
# bone names: <=12 chars, [a-z0-9_]
import re
for b in arm.data.bones:
    n=b.name.split(":")[-1]
    n=n.replace("HandThumb","thumb").replace("HandIndex","index").replace("HandMiddle","middle").replace("HandRing","ring").replace("HandPinky","pinky")
    n=n.replace("Left","l_").replace("Right","r_").replace("Fore","fore").replace("UpLeg","upleg").replace("ToeBase","toe").replace("Toe_End","toe_e").replace("HeadTop_End","head_e")
    n=re.sub(r"[^a-z0-9_]","",n.lower())[:12]
    old=b.name; b.name=n
    for act in bpy.data.actions:
        for fc in act.fcurves:
            fc.data_path=fc.data_path.replace('"%s"'%old,'"%s"'%n)
        for gr in act.groups:
            if gr.name==old: gr.name=n
names=[b.name for b in arm.data.bones]; print("BONES",names); assert len(set(names))==len(names) and all(len(x)<=12 for x in names)
print("VGROUPS",[v.name for v in mesh.vertex_groups][:6])
print("FCURVE",bpy.data.actions["andar"].fcurves[0].data_path)
from io_scs_tools.exp import tobj as _tobj
if TEX==MODEL: print("TOBJ", _tobj.export(os.path.join(BASE,"model","westplay",DIR,MODEL+".tobj"), MODEL+".tga", set()))
# SCS root
bpy.ops.object.select_all(action='DESELECT')
for o in (arm,mesh): o.select_set(True)
bpy.context.view_layer.objects.active=arm
bpy.context.scene.cursor.location=(0,0,0)
bpy.ops.object.scs_tools_create_scs_root(scs_root_object_string=MODEL)
root=bpy.data.objects[MODEL]
import mathutils
arm.matrix_world = mathutils.Matrix.Rotation(math.pi,4,"Z") @ arm.matrix_world   # face game -Z
root.scs_props.scs_root_animated='anim'
root.scs_props.scs_root_object_allow_anim_custom_path=True
root.scs_props.scs_root_object_anim_export_filepath="//model/westplay/"+DIR+"/anim"
# The exporter doesn't make the folder (a new person's first export failed on it, 2026-11-14).
os.makedirs(os.path.join(BASE,"model","westplay",DIR,"anim"), exist_ok=True)
print("CHILDREN",[c.name for c in root.children], "mesh parent", mesh.parent.name if mesh.parent else None)
# material
mat=mesh.data.materials[0]
mat.name=MODEL
preset_name, section = mu.find_preset("eut2.dif.spec", {})
print("PRESET", preset_name)
mat.scs_props.active_shader_preset_name = "dif.spec"
mu.set_shader_data_to_material(mat, section)
mat.scs_props.mat_effect_name="eut2.dif.spec"
mat.scs_props.shader_texture_base = "//model/westplay/"+DIR+"/"+TEX+".tobj"
uvs=mat.scs_props.shader_texture_base_uv
if len(uvs)==0: uvs.add()
uvs[0].value=mesh.data.uv_layers[0].name
print("UV", [u.value for u in uvs])
mat.scs_props.shader_attribute_specular=(0.1,0.1,0.1)
mat.scs_props.shader_attribute_shininess=10.0
print("EFFECT", mat.scs_props.mat_effect_name, "TEX", mat.scs_props.shader_texture_base)
# a second material (the phone's): its own small texture beside the person's
for m2 in mesh.data.materials[1:]:
    m2.name=MODEL+"_"+m2.name
    # (the base character's pieces bring their own effect, for hair and beards with transparency, and their own shine)
    ef=m2.get("westplay_effect","eut2.dif.spec"); pn,sec2=mu.find_preset(ef, {})
    m2.scs_props.active_shader_preset_name = pn
    mu.set_shader_data_to_material(m2, sec2)
    m2.scs_props.mat_effect_name=ef
    # (the phone's by default; the pump's nozzle names its own: `abastecer.py`)
    m2.scs_props.shader_texture_base = "//model/westplay/"+DIR+"/"+MODEL.split("_")[0]+"_"+m2.get("westplay_tex","phone_tex")+".tobj"
    u2=m2.scs_props.shader_texture_base_uv
    if len(u2)==0: u2.add()
    u2[0].value=mesh.data.uv_layers[0].name
    m2.scs_props.shader_attribute_specular=(m2.get("westplay_spec",0.5),)*3
    m2.scs_props.shader_attribute_shininess=m2.get("westplay_shine",60.0)
    if "westplay_effect" in m2:
        t2=MODEL.split("_")[0]+"_"+m2["westplay_tex"]; _tobj.export(os.path.join(BASE,"model","westplay",DIR,t2+".tobj"), t2+".tga", set())
    print("MATERIAL2", m2.name)
# animations
fps=30.0
for nm,src in ANIMS:
    bpy.context.view_layer.objects.active=root
    bpy.ops.object.scs_tools_add_animation()
    an=root.scs_object_animation_inventory[-1]
    act=bpy.data.actions[src]
    an.name=nm; an.action=src; an.anim_start=int(act.frame_range[0]); an.anim_end=int(act.frame_range[1])
    an.length=(an.anim_end-an.anim_start)/fps
    print("ANIM", nm, an.action, an.anim_start, an.anim_end, round(an.length,3))
arm.animation_data.action=bpy.data.actions[ANIMS[0][1]] if ANIMS else None
bpy.context.scene.scs_props.default_export_filepath="//model/westplay/"+DIR
bpy.ops.wm.save_as_mainfile(filepath=os.path.join(os.path.dirname(BASE),MODEL+".blend"))
# export
g.export_scope="scenes"
try:
    from io_scs_tools import exp as _export
    from io_scs_tools.utils import printout as _po
    _po.immediate_messenger.report_message_and_redraw = lambda *a, **k: None
    class Op:
        def report(self,t,m): print("REPORT",t,m)
    arm.data.pose_position="REST"; bpy.context.view_layer.update()
    objs=[root]+list(root.children_recursive)
    r=_export.batch_export(Op(), objs)
    print("EXPORT", r)
except Exception:
    traceback.print_exc()
# The headless body on the full model's skeleton: the animations name theirs (`Skeleton: "../<full>.pis"`), and
# the game plays them only on a model of the same skeleton (the same bones under another name stayed still).
if TEX != MODEL:
    d=os.path.join(BASE,"model","westplay",DIR)
    pim=os.path.join(d,MODEL+".pim")
    text=open(pim,encoding="utf-8").read().replace('Skeleton: "%s.pis"'%MODEL, 'Skeleton: "%s.pis"'%TEX)
    open(pim,"w",encoding="utf-8").write(text)
    own=os.path.join(d,MODEL+".pis")
    if os.path.exists(own): os.remove(own)
    print("SKELETON", MODEL, "->", TEX)
# The animations name their skeleton one folder up (a custom anim folder makes the exporter write it beside them).
import glob
for p in glob.glob(os.path.join(BASE,"model","westplay",DIR,"anim","*.pia")):
    t=open(p,encoding="utf-8").read(); t2=t.replace('Skeleton: "%s.pis"'%MODEL,'Skeleton: "../%s.pis"'%MODEL)
    if t2!=t:
        open(p,"w",encoding="utf-8").write(t2); print("PIA skeleton ../%s.pis:"%MODEL, os.path.basename(p))
