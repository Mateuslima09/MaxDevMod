# MAXDEV MOD: pegar o celular no bolso sem corte seco (2026-12-23, TRANSICOES.md §18): o caminho contrário do guardar.
#
#   pegar_1  a mão vazia do parado (32 pontos) ou do andar (16) até o bolso (o modelo sem o celular): 8 antes, 16, 4 no bolso.
#   pegar_2  do bolso ao digitando ou ao andando com ele (o modelo com o celular): 3 no bolso, 14, 8 depois.
#
#   blender -b <x_animada.blend> --python-exit-code 1 --python pegar_celular.py -- <fase da corrida>
import os
_src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'sair_e_guardar.py'), encoding='utf-8').read()
exec(_src.split('# ---- setting off')[0])
i0 = fk(idle.at(0))
exec(_src.split('# ---- the phone into the pocket')[1].split('\nframes, at = [], 1')[0])

STANDING, WALKING = 32, 16
# Pouco antes da passada, não quase uma depois: o plugin conta do zero, e as três passadas dele não são iguais.
OFF = (OFF + 0.5) % 1.0 - 0.5
END = N2 - 1
wrist = P + 'RightHand'
turn_of = lambda pose, n: (MW.to_3x3() @ pose[n].to_3x3()).to_quaternion()
TAKE = []
for piece in range(STANDING + WALKING):
    way = 0 if piece < STANDING else 1
    mixer = Blend()
    for i in range(-BEFORE2, N2 + AFTER2):
        t = i / END
        if way == 0:
            a = idle.at(piece / STANDING + i / idle.cycle)
            b = typed(T0 + max(i - END, 0))
        else:
            psi = (piece - STANDING) / WALKING + min(i, END) / walk.cycle
            a = walk.at(psi)
            b = stroll.at((psi - OFF) / STRIDES + max(i - END, 0) / stroll.cycle)
        if i <= 0 or i >= END:
            TAKE.append(a if i <= 0 else b); continue

        def weight(n):
            if 'RightHand' in n:                         # it closes round the phone in the pocket
                return smooth((i - 5) / (POCKET - 5))
            if n in RARM:
                return smooth(t / 0.70)
            if any(k in n for k in ('Leg', 'Foot', 'Toe', 'Hips')):
                return smooth((t - 0.2) / 0.8)
            if 'Left' in n:                              # the other hand comes as the phone does
                return smooth((t - 0.35) / 0.65)
            return smooth((t - 0.10) / 0.85)
        basis = mixer(a, b, weight)
        turn_x(basis, P + 'Neck', 5.0 * bump(t, 0.5, 0.3))
        pose, pa, pb = fk(basis), fk(a), fk(b)
        own = {k: v.copy() for k, v in pose.items()}
        A, B, O = in_pocket(pose), world_pos(pb, wrist), world_pos(pa, wrist)
        down = smooth(i / (POCKET - 2)); up = smooth((i - POCKET - 1) / (END - POCKET - 1))
        to = O.lerp(A, down) + Vector((-0.02, -0.015, 0.035)) * math.sin(math.pi * down) * (0 < down < 1)
        to = to.lerp(B, up) + Vector((-0.05, -0.03, 0.0)) * math.sin(math.pi * up) * (0 < up < 1)
        to.z -= 0.035 * bump(i, POCKET, 4.0)
        q = turn_of(pa, wrist).slerp(turn_of(pose, P + 'Hips') @ hips_idle.inverted() @ hand_idle, smooth(i / (POCKET - 3)))
        q = q.slerp(turn_of(pb, wrist), up)
        pose = ik_chain(pose, *RARM, to, q, Vector((-0.45, 1.0, -0.1)))
        k = smooth(min(t, 1 - t) / 0.2)
        for n in RARM:
            pose[n] = mix(own[n], pose[n], k)
        names = list(RARM)
        if way == 0:
            for s in SIDES:
                f = P + s + 'Foot'; v = smooth((t - 0.2) / 0.8)
                pose = ik_chain(pose, *LEG(s), world_pos(pa, f).lerp(world_pos(pb, f), v), foot_rot_w(pa, s).slerp(foot_rot_w(pb, s), v), knee(pa, s).lerp(knee(pb, s), v))
                for n in LEG(s):
                    pose[n] = mix(own[n], pose[n], smooth(min(t, 1 - t) / 0.1))
            names += LEGS
        TAKE.append(rebasis(pose, names, basis))

B2 = BEFORE2 + N2 + AFTER2
HAND, RAISE = [], []
for k in range(STANDING + WALKING):
    block = TAKE[k * B2:(k + 1) * B2]
    pocket = block[BEFORE2 + POCKET]
    HAND += block[:BEFORE2 + POCKET + 1] + [pocket] * 4
    RAISE += [pocket] * 3 + block[BEFORE2 + POCKET + 1:]
write('pegar_1', [(i + 1, b) for i, b in enumerate(HAND)]); write('pegar_2', [(i + 1, b) for i, b in enumerate(RAISE)])


def J(b):
    p = fk(b); return {n: world_pos(p, n) for n in p}


def biggest(fr):
    js = [J(b) for b in fr]; far = [(100 * max((p[n] - q[n]).length for n in p), i) for i, (p, q) in enumerate(zip(js, js[1:]))]
    return max(far)


for name, first, n in (('parado->digitando', 0, STANDING), ('andar->andando com ele', STANDING, WALKING)):
    print("PEGAR %s: maior passo %.1f cm no quadro %d" % (name, *max(biggest(TAKE[(first + p) * B2:(first + p + 1) * B2]) for p in range(0, n, 3))))
print("QUADROS pegar_1 %d, pegar_2 %d; passadas %d, fase %.4f" % (len(HAND), len(RAISE), STRIDES, OFF))
for o in bpy.data.objects:
    if o.type == 'MESH':
        for m in o.modifiers:
            m.show_viewport = True
use(act('parado')); sc.frame_set(1)
bpy.ops.wm.save_mainfile()
