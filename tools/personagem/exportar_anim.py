# MAXDEV MOD: escreve só as animações (.pia) de uma cena de trabalho, sem refazer o modelo nem mexer na cena.
# Depois: node pia_para_pma.js (o .pma do jogo, sem as SCS Conversion Tools).
#
#   blender -b <x_animada.blend> --python-exit-code 1 --python exportar_anim.py -- <xx_player> <pasta de saída> "walk:andar,settle:andar_parar"
#
# As matrizes são as que o SCS Blender Tools escreve (conferido com os .pia dele, 2026-12-22): cada osso em relação ao
# de cima, a raiz no mundo do jogo (Y para cima, a frente em -Z).
import bpy, math, os, re, struct, sys
from mathutils import Matrix

SKELETON, OUT, ANIMS = sys.argv[sys.argv.index('--') + 1:][:3]
arm = [o for o in bpy.data.objects if o.type == 'ARMATURE'][0]
sc = bpy.context.scene
C = Matrix(((1, 0, 0, 0), (0, 0, 1, 0), (0, -1, 0, 0), (0, 0, 0, 1)))     # Blender (Z up) to the game (Y up)
CI = C.inverted()
FACE = Matrix.Rotation(math.pi, 4, 'Z')


def game_name(n):
    n = n.split(':')[-1]
    for a, b in (('HandThumb', 'thumb'), ('HandIndex', 'index'), ('HandMiddle', 'middle'), ('HandRing', 'ring'),
                 ('HandPinky', 'pinky'), ('Left', 'l_'), ('Right', 'r_'), ('Fore', 'fore'), ('UpLeg', 'upleg'),
                 ('ToeBase', 'toe'), ('Toe_End', 'toe_e'), ('HeadTop_End', 'head_e')):
        n = n.replace(a, b)
    return re.sub(r'[^a-z0-9_]', '', n.lower())[:12]


hexa = lambda v: '&' + struct.pack('>f', v).hex()


def rows(m):
    """Column matrix to the file's rows (row vectors)."""
    t = m.transposed()
    return [[hexa(v) for v in r] for r in t]


os.makedirs(OUT, exist_ok=True)
for pair in ANIMS.split(','):
    name, source = pair.split(':')
    act = bpy.data.actions[source]
    keyed = {m.group(1) for fc in act.fcurves for m in [re.match(r'pose\.bones\["([^"]+)"\]', fc.data_path)] if m}
    bones = [b for b in arm.data.bones if b.name in keyed]
    for pb in arm.pose.bones:                       # the bones with no keys at rest, as the game shows them
        pb.matrix_basis = Matrix.Identity(4)
    arm.animation_data.action = act
    f0, f1 = int(act.frame_range[0]), int(act.frame_range[1])
    n = f1 - f0 + 1
    found = {b.name: [] for b in bones}
    root = FACE @ arm.matrix_world
    sc.frame_set(f0 + 1)
    for f in range(f0, f1 + 1):
        sc.frame_set(f)
        for b in bones:
            m = arm.pose.bones[b.name].matrix
            local = arm.pose.bones[b.parent.name].matrix.inverted() @ m if b.parent else C @ root @ m
            found[b.name].append(local if b.parent else local)
    length = (f1 - f0) / 30.0
    step = hexa(length / (n - 1) if n > 1 else 0.0)
    o = ['Header {', '    FormatVersion: 3', '    Source: "MaxDevMod exportar_anim.py"', '    Type: "Animation"',
         '    Name: "%s"' % name, '}', 'Global {', '    Skeleton: "../%s.pis"' % SKELETON, '    TotalTime: %r' % length,
         '    BoneChannelCount: %d' % len(bones), '    CustomChannelCount: 0', '}']
    for b in bones:
        o += ['BoneChannel {', '    Name: "%s"' % game_name(b.name), '    StreamCount: 2', '    KeyframeCount: %d' % n,
              '    Stream {', '        Format: FLOAT', '        Tag: "_TIME"']
        o += ['        %-5d( %s )' % (i, step) for i in range(n)]
        o += ['    }', '    Stream {', '        Format: FLOAT4x4', '        Tag: "_MATRIX"']
        for i, m in enumerate(found[b.name]):
            r = rows(m)
            o.append('        %-5d(  %s' % (i, '  '.join(r[0]) + ' '))
            o += ['                ' + '  '.join(r[1]), '                ' + '  '.join(r[2]), '                ' + '  '.join(r[3]) + ' )']
        o += ['    }', '}']
    with open(os.path.join(OUT, name + '.pia'), 'w', encoding='utf-8', newline='\n') as f:
        f.write('\n'.join(o) + '\n')
    print('PIA', name, n, 'quadros', len(bones), 'ossos')
