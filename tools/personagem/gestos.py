# MAXDEV MOD: os gestos da roleta (2026-12-24, TRANSICOES.md §21): acenar, joinha, vem cá, bater palma, continência, rendido,
# mãos na cabeça e encostado (braços cruzados, um pé na parede de trás). O joinha e o encostado são dos vídeos que o dono
# gravou; o V com os dedos do outro vídeo virou o rendido (o dono, 24/12: "levantar a mão pro alto, como se estivesse rendido"). O jogo não mistura animações, então a mistura vem pronta.
#
#   gesto_1       32 pedaços de 20 quadros (13 do parado, 7 até o 1º quadro dele), um para cada ponto do parado; depois, para
#                 cada gesto, 8 pedaços (2 no gesto, LOWER abaixando, 4 no 1º quadro do parado), um para cada oitavo dele
#   gesto_2       para cada gesto: RAISE quadros levantando a partir do 1º quadro do parado, o gesto inteiro (LOOP = 64, o
#                 quadro seguinte = o primeiro) e 1 a mais
#   gesto_previa  todos em sequência (só para mostrar ao dono)
#
# A mão do modelo é uma luva (só o polegar separado): nada de dedo apontando nem de V.
#
#   blender -b <x_animada.blend> --python-exit-code 1 --python gestos.py -- <cena a salvar.blend> [rapido: só a prévia]
import os
_here = os.path.dirname(os.path.abspath(__file__))
exec(open(os.path.join(_here, 'girar_manivela.py'), encoding='utf-8').read().split('def crank(psi')[0].replace("os.path.abspath(__file__)", "os.path.join(_here, 'x')"))
QUICK = 'rapido' in sys.argv
NAMES = ('acenar', 'joinha', 'vem_ca', 'palmas', 'continencia', 'rendido', 'cabeca', 'encostado')
LOOP, POINTS, EASE = 64, 8, 7
RAISE = {n: 18 for n in NAMES} | {'rendido': 26, 'cabeca': 28, 'encostado': 44}
LOWER = {n: 18 for n in NAMES} | {'rendido': 24, 'cabeca': 26, 'encostado': 30}
still = idle.at(0)
rig0 = next(o for o in bpy.data.objects if o.type == 'ARMATURE')
S = {s: world_pos(i0, P + s + 'Arm') for s in SIDES}
HEAD, TOP = world_pos(i0, P + 'Head'), world_pos(i0, P + 'HeadTop_End')
Z, X = Vector((0, 0, 1)), Vector((1, 0, 0))
sin = lambda u: math.sin(u * math.tau)
OWN_THUMBS = dict(THUMB)
WHO = os.path.basename(bpy.data.filepath).split('.')[0]
# The thumb up's fist; the salute's fingertips (up the head, ahead, out) and the hand's length to them; the hands behind the
# head (up it, back, the fingers' rise): under the brim for who has a wide hat.
FIST = 0.82 if WHO in ('tatuado', 'woman', 'obra') else 1.12
_hand = (rest[P + 'RightHandIndex4'].translation - rest[P + 'RightHand'].translation).length * rig0.matrix_world.to_scale().x if P + 'RightHandIndex4' in rest else 0
TIP = 0.185 * K if WHO in ('tatuado', 'woman', 'obra') else _hand
HATS = ('chapeu', 'cowboy')
BROW = (0.40, 0.085, 0.135) if WHO in HATS else (0.52, 0.095, 0.085)
NAPE = (0.02, 0.045, 0.02) if WHO in HATS else (0.33, 0.055, 0.30) if WHO == 'obra' else (0.33, 0.035, 0.30)


def thumb_ways(ways):
    global THUMB
    THUMB = ways
    return {s: thumb_round(s) for s in SIDES}


FOLDED = thumb_ways(OWN_THUMBS)
# Low at its base and a little bent back at its end (the owner, 24/12: too stretched when it went straight up from the wrist).
UPRIGHT = thumb_ways({'Thumb1': (1.0, 0.35, 0.60), 'Thumb2': (0.35, 1.0, 0.20), 'Thumb3': (-0.15, 1.0, -0.10)})


