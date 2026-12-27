# MAXDEV MOD: girar a manivela dos pés da carreta (2026-12-24, TRANSICOES.md §20), do vídeo que o dono gravou: em pé, os pés
# parados, a cabeça baixa olhando as mãos, as duas mãos juntas na manivela. Elas sobem perto da barriga, vão para a frente
# na altura do peito, descem com os braços esticados e voltam por baixo. O tronco vai um pouco junto.
#
#   manivela_1        pegar e soltar: 32 pedaços de 42 quadros (13 do parado, 25 até a manivela, 4 parado nela), um para cada
#                     ponto do parado; depois 16 de 32 (2 na manivela, 25 até o parado, 5 no 1º quadro dele), um para cada
#                     dezesseis avos da volta
#   manivela_sobe     a volta inteira, TURN quadros (o último = o primeiro), a partir de START; no jogo, os pés sobem
#   manivela_desce    a mesma ao contrário
#   manivela_previa   parado, pegar na manivela, voltas no ritmo do vídeo, soltar, parado (só para mostrar ao dono)
#
#   blender -b <x_animada.blend> --python-exit-code 1 --python girar_manivela.py -- <cena a salvar.blend>
import os
_src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'sair_e_guardar.py'), encoding='utf-8').read()
_src = _src.split('# ---- setting off')[0].replace("RUN_PHASE = float(sys.argv[sys.argv.index('--') + 1])", '')
exec(_src)
SAVE = sys.argv[sys.argv.index('--') + 1]
TURN, IN, OUT = 60, 24, 24
START = 0.75                                             # onde na volta as mãos pegam: embaixo, onde o cabo descansa
i0 = fk(idle.at(0))
UP = Vector((0, 0, 1))
shoulder = (world_pos(i0, P + 'RightArm') + world_pos(i0, P + 'LeftArm')) / 2
REACH = sum((world_pos(i0, b) - world_pos(i0, a)).length for a, b in ((P + 'RightArm', P + 'RightForeArm'), (P + 'RightForeArm', P + 'RightHand')))
# A manivela de verdade (o dono, 24/12: "grudar o personagem naquela manivela"): a da carreta de cortina da SCS, a mais
# comum do jogo: o eixo a 1,02 m do chão, o raio 0,237 m; o corpo fica AHEAD atrás do eixo. As outras, o plugin ajusta.
K = REACH / 0.49
FLOOR = min(world_pos(i0, P + s + 'ToeBase').z for s in SIDES)
AHEAD, HEIGHT, RY, RZ = 0.42, 1.02, 0.237, 0.237
CENTRE = Vector((0, shoulder.y, HEIGHT)) + FWD * AHEAD
FEET = {s: (world_pos(i0, P + s + 'Foot'), foot_rot_w(i0, s), knee(i0, s)) for s in SIDES}


def handle(psi):
    a = psi * math.tau
    return CENTRE - FWD * RY * math.cos(a) + UP * RZ * math.sin(a)


# The hands' own axes, from their bones at rest: along the fingers, toward the thumb, off the palm.
axes = {}
for s in SIDES:
    at = lambda n: rest[P + s + n].translation
    # With a ring finger too (the men but the Tatuado), the fingers' way is between it and the index.
    knuckles = (at('HandIndex1') + at('HandRing1')) / 2 if P + s + 'HandRing1' in rest else at('HandIndex1')
    f = (knuckles - at('Hand')).normalized()
    t = at('HandThumb1') - at('Hand'); t = (t - f * t.dot(f)).normalized()
    p = t.cross(f) if s == 'Right' else f.cross(t)
    axes[s] = (f, t, p)
frame = lambda x, y: Matrix((x, y, x.cross(y))).transposed()


def hand_rot(s, ahead):
    """The hand's world turn: its knuckles toward `ahead`, its thumb toward the other hand, palm down over the handle."""
    f, t, _ = axes[s]
    thumb = Vector((1 if s == 'Right' else -1, 0, 0))
    r = frame(ahead, thumb) @ frame(f, t).transposed()   # rest (armature's space) to world
    return (r @ rest[P + s + 'Hand'].to_3x3()).to_quaternion()


# The thumb round the handle (the owner: it pointed ahead): down behind it, then under it, by the index finger. Each bone's
# way (along the fingers, toward the thumb, off the palm), turned from its way at rest.
TOGETHER = 0.85 if os.path.basename(bpy.data.filepath).split('.')[0] == 'base' else 0.0
THUMB = {'Thumb1': (-0.02, 0.10, 1.0), 'Thumb2': (0.50, -0.12, 0.86), 'Thumb3': (0.93, -0.30, 0.10)}

