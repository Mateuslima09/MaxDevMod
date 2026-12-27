# MAXDEV MOD: refaz a cena de trabalho (<x>_animado.blend) a partir da cena de exportação (<xx>_player.blend), para
# quem só tem esta (Gordinho, Engenheira, MaxDevMod; 2026-12-22): os ossos com os nomes do Mixamo e a pessoa virada
# para -Y, como os scripts de animação esperam. A cena de exportação não muda.
#   blender -b <xx_player.blend> --python-exit-code 1 --python cena_de_trabalho.py -- <saida.blend>
import bpy, math, re, sys
from mathutils import Matrix
out = sys.argv[sys.argv.index('--') + 1]
arm = [o for o in bpy.data.objects if o.type == 'ARMATURE'][0]
fingers = ['Thumb', 'Index', 'Middle', 'Ring', 'Pinky']
full = {'hips': 'Hips', 'spine': 'Spine', 'spine1': 'Spine1', 'spine2': 'Spine2', 'neck': 'Neck', 'head': 'Head', 'head_e': 'HeadTop_End'}
for s, L in (('l_', 'Left'), ('r_', 'Right')):
    full.update({s + 'shoulder': L + 'Shoulder', s + 'arm': L + 'Arm', s + 'forearm': L + 'ForeArm', s + 'hand': L + 'Hand', s + 'upleg': L + 'UpLeg',
                 s + 'leg': L + 'Leg', s + 'foot': L + 'Foot', s + 'toe': L + 'ToeBase', s + 'toe_e': L + 'Toe_End'})
    for f in fingers:
        for i in range(1, 5):
            full[(s + f.lower() + str(i))[:12]] = L + 'Hand' + f + str(i)
root = arm.parent
arm.parent = None
arm.matrix_world = Matrix.Rotation(math.pi / 2, 4, 'X')
if root:
    bpy.data.objects.remove(root)
names = {b.name: 'mixamorig:' + full[b.name] for b in arm.data.bones}      # an unknown bone stops it here
for old, new in names.items():
    arm.data.bones[old].name = new
for act in bpy.data.actions:
    for fc in act.fcurves:
        m = re.match(r'pose\.bones\["([^"]+)"\]', fc.data_path)
        if m and m.group(1) in names:
            fc.data_path = fc.data_path.replace('"%s"' % m.group(1), '"%s"' % names[m.group(1)])
    for g in act.groups:
        g.name = names.get(g.name, g.name)
    act.use_fake_user = True
arm.data.pose_position = 'POSE'
bpy.ops.wm.save_as_mainfile(filepath=out)
print('CENA', out, len(names), 'ossos')