def turned(s, fingers, thumb):
    """The hand's world turn, its fingers and its thumb these ways."""
    f, t, _ = axes[s]
    a = fingers.normalized(); b = (thumb - a * thumb.dot(a)).normalized()
    r = frame(a, b) @ frame(f, t).transposed()
    return (r @ rest[P + s + 'Hand'].to_3x3()).to_quaternion()


def fingers(basis, s, curl, thumb=None):
    """Each finger closed by `curl` (0 open to 1 a fist; by name or for all)."""
    f, t, p = axes[s]
    for b in bones:
        n = b.name[len(P):]
        if not n.startswith(s + 'Hand') or n == s + 'Hand':
            continue
        if 'Thumb' in n:
            basis[b.name] = thumb[s][b.name].copy() if thumb and b.name in thumb[s] else Matrix.Identity(4)
            continue
        k = curl.get(n[len(s + 'Hand'):-1], curl.get('', 0.0)) if isinstance(curl, dict) else curl
        basis[b.name] = curled(b, s, n[len(s + 'Hand'):-1], n[-1], (74.0 if n[-1] == '1' else 78.0) * k)


def arm_to(basis, s, wrist, hand, elbow):
    """The arm to `wrist`, the hand turned as `hand`, the turn round the forearm shared with it."""
    pose = ik_chain(fk(basis), *ARM(s), wrist, hand, elbow)
    _, lo, end = ARM(s)
    out = rebasis(pose, ARM(s), basis)
    q = out[end].to_quaternion()
    twist = 2 * math.atan2(q.y, q.w)
    twist = (twist + math.pi) % math.tau - math.pi
    keep = pose[end].copy()
    out[lo] = out[lo] @ Matrix.Rotation(0.55 * twist, 4, 'Y')
    pose = fk(out); pose[end] = keep
    out[end] = to_basis(pose, end)
    return out


def bend(basis, spine=0.0, head=0.0, breath=0.0):
    for n, k in (('Spine', 0.3), ('Spine1', 0.35), ('Spine2', 0.35)):
        turn_x(basis, P + n, spine * k + breath * k)
    for n, k in (('Neck', 0.4), ('Head', 0.6)):
        turn_x(basis, P + n, head * k - breath * 0.5 * k)


def aimed(basis, ways):
    """These bones turned, each to point its own way (the world's)."""
    turn = rig.matrix_world.to_3x3().normalized().inverted()
    out = dict(basis)
    for n, way in ways.items():
        pose = fk(out)
        q = (pose[n].to_3x3() @ Vector((0, 1, 0))).rotation_difference(turn @ way)
        at = pose[n].to_translation()
        pose[n] = Matrix.Translation(at) @ q.to_matrix().to_4x4() @ Matrix.Translation(-at) @ pose[n]
        out[n] = to_basis(pose, n)
    return out


rig = next(o for o in bpy.data.objects if o.type == 'ARMATURE')
# The crossed arms: the wrist (toward the other side, ahead, down: the right one's from the middle of the shoulders, the left
# one's from the right arm's muscle), the fingers in and up, the elbow out and low, the fingers' curl. Found by
# `cruzar_busca.py` (resting on each other, nothing inside anything).
CROSSED = {'Right': [0.044, 0.222, 0.243, 0.161, 0.364, 1.603, 0.237, 0.118], 'Left': [-0.115, 0.112, 0.006, -0.167, 0.270, 0.400, 0.100, 0.389]}
CROSSED = {
    'obra': {'Right': [-0.026, 0.294, 0.120, 0.257, 0.450, 2.499, 0.100, 0.184], 'Left': [-0.111, 0.160, -0.051, 0.868, -0.226, 2.500, 0.100, 0.341]},
    'woman': {'Right': [-0.001, 0.279, 0.177, 0.449, 0.087, 1.152, 0.100, 0.275], 'Left': [-0.155, 0.160, 0.032, 0.053, 0.396, 0.426, 0.102, 0.625]},
    'chapeu': {'Right': [0.016, 0.227, 0.237, 0.333, 0.308, 1.247, 1.011, 0.450], 'Left': [-0.084, 0.113, 0.003, 0.059, 0.292, 0.471, 0.100, 0.363]},
    'gordinho': {'Right': [0.040, 0.294, 0.144, -0.100, 0.204, 1.176, 0.100, 0.093], 'Left': [-0.169, 0.136, -0.030, -0.267, 0.471, 0.403, 0.156, 0.395]},
    'cowboy': {'Right': [0.016, 0.232, 0.229, 0.433, 0.489, 0.775, 0.100, 0.145], 'Left': [-0.130, 0.145, 0.014, -0.060, 0.113, 0.426, 0.100, 0.261]},
    'base': {'Right': [0.024, 0.209, 0.244, 0.068, -0.400, 1.328, 0.494, 0.450], 'Left': [-0.153, 0.153, 0.080, 0.357, 0.037, 0.602, 1.264, 0.318]},
    'maxdevmod': {'Right': [0.039, 0.244, 0.196, 0.271, 0.095, 2.046, 0.101, 0.214], 'Left': [-0.154, 0.155, 0.031, -0.151, 0.205, 0.686, 0.100, 0.415]},
}.get(WHO, CROSSED)
WALL = 0.27                                               # the wall, behind the feet's own place