if TOGETHER:   # a real hand's: across under the handle to the index finger, not hanging from it
    THUMB = {'Thumb1': (0.50, 0.25, 0.83), 'Thumb2': (0.86, -0.12, 0.50), 'Thumb3': (0.90, -0.38, -0.20)}


def thumb_round(s):
    f, t, p = axes[s]
    out, turned = {}, {P + s + 'Hand': rest[P + s + 'Hand'].to_quaternion()}
    for i, (name, way) in enumerate(THUMB.items(), 1):
        n = P + s + 'Hand' + name
        along = rest[P + s + 'HandThumb%d' % (i + 1)].translation - rest[n].translation
        want = f * way[0] + t * way[1] + p * way[2]
        q = along.normalized().rotation_difference(want.normalized()) @ rest[n].to_quaternion()
        up = parent[n]
        kept = turned[up] @ rest[up].to_quaternion().inverted() @ rest[n].to_quaternion()
        out[n] = (kept.inverted() @ q).to_matrix().to_4x4()
        turned[n] = q
    return out


thumbs = {s: thumb_round(s) for s in SIDES}


# The base man has a real hand, its fingers fanned at rest: closed as they are, they are a claw. Each brought beside the
# others first (the world's turn of the whole finger; the others' hands, one piece, keep theirs).


def beside(s, finger):
    f, t, p = axes[s]
    if not TOGETHER or P + s + 'Hand' + finger + '2' not in rest:
        return Quaternion()
    along = rest[P + s + 'Hand' + finger + '3'].translation - rest[P + s + 'Hand' + finger + '1'].translation
    flat = (along - p * along.dot(p)).normalized()
    return Quaternion().slerp(flat.rotation_difference(f), TOGETHER)


def curled(b, s, finger, joint, degrees):
    """A finger's bone closed by `degrees`, its finger beside the others."""
    f, t, p = axes[s]
    side = beside(s, finger)
    r = rest[b.name].to_3x3()
    axis = r.inverted() @ (side.inverted() @ f.cross(p).normalized())
    q = Quaternion(axis.normalized(), math.radians(degrees))
    if joint == '1':
        q = (r.inverted() @ side.to_matrix() @ r).to_quaternion() @ q
    return q.to_matrix().to_4x4()


GRASP = {'1': 66.0, '2': 80.0, '3': 44.0} if TOGETHER else {'1': 70.0}


def fist(basis, s, w):
    f, t, p = axes[s]
    for b in bones:
        n = b.name[len(P):]
        if not n.startswith(s + 'Hand') or n == s + 'Hand':
            continue
        if 'Thumb' in n:
            if b.name in thumbs[s]:
                basis[b.name] = mix(basis[b.name], thumbs[s][b.name], w)
            continue
        closed = curled(b, s, n[len(s + 'Hand'):-1], n[-1], GRASP.get(n[-1], 62.0))
        basis[b.name] = mix(basis[b.name], closed, w)


# Shorter arms than the Tatuado's lean further to hold the handle all the way round (metres at the shoulders; found below).
EXTRA = 0.0
# Bigger in front: further back as the handle comes to the belly (metres at the belly), the elbows further out.
BACK, ELBOWS = {'gordinho': (0.19, 2.6), 'obra': (0.09, 1.0)}.get(os.path.basename(bpy.data.filepath).split('.')[0], (0.0, 0.0))


def crank(psi, base, w=1.0):
    """The body at the crank, `psi` of the turn: over `base`, standing; `w` how much of the body's lean is there."""
    a = psi * math.tau
    # Back and upright as the handle comes to the belly, after it as it goes (the owner: "the arms go through the body").
    far, low = -math.cos(a), -math.sin(a)
    out = (1 + far) / 2
    basis = {k: v.copy() for k, v in base.items()}
    # The most between far and low, where the handle is the furthest from the shoulders.
    more = EXTRA * (1 + (far + low) / math.sqrt(2)) / 2 - BACK * (1 - out)
    move_hips_world(basis, (FWD * (0.020 + 0.070 * far + 0.4 * more) - UP * (0.035 + 0.025 * low)) * w)
    turn_x(basis, P + 'Spine', (-1.0 + 19.0 * out + 6.0 * low + math.degrees(0.6 * more / 0.40)) * w)
    turn_x(basis, P + 'Spine1', (1.0 + 16.0 * out + 5.0 * low) * w)
    turn_x(basis, P + 'Spine2', (2.0 + 9.0 * out + 1.0 * low) * w)
    turn_x(basis, P + 'Neck', (13.0 - 2.0 * far + 1.5 * low) * w)
    turn_x(basis, P + 'Head', (11.0 - 2.0 * far + 2.0 * low) * w)
    pose = fk(basis)
    from_ = fk(base)
    own = {n: pose[n].copy() for n in LEGS}
    for s in SIDES:
        # From where `base` has them (standing moves them a little) to standing's first frame.
        where, rot, bend = FEET[s]
        q = foot_rot_w(from_, s)
        if q.dot(rot) < 0:
            q.negate()
        where, rot, bend = world_pos(from_, P + s + 'Foot').lerp(where, w), q.slerp(rot, w), knee(from_, s).lerp(bend, w)
        pose = ik_chain(pose, *LEG(s), where, rot, bend)
    # Worked out, a leg nearly straight is bent a little (2 cm at the knee): come into, not all at once.
    k = smooth(w / 0.35)
    for n in LEGS:
        pose[n] = mix(own[n], pose[n], k)
    basis = rebasis(pose, LEGS, basis)
    return basis


