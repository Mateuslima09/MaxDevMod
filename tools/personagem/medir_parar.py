# MAXDEV MOD: mede cada pedaço do parar (andar_parar) e do agachado parar (agachado_parar), como os scripts
# transicao_parar_v2.py e agachar_v2.py os fazem (com margens antes e depois).
#
#   blender -b <x_animada.blend> --python medir_parar.py -- [quadros 26] [pedacos 32] [antes 6] [depois 12]
#
# Para cada pedaço escreve: a distância média das juntas entre o último quadro do pedaço e a pose em que ele deve
# terminar (o quadro 1 do parado, ou o agachado), a do quadril, quanto cada pé escorrega no chão (soma do quanto
# anda na horizontal entre quadros em que está apoiado), e se as margens estão paradas. Não muda nada na cena.
import bpy, sys, math
from mathutils import Vector, Matrix

A = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
arm = [o for o in bpy.data.objects if o.type == 'ARMATURE'][0]
sc = bpy.context.scene
P = 'mixamorig:'
GROUND = 0.03          # a foot is on the ground when its ankle or ball is this close to the floor (m)


def use(action):
    arm.animation_data.action = action
    slots = getattr(action, 'slots', None)
    if slots and len(slots) and hasattr(arm.animation_data, 'action_slot'):
        try:
            arm.animation_data.action_slot = slots[0]
        except Exception:
            pass


def pose_at(action, frame):
    for pb in arm.pose.bones:          # the bones it has no keys for at rest, as the game shows them
        pb.matrix_basis = Matrix.Identity(4)
    use(action)
    sc.frame_set(int(frame) + 1)       # another frame first: the same one again would not evaluate the new action
    sc.frame_set(int(frame))
    return {pb.name: (arm.matrix_world @ pb.head).copy() for pb in arm.pose.bones}


def far(a, b):
    return sum((a[n] - b[n]).length for n in a) / len(a)


def foot_low(p, s):
    return min(p[P + s + 'Foot'].z, p[P + s + 'ToeBase'].z)


def measure(name, end_pose, N, pieces, before, after, floor):
    act = bpy.data.actions[name]
    block = before + N + after
    print("== %s: %d pedacos de %d quadros, margens %d+%d (%d..%d)" % (name, pieces, N, before, after,
          int(act.frame_range[0]), int(act.frame_range[1])))
    worst = (0.0, 0.0, 0.0)
    for k in range(pieces):
        base = 1 + k * block
        frames = [pose_at(act, base + before + i) for i in range(N)]
        last = frames[-1]
        d_end = far(last, end_pose)
        d_hip = (last[P + 'Hips'] - end_pose[P + 'Hips']).length
        slide = {}
        for s in ('Left', 'Right'):
            total = 0.0
            for a, b in zip(frames, frames[1:]):
                if foot_low(a, s) - floor < GROUND and foot_low(b, s) - floor < GROUND:
                    da = Vector((a[P + s + 'ToeBase'].x, a[P + s + 'ToeBase'].y))
                    db = Vector((b[P + s + 'ToeBase'].x, b[P + s + 'ToeBase'].y))
                    total += (db - da).length
            slide[s] = total
        # the biggest jump from one frame to the next (mean of the joints), and the biggest of any one joint
        jump = max(far(a, b) for a, b in zip(frames, frames[1:]))
        joint = max(max((a[n] - b[n]).length for n in a) for a, b in zip(frames, frames[1:]))
        lead = max((far(pose_at(act, base + h), frames[0]) for h in range(before)), default=0.0)
        tail = max((far(pose_at(act, base + before + N + h), end_pose) for h in range(after)), default=0.0)
        print("PEDACO %2d: fim x pose final %.2f cm (quadril %.2f cm); pe no chao escorrega E %.1f cm, D %.1f cm;"
              " margem antes %.2f cm, depois %.2f cm; maior salto %.1f cm (junta %.1f cm)" % (k, 100 * d_end, 100 * d_hip, 100 * slide['Left'],
                                                       100 * slide['Right'], 100 * lead, 100 * tail, 100 * jump, 100 * joint))
        worst = (max(worst[0], d_end), max(worst[1], max(slide.values())), max(worst[2], lead, tail))
    print("PIOR %s: fim %.2f cm, escorregar %.1f cm, margens %.2f cm" % (name, 100 * worst[0], 100 * worst[1],
                                                                      100 * worst[2]))


idle = bpy.data.actions['parado']
I = pose_at(idle, idle.frame_range[0])
floor = min(foot_low(I, 'Left'), foot_low(I, 'Right'))
N = int(A[0]) if len(A) > 0 else 26
pieces = int(A[1]) if len(A) > 1 else 32
before = int(A[2]) if len(A) > 2 else 6
after = int(A[3]) if len(A) > 3 else 12
measure('andar_parar', I, N, pieces, before, after, floor)
if bpy.data.actions.get('agachado'):
    B = pose_at(bpy.data.actions['agachado'], 1)
    measure('agachado_parar', B, 16, 8, before, after, floor)
# The crouch: its first and last frames against standing's first, its bottom (20) against the crouch pose.
cr = bpy.data.actions.get('agachar')
if cr:
    f0, f1 = int(cr.frame_range[0]), int(cr.frame_range[1])
    print("AGACHAR %d..%d: 1o quadro x parado %.2f cm, ultimo x parado %.2f cm, quadro 20 x agachado %.2f cm" % (
        f0, f1, 100 * far(pose_at(cr, f0), I), 100 * far(pose_at(cr, f1), I),
        100 * far(pose_at(cr, 20), pose_at(bpy.data.actions['agachado'], 1))))