def leaning(base, arms, leg, breath=0.0):
    """Leaning on the wall behind: how far the arms are crossed, and the right foot on the wall."""
    b = {k: v.copy() for k, v in base.items()}
    back = smooth(leg)
    move_hips_world(b, (Vector((0.045, 0.115, -0.028))) * back)
    bend(b, -3.0 * back, 6.0 * back, breath)
    pose = fk(b); own = {n: pose[n].copy() for n in LEGS}
    where, rot, knee_ = FEET['Left']
    pose = ik_chain(pose, *LEG('Left'), where, rot, knee_)
    where, rot, knee_ = FEET['Right']
    up = smooth(leg)
    on = Vector((where.x + 0.035, i0_y + WALL - 0.085, 0.44))
    pitch = Quaternion(X, math.radians(72.0 * smooth(leg / 0.8)))
    path = where.lerp(on, up) + FWD * 0.10 * math.sin(math.pi * up) + Z * 0.03 * math.sin(math.pi * up)
    pose = ik_chain(pose, *LEG('Right'), path, pitch @ rot, FWD + X * -0.12)
    k = smooth(leg / 0.35)
    for n in LEGS:
        pose[n] = mix(own[n], pose[n], k)
    b = rebasis(pose, LEGS, b)
    if arms > 0:
        chest = (world_pos(fk(b), P + 'RightArm') + world_pos(fk(b), P + 'LeftArm')) / 2
        done = {k: v.copy() for k, v in b.items()}
        # The right hand under the left arm; the left one resting on the right arm's muscle, its fingers over it and its thumb on
        # the inside (the owner, 24/12: "one over the other, not inside the other").
        for s in ('Right', 'Left'):
            across, ahead, down, in_, up, out_, low, curl = CROSSED[s]
            i = X if s == 'Right' else -X
            fingers(done, s, curl, FOLDED)
            at = chest
            if s == 'Left':
                pose = fk(done)
                at = world_pos(pose, P + 'RightArm').lerp(world_pos(pose, P + 'RightForeArm'), 0.66)
            done = arm_to(done, s, at + i * across + FWD * ahead - Z * down, turned(s, i + Vector((0, in_, up)), Z),
                          -i * out_ + Vector((0, -0.25, -low)))
        done = aimed(done, {P + 'LeftHandThumb1': Vector((-0.25, 1.0, 0.30)), P + 'LeftHandThumb2': Vector((-0.30, 1.0, 0.10)),
                            P + 'LeftHandThumb3': Vector((-0.35, 1.0, 0.0))})
        b = {n: mix(b[n], done[n], arms_w(n, arms)) for n in b}
    return b


FIRST = 'Left'                                             # the arm that goes first (measured: neither through the other)


def arms_w(n, t):
    """Crossing: the upper arms go out and ahead first, so the forearms come round in front of the belly."""
    d = 0.22 if 'Fore' in n else 0.30 if 'Hand' in n else 0.0
    d += 0.0 if FIRST in n else 0.12
    return smooth((t - d) / 0.58)


BREATH = 0.8
i0_y = (FEET['Left'][0].y + FEET['Right'][0].y) / 2


