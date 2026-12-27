# MAXDEV MOD: sair do parado sem troca seca, e guardar o celular no bolso (2026-12-22, TRANSICOES.md §16 e §17).
# O jogo não mistura animações, então a mistura vem pronta, em pedaços, como em passo_v3.py.
#
#   sair       para cada 1/32 do parado, dois pedaços: parado->andar e parado->correr. Começa onde os pés do passo estão
#              lado a lado (como no parado): um fica preso no chão e o outro dá o 1º passo. 7 quadros antes (o parado),
#              14 da saída (0,43 s), 4 depois (o passo), os mesmos 14 de trás para a frente (tecla solta no meio: o pé
#              volta, da mesma pose) e 4 do parado.
#   guardar_1  a mão direita com o celular até o bolso (o modelo com o celular): 8 antes, 16, 4 parado no bolso.
#   guardar_2  do bolso ao parado ou ao andar (o modelo sem ele): 3 no bolso, 14, 8 depois. 28 pedaços digitando (4 ainda
#              levantando o celular, 24 no ciclo) e 12 andando com ele.
#
#   blender -b <x_animada.blend> --python-exit-code 1 --python sair_e_guardar.py -- <fase da corrida: 0.03 homem, 0.06 mulher>
import os
exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'agachar_v2.py'), encoding='utf-8').read().split('# ---- the sources')[0])
RUN_PHASE = float(sys.argv[sys.argv.index('--') + 1])
for o in bpy.data.objects:
    if o.type == 'MESH':
        for m in o.modifiers:
            m.show_viewport = False
LEGS = [n for s in SIDES for n in LEG(s)]
RARM = list(ARM('Right'))
act = lambda n: bpy.data.actions[n]
foot = lambda pose, s: world_pos(pose, P + s + 'Foot')


class Pace:
    def __init__(self, name):
        self.act = act(name); self.f0, f1 = self.act.frame_range; self.cycle = f1 - self.f0

    def at(self, psi):
        return basis_at(self.act, self.f0 + (psi % 1.0) * self.cycle)


def knee(pose, s):
    H, K, A = (world_pos(pose, n) for n in LEG(s))
    d = (A - H).normalized(); k = (K - H) - d * (K - H).dot(d)
    return k.normalized() if k.length > 0.02 else FWD.copy()


def turn_x(basis, n, deg):
    pose = fk(basis); p = world_pos(pose, n)
    pose[n] = MWI @ Matrix.Translation(p) @ Matrix.Rotation(math.radians(deg), 4, 'X') @ Matrix.Translation(-p) @ MW @ pose[n]
    loc, rot, _ = to_basis(pose, n).decompose()
    basis[n] = Matrix.Translation(loc) @ rot.to_matrix().to_4x4()


class Blend:
    """Two bases mixed, each bone the same way round all along."""
    def __init__(self):
        self.neg = None

    def __call__(self, a, b, w):
        dots = {n: a[n].to_quaternion().dot(b[n].to_quaternion()) for n in a}
        if self.neg is None:
            self.neg = {n: d < 0 for n, d in dots.items()}
        for n, d in dots.items():
            if (d < 0) != self.neg[n] and abs(d) > 0.5:
                self.neg[n] = not self.neg[n]
        return {n: mix_sign(a[n], b[n], w(n), self.neg[n]) for n in a}


walk, run, idle = Pace('andar'), Pace('correr'), Pace('parado')
PLANT, STEP = 'Left', 'Right'

# ---- setting off
N, BEFORE, AFTER, WAYS, TAIL = 14, 7, 4, 32, 4
i0 = fk(idle.at(0))


def side_by_side(g):
    """Where in the gait the planted foot is under the body as standing has it, on the ground."""
    best = None
    for k in range(400):
        psi = k / 400; p = fk(g.at(psi)); a, b = foot(p, PLANT), foot(p, STEP)
        if a.z > b.z:
            continue
        d = abs(a.y - foot(i0, PLANT).y)
        if best is None or d < best[0]:
            best = (d, psi)
    return best[1]