def grip(s, psi):
    """Where the wrist is, and the hand's turn, holding the handle."""
    at = handle(psi) + Vector((-0.052 if s == 'Right' else 0.052, 0, 0))
    a = psi * math.tau
    tilt = math.radians(24.0 - 17.0 * math.sin(a) - 5.0 * math.cos(a))   # with the forearm
    ahead = FWD * math.cos(tilt) - UP * math.sin(tilt)
    palm = -UP * math.cos(tilt) - FWD * math.sin(tilt)
    along, off = (0.120, 0.026) if TOGETHER else (0.082 * K, 0.026 * K)   # in the palm by the knuckles, not at the wrist
    return at - ahead * along - palm * off, hand_rot(s, ahead)


def pole(s, psi):
    """Which way the elbow points: down, and out to the side as the handle is by the belly."""
    near = smooth((1 + math.cos(psi * math.tau)) / 2)
    side = 0.6 + (0.8 + ELBOWS) * near
    return Vector((-side if s == 'Right' else side, 0.45 - 0.15 * near, -1.0 + 0.3 * near))


def at_crank(psi, base, body=1.0, reach=None):
    """`reach`: for each hand, how far it's come from hanging (0) to the handle (1)."""
    basis = crank(psi, base, body)
    reach = reach or {s: 1.0 for s in SIDES}
    for s in SIDES:
        fist(basis, s, smooth((reach[s] - 0.1) / 0.9))
    pose = fk(basis); own = {k: v.copy() for k, v in pose.items()}
    names = list(LEGS)
    for s in SIDES:
        w = reach[s]
        if w <= 0:
            continue
        wrist = P + s + 'Hand'
        to, q = grip(s, psi)
        hang = world_pos(own, wrist)
        arc = (FWD * 0.05 + Vector((-0.03 if s == 'Right' else 0.03, 0, 0))) * math.sin(math.pi * w)
        qh = (MW.to_3x3() @ own[wrist].to_3x3()).to_quaternion()
        if qh.dot(q) < 0:
            q.negate()
        H, E = world_pos(own, P + s + 'Arm'), world_pos(own, P + s + 'ForeArm')
        bend = ((E - H) * 3).lerp(pole(s, psi), smooth(w / 0.5))
        pose = ik_chain(pose, *ARM(s), hang.lerp(to, w) + arc, qh.slerp(q, w), bend)
        k = smooth(w / 0.18)
        for n in ARM(s):
            pose[n] = mix(own[n], pose[n], k)
        names += ARM(s)
    return rebasis(pose, names, basis)


still = idle.at(0)


def missed():
    return max((world_pos(fk(at_crank(k / 24, still)), P + s + 'Hand') - grip(s, k / 24)[0]).length for k in range(24) for s in SIDES)


while missed() > 0.004 and EXTRA < 0.24:
    EXTRA += 0.01
print('MANIVELA inclina mais %.0f cm' % (100 * EXTRA))
write('manivela_sobe', [(i + 1, at_crank(START + i / TURN, still)) for i in range(TURN + 1)])
write('manivela_desce', [(i + 1, at_crank(START - i / TURN, still)) for i in range(TURN + 1)])


def taking(t, base):
    """From `base` (a point of standing) to the crank, `t` 0 to 1."""
    if t <= 0:
        return base
    w = smooth(t)
    body = {k: mix(base[k], still[k], w) for k in still}
    return at_crank(START, body, w, {'Right': smooth(t / 0.92), 'Left': smooth((t - 0.08) / 0.92)})