def gesture(name, u):
    """The whole body at `u` (0 to 1) of the gesture's loop."""
    b = {k: v.copy() for k, v in still.items()}
    breath = BREATH * sin(u)
    R = S['Right']
    out = Vector((-1, 0, 0))                              # away from the body, on the right
    if name == 'acenar':
        bend(b, -1, -2, breath)
        a = math.radians(20) * sin(3 * u)
        fingers(b, 'Right', 0.06)
        return arm_to(b, 'Right', R + out * (0.17 - 0.06 * sin(3 * u)) + FWD * 0.17 + Z * 0.20,
                      turned('Right', Vector((math.sin(a), -0.12, math.cos(a))), Vector((math.cos(a), 0, -math.sin(a)))), Vector((-0.7, 0.1, -1)))
    if name == 'joinha':                                  # his: the forearm level at the belly's height, looking at it
        push = 0.5 - 0.5 * math.cos(2 * u * math.tau)
        bend(b, 2, 9 - 2 * push, breath)
        fingers(b, 'Right', FIST, UPRIGHT)                # more than that and the fist is a cone
        return arm_to(b, 'Right', R + X * 0.01 + FWD * (0.37 + 0.02 * push) + Z * (-0.155 + 0.02 * push),
                      turned('Right', FWD + Z * 0.22 + X * 0.12, Z), Vector((-0.45, 0.2, -1)))
    if name == 'vem_ca':
        k = 0.5 - 0.5 * math.cos(3 * u * math.tau)        # 0 away, 1 toward the person
        bend(b, 2 - 3 * k, -4, breath)
        a = math.radians(48 - 62 * k)
        fingers(b, 'Right', 0.10 + 0.42 * k)
        return arm_to(b, 'Right', R + out * 0.05 + FWD * (0.35 - 0.10 * k) + Z * (-0.06 + 0.08 * k),
                      turned('Right', FWD * math.sin(a) + Z * math.cos(a), -X), Vector((-0.5, 0.2, -1)))
    if name == 'palmas':
        k = abs(math.cos(3 * u * math.tau)) ** 0.8        # 6 claps
        bend(b, 2, -2, breath)
        mid = Vector((0, (S['Right'].y + S['Left'].y) / 2, (S['Right'].z + S['Left'].z) / 2)) + FWD * 0.29 - Z * 0.13
        for s in SIDES:
            o = out if s == 'Right' else -out
            fingers(b, s, 0.05)
            b = arm_to(b, s, mid + o * (0.030 + 0.10 * k), turned(s, FWD * 0.75 + Z * 0.65 + o * (0.18 * k), Z * 0.75 - FWD * 0.65),
                       o * 0.8 + Vector((0, 0.2, -1)))
        return b
    if name == 'rendido':                                 # the hands up high, open, still
        bend(b, -2, 1, breath)
        for s in SIDES:
            o = out if s == 'Right' else -out
            fingers(b, s, 0.0, FOLDED)
            b = arm_to(b, s, world_pos(fk(b), P + s + 'Arm') + o * 0.15 + FWD * 0.07 + Z * (0.36 + 0.006 * sin(u)),
                       turned(s, Z + o * 0.08, -o), o * 1.0 + FWD * 0.35 - Z * 0.35)
        return b
    if name == 'cabeca':                                  # as the police ask: the hands behind the head, the elbows out
        bend(b, -1, 5, breath)
        pose = fk(b)
        h, top = world_pos(pose, P + 'Head'), world_pos(pose, P + 'HeadTop_End')
        for s in SIDES:
            o = out if s == 'Right' else -out
            fingers(b, s, 0.22)
            f = -o * 0.62 + Vector((0, 0.72, NAPE[2]))
            b = arm_to(b, s, h + (top - h) * NAPE[0] + o * 0.150 + Vector((0, NAPE[1], 0)), turned(s, f, -Z + Vector((0, 0.2, 0))),
                       o * 1.0 + FWD * 0.30 + Z * 0.05)
        return b
    if name == 'encostado':                               # his: the back and a foot on the wall, the arms crossed
        return leaning(b, 1.0, 1.0, breath)
    # continência
    bend(b, -2, -3, breath * 0.6)
    fingers(b, 'Right', 0.0)
    pose = fk(b)
    h, top = world_pos(pose, P + 'Head'), world_pos(pose, P + 'HeadTop_End')
    brow = h + (top - h) * BROW[0] + FWD * BROW[1] + out * BROW[2]
    way = Vector((0.74, -0.10, 0.62)).normalized()
    return arm_to(b, 'Right', brow - way * TIP, turned('Right', way, Vector((0, 1, 0)) + Z * 0.25), Vector((-1, 0.05, -0.35)))