START = {'andar': side_by_side(walk), 'correr': side_by_side(run)}
RATE = {'andar': 0.5, 'correr': 0.35}                   # the cadence it starts at, of the gait's own
frames, at = [], 1
for piece in range(WAYS):
    for name, g, lean in (('andar', walk, 3.0), ('correr', run, 7.0)):
        c0, mixer = RATE[name], Blend()
        psi = START[name]
        s0 = fk(idle.at(piece / WAYS)); g0 = fk(g.at(psi))
        gap = {s: foot(s0, s) - foot(g0, s) for s in SIDES}
        first = len(frames)
        for i in range(-BEFORE, N + AFTER):
            t = i / (N - 1)
            if i > 0:
                psi += (2 * c0 + (1 - c0) * (smooth((i - 1) / (N - 1)) + smooth(t))) / 2 / g.cycle
            a = idle.at((piece / WAYS) + i / idle.cycle if i < 0 else piece / WAYS + i / idle.cycle)
            if i <= 0 or i >= N - 1:
                frames.append((at, a if i <= 0 else g.at(psi))); at += 1; continue
            b = g.at(psi)
            basis = mixer(a, b, lambda n: smooth((t - 0.5 * delay(n)) / (1 - 0.5 * delay(n))))
            turn_x(basis, P + 'Spine', lean * bump(t, 0.4, 0.4)); turn_x(basis, P + 'Neck', -0.8 * lean * bump(t, 0.4, 0.4))
            pose, pa, pb = fk(basis), fk(a), fk(b)
            own = {k: v.copy() for k, v in pose.items()}
            w = smooth(t)
            for s in SIDES:
                f = P + s + 'Foot'
                if s == PLANT:                          # it stays where it was on the ground, the body going over it
                    to = foot(pb, s) + gap[s] * (1 - w); v = w
                else:                                   # it leaves the ground into the gait's own swing
                    v = smooth(t / 0.7); to = foot(s0, s).lerp(foot(pb, s), v)
                pose = ik_chain(pose, *LEG(s), to, foot_rot_w(pa, s).slerp(foot_rot_w(pb, s), v), knee(pa, s).lerp(knee(pb, s), v))
            k = smooth(min(t, 1 - t) / 0.12)
            for n in LEGS:
                pose[n] = mix(own[n], pose[n], k)
            frames.append((at, rebasis(pose, LEGS, basis))); at += 1
        for i in range(N - 1, -1 - TAIL, -1):              # back the same way, then standing
            frames.append((at, frames[first + BEFORE + max(i, 0)][1])); at += 1
GO = frames
write('sair', GO)
print("NO PLUGIN: Go { walk: %.4f, run: %.4f } (fase do andar; a da corrida menos %.2f), cadencia %s" % (START['andar'], (START['correr'] - RUN_PHASE) % 1, RUN_PHASE, RATE))

# ---- the phone into the pocket
N2, BEFORE2, AFTER2, POCKET = 30, 8, 8, 15
typing, stroll = act('celular'), Pace('celular_andando')
T0, T1 = 31.0, 524.0                                    # from 526 on it puts the phone down by itself
STAND = [5.0, 12.0, 19.0, 26.0] + [T0 + k * (T1 - T0) / 24 for k in range(24)]
STROLL = 12


def typed(f):
    return basis_at(typing, max(f, 1.0) if f < T1 else f - T1 + T0)


# where the stroll with the phone is in walking's cycle: its strides, and its phase
legs = lambda p: [world_pos(p, n) - world_pos(p, P + 'Hips') for s in SIDES for n in (P + s + 'Leg', P + s + 'Foot')]
W = [legs(fk(walk.at(k / 62))) for k in range(62)]
S = [legs(fk(stroll.at(k / 24))) for k in range(24)]
cost = lambda a, b: sum((x - y).length for x, y in zip(a, b))
STRIDES, OFF = min(((n, c) for n in (1, 2, 3, 4) for c in range(62)),
                   key=lambda q: sum(cost(S[k], W[int(round((k / 24 * q[0]) * 62 + q[1])) % 62]) for k in range(24)))