def letting(t, psi):
    if t >= 1:
        return still
    return at_crank(psi, still, 1 - smooth(t), {'Right': 1 - smooth(t / 0.92), 'Left': 1 - smooth((t - 0.08) / 0.92)})


pieces = []
for k in range(32):
    point = k / 32
    pieces += [idle.at(point + (i - 13) / idle.cycle) for i in range(13)]
    pieces += [taking(i / IN, idle.at(point)) for i in range(IN + 1)]
    pieces += [at_crank(START, still)] * 4
for k in range(16):
    pieces += [at_crank(k / 16, still)] * 2
    pieces += [letting(i / OUT, k / 16) for i in range(OUT + 1)]
    pieces += [still] * 5
write('manivela_1', [(i + 1, b) for i, b in enumerate(pieces)])


def turned_most(a, b):
    """The worst bone's turn (degrees) and place (cm), but the fingers', from one frame to the next, in the character's space."""
    pa, pb = fk(a), fk(b)
    arms = [n for n in pa if 'HandIndex' not in n and 'HandThumb' not in n]
    turns = [math.degrees(pa[n].to_quaternion().rotation_difference(pb[n].to_quaternion()).angle) for n in arms]
    return max(min(d, 360 - d) for d in turns), 100 * max((world_pos(pa, n) - world_pos(pb, n)).length for n in arms)


inner = [turned_most(a, b) for i, (a, b) in enumerate(zip(pieces, pieces[1:])) if (i + 1) % 42 != 0 or i >= 1344 if i < 1344 or (i + 1 - 1344) % 32 != 0]
print('MANIVELA pior passo dentro dos pedacos: %.1f graus, %.1f cm' % (max(d for d, _ in inner), max(c for _, c in inner)))
print('MANIVELA parado -> pegar: %.2f graus, %.2f cm' % max(turned_most(pieces[42 * k + 13], pieces[42 * k + 14]) for k in range(32)))
turn = [at_crank(START + i / TURN, still) for i in range(TURN + 1)]
print('MANIVELA volta, pior quadro: %.1f graus, %.1f cm; fecha em %.3f graus' % (*max(turned_most(a, b) for a, b in zip(turn, turn[1:])), turned_most(turn[0], turn[-1])[0]))

# ---- the preview: standing, taking hold, three turns and a bit, letting go, standing
SPEED = 1 / 84                                           # a turn in 2.8 s, as the video's
show, psi = [], START
for i in range(20):
    show.append(idle.at((i - 20) / idle.cycle))
for i in range(IN):
    t = i / IN
    show.append(at_crank(psi, still, smooth(t / 0.9), {'Right': smooth(t / 0.88), 'Left': smooth((t - 0.12) / 0.88)}))
n = int(3 / SPEED)
for i in range(n):
    ramp = min(1.0, i / 12, (n - i) / 12)
    show.append(at_crank(psi, still)); psi += SPEED * smooth(ramp)
for i in range(OUT):
    t = i / OUT
    show.append(at_crank(psi, still, 1 - smooth(t), {'Right': 1 - smooth(t / 0.9), 'Left': 1 - smooth((t - 0.1) / 0.9)}))
for i in range(20):
    show.append(idle.at(i / idle.cycle))
write('manivela_previa', [(i + 1, b) for i, b in enumerate(show)])

joints = lambda b: (lambda p: {n: world_pos(p, n) for n in p})(fk(b))
js = [joints(b) for b in show]
worst = max((100 * max((p[n] - q[n]).length for n in p), i) for i, (p, q) in enumerate(zip(js, js[1:])))
miss = max((world_pos(fk(at_crank(k / 24, still)), P + s + 'Hand') - grip(s, k / 24)[0]).length for k in range(24) for s in SIDES)
far = max((world_pos(p, P + s + 'Hand') - world_pos(p, P + s + 'Arm')).length for k in range(24) for p in [fk(at_crank(k / 24, still))] for s in SIDES)
print('MANIVELA chao %.3f ombro %s braco mais esticado %.3f de %.3f' % (FLOOR, [round(v, 3) for v in shoulder], far, REACH))
print("MANIVELA alcance %.3f; centro %s; maior passo %.1f cm no quadro %d de %d; mao fora da manivela ate %.1f cm" % (REACH, [round(v, 3) for v in CENTRE], *worst, len(show), miss * 100))
for o in bpy.data.objects:
    if o.type == 'MESH':
        for m in o.modifiers:
            m.show_viewport = True
use(act('parado')); sc.frame_set(1)
bpy.ops.wm.save_as_mainfile(filepath=SAVE, copy=True)