def between(a, b, t):
    """From `a` to `b`: the upper arm first, then the forearm, the hand and the fingers."""
    def w(n):
        d = 0.0
        if 'Fore' in n: d = 0.08
        elif 'Hand' in n: d = 0.16
        return smooth((t - d) / 0.84)
    return {n: mix(a[n], b[n], w(n)) for n in a}


def rising(n, t, a=None):
    """The gesture coming (0 to 1) from standing's first frame, or going back to it from `a`."""
    if n == 'encostado':
        return leaning(still, min(1.0, t / 0.62), max(0.0, (t - 0.42) / 0.58)) if a is None else leaning(still, min(1.0, t / 0.75), max(0.0, (t - 0.2) / 0.8), a)
    return between(still, loops[n][0] if a is None else a, t) if a is None else between(a, still, 1 - t)


def turned_most(a, b):
    pa, pb = fk(a), fk(b)
    names = [n for n in pa if not any(k in n for k in ('Index', 'Thumb', 'Middle', 'Ring', 'Pinky'))]
    turns = [math.degrees(pa[n].to_quaternion().rotation_difference(pb[n].to_quaternion()).angle) for n in names]
    return max(min(d, 360 - d) for d in turns), 100 * max((world_pos(pa, n) - world_pos(pb, n)).length for n in names)


loops = {n: [gesture(n, i / LOOP) for i in range(LOOP + 1)] for n in NAMES}
raises = {n: [rising(n, i / RAISE[n]) for i in range(RAISE[n])] for n in NAMES}


def lowering(n, k):
    """From an eighth of the gesture back to standing's first frame."""
    a = 0.8 * sin(k / POINTS) if n == 'encostado' else loops[n][k * LOOP // POINTS]
    return [rising(n, 1 - i / LOWER[n], a) for i in range(LOWER[n] + 1)]


for n in NAMES:
    up = raises[n] + loops[n][:1]
    down = lowering(n, 0)
    print('GESTO %-12s levantar %4.1f graus %4.1f cm | gesto %4.1f graus %4.1f cm | abaixar %4.1f graus %4.1f cm | fecha %.3f' % (
        n, *max(turned_most(a, b) for a, b in zip(up, up[1:])), *max(turned_most(a, b) for a, b in zip(loops[n], loops[n][1:])),
        *max(turned_most(a, b) for a, b in zip(down, down[1:])), turned_most(loops[n][0], loops[n][-1])[0]))
lean = [fk(b) for b in raises['encostado'] + loops['encostado'] + lowering('encostado', 0)]
print('GESTO encostado: o pe esquerdo sai do lugar ate %.2f cm' % max(100 * (world_pos(p, P + 'LeftFoot') - FEET['Left'][0]).length for p in lean))

show, marks = [], []
for n in NAMES:
    show += [idle.at((i - 12) / idle.cycle) for i in range(12)] + raises[n]
    marks.append(len(show))
    show += loops[n][:LOOP] + lowering(n, 0)[:-1]
sc['marks'] = marks + [len(show)]
write('gesto_previa', [(i + 1, b) for i, b in enumerate(show)])
if not QUICK:
    first = []
    for k in range(32):
        point = k / 32
        first += [idle.at(point + (i - 13) / idle.cycle) for i in range(13)]
        a = idle.at(point)
        first += [{n: mix(a[n], still[n], smooth(i / (EASE - 1))) for n in a} for i in range(EASE)]
    for n in NAMES:
        for k in range(POINTS):
            down = lowering(n, k)
            first += [down[0]] * 2 + down[1:] + [still] * 4
    write('gesto_1', [(i + 1, b) for i, b in enumerate(first)])
    second = []
    for n in NAMES:
        second += raises[n] + loops[n] + [loops[n][1]]
    write('gesto_2', [(i + 1, b) for i, b in enumerate(second)])
for o in bpy.data.objects:
    if o.type == 'MESH':
        for m in o.modifiers:
            m.show_viewport = True
use(act('parado')); sc.frame_set(1)
bpy.ops.wm.save_as_mainfile(filepath=SAVE, copy=True)