OFF /= 62
print("NO PLUGIN: andando com o celular = %d passadas do andar, fase %.4f" % (STRIDES, OFF))
hand_idle = (MW.to_3x3() @ i0[P + 'RightHand'].to_3x3()).to_quaternion()
hips_idle = (MW.to_3x3() @ i0[P + 'Hips'].to_3x3()).to_quaternion()


def in_pocket(pose):
    """The wrist with the phone in the pocket on the right hip, following the hip."""
    return world_pos(pose, P + 'RightUpLeg') + Vector((-0.105, -0.045, 0.085))


frames, at = [], 1
for way in range(2):
    for piece in range(len(STAND) if way == 0 else STROLL):
        mixer = Blend(); start = None
        for i in range(-BEFORE2, N2 + AFTER2):
            t = i / (N2 - 1)
            if way == 0:
                a = typed(STAND[piece] + i)
                b = idle.at(max(i - (N2 - 1), 0) / idle.cycle)
            else:
                a = stroll.at(piece / STROLL + i / stroll.cycle)
                psi = piece / STROLL * STRIDES + OFF + i * (STRIDES / stroll.cycle if i < 0 else 1 / walk.cycle)
                b = walk.at(psi)
            if i <= 0 or i >= N2 - 1:
                frames.append((at, a if i <= 0 else b)); at += 1; continue
            arm_bones = set(RARM)
            def weight(n):
                if n in arm_bones or 'RightHand' in n:
                    return smooth((t - 0.30) / 0.70)
                if any(k in n for k in ('Leg', 'Foot', 'Toe', 'Hips')):
                    return smooth(t / 0.8)
                return smooth((t - 0.10) / 0.85)
            basis = mixer(a, b, weight)
            turn_x(basis, P + 'Neck', 5.0 * bump(t, 0.42, 0.3))      # a glance down at the pocket
            pose, pa, pb = fk(basis), fk(a), fk(b)
            own = {k: v.copy() for k, v in pose.items()}
            wrist = P + 'RightHand'
            A, B, O = in_pocket(pose), world_pos(pb, wrist), world_pos(pa, wrist)
            down = smooth(i / (POCKET - 2)); up = smooth((i - POCKET - 2) / (N2 - 1 - POCKET - 2))
            to = O.lerp(A, down) + Vector((-0.05, -0.03, 0.0)) * math.sin(math.pi * down) * (down < 1)
            to = to.lerp(B, up) + Vector((-0.02, -0.015, 0.035)) * math.sin(math.pi * up) * (0 < up < 1)
            to.z -= 0.035 * bump(i, POCKET, 4.0)                     # pushed in, and let go
            qa = (MW.to_3x3() @ pa[wrist].to_3x3()).to_quaternion(); qb = (MW.to_3x3() @ pb[wrist].to_3x3()).to_quaternion()
            hips = (MW.to_3x3() @ pose[P + 'Hips'].to_3x3()).to_quaternion()
            q = qa.slerp(hips @ hips_idle.inverted() @ hand_idle, smooth(i / (POCKET - 3))).slerp(qb, up)
            pole = Vector((-0.45, 1.0, -0.1))
            pose = ik_chain(pose, *RARM, to, q, pole)
            k = smooth(min(t, 1 - t) / 0.2)
            for n in RARM:
                pose[n] = mix(own[n], pose[n], k)
            names = list(RARM)
            if way == 0:                                             # the feet stay: only between the two standings' own places
                for s in SIDES:
                    f = P + s + 'Foot'; v = smooth(t / 0.8)
                    pose = ik_chain(pose, *LEG(s), world_pos(pa, f).lerp(world_pos(pb, f), v), foot_rot_w(pa, s).slerp(foot_rot_w(pb, s), v), knee(pa, s).lerp(knee(pb, s), v))
                    for n in LEG(s):
                        pose[n] = mix(own[n], pose[n], smooth(min(t, 1 - t) / 0.1))
                names += LEGS
            frames.append((at, rebasis(pose, names, basis))); at += 1
PUT = frames
B2 = BEFORE2 + N2 + AFTER2
IN, OUT = [], []
for k in range(len(PUT) // B2):
    block = [b for _, b in PUT[k * B2:(k + 1) * B2]]
    pocket = block[BEFORE2 + POCKET]
    IN += block[:BEFORE2 + POCKET + 1] + [pocket] * 4
    OUT += [pocket] * 3 + block[BEFORE2 + POCKET + 1:]
number = lambda bs: [(i + 1, b) for i, b in enumerate(bs)]
write('guardar_1', number(IN)); write('guardar_2', number(OUT))

# ---- how it came out: the biggest step of a joint from frame to frame, the planted foot's slide, the ends
def J(b):
    p = fk(b); return {n: world_pos(p, n) for n in p}
far = lambda a, b: 100 * max((a[n] - b[n]).length for n in a)
def biggest(fr):
    js = [J(b) for _, b in fr]; steps = [far(p, q) for p, q in zip(js, js[1:])]
    return max(steps), steps.index(max(steps))
own = {n: biggest([(0, g.at(k / g.cycle)) for k in range(int(g.cycle) + 1)])[0] for n, g in (('andar', walk), ('correr', run), ('cel', stroll))}
floor = min(foot_z(i0, s) for s in SIDES)
B = BEFORE + N + AFTER + N + TAIL
for k, name in enumerate(('andar', 'correr')):
    big = [biggest(GO[(p * 2 + k) * B:(p * 2 + k + 1) * B]) for p in range(0, WAYS, 4)]
    v = {'andar': 1.35, 'correr': 3.2}[name]; slide = 0
    for p in range(0, WAYS, 4):
        js = [J(b) for _, b in GO[(p * 2 + k) * B + BEFORE:(p * 2 + k) * B + BEFORE + N]]
        f = P + PLANT + 'Foot'; s = 0
        for i, (a, b) in enumerate(zip(js, js[1:])):
            c = RATE[name] + (1 - RATE[name]) * smooth((i + 0.5) / (N - 1))
            if max(a[f].z, b[f].z) < 0.19: s += abs((b[f].y - a[f].y) - v * c / 30)
        slide = max(slide, s)
    low = min(foot_z(fk(b), s) for _, b in GO[k * B:(k + 1) * B] for s in SIDES)
    print("SAIR %s: maior passo %.1f cm no quadro %d (o proprio passo: %.1f); pe preso escorrega %.1f cm; pe mais baixo %.1f (chao %.1f)" % (name, *max(big), own[name], slide * 100, low * 100, floor * 100))
B = BEFORE2 + N2 + AFTER2
for k, name in enumerate(('digitando->parado', 'andando->andar')):
    n0, n = (0, len(STAND)) if k == 0 else (len(STAND), STROLL)
    big = max(biggest(PUT[(n0 + p) * B:(n0 + p + 1) * B]) for p in range(0, n, 3))
    print("GUARDAR %s: maior passo %.1f cm no quadro %d (andar: %.1f, com o celular: %.1f)" % (name, *big, own['andar'], own['cel']))
print("QUADROS sair %d, guardar_1 %d, guardar_2 %d" % (len(GO), len(IN), len(OUT)))
# Walking again in the middle of stopping: the walk's frame nearest to each piece of the stop, every 3 frames of it.
W = [J(walk.at(k / 31)) for k in range(31)]
for p in range(32):
    row = []
    for t in range(0, 18, 3):
        s = J(basis_at(act('andar_parar'), 1 + p * 44 + 6 + t)); d = [sum((s[n] - w[n]).length for n in s) / len(s) + (s_ := max((s[n] - w[n]).length for n in s)) for w in W]
        row.append(d.index(min(d)))
    print("VOLTA    %s," % row)
for o in bpy.data.objects:
    if o.type == 'MESH':
        for m in o.modifiers:
            m.show_viewport = True
use(act('parado')); sc.frame_set(1)
bpy.ops.wm.save_mainfile()
