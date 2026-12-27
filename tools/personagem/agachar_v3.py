# MAXDEV MOD: agachar de verdade (2026-12-22). O dono, do v2: "tá muito esquisito, não tá nada natural": agachava como
# sapo (joelhos abertos, pés juntos, mãos penduradas no chão) e andava torto, uma mão esticada na frente.
#
#   agachado         um joelho no chão: o pé esquerdo fica onde está no parado, o direito vai para trás na ponta, o
#                    tronco quase reto, a mão esquerda no joelho, a direita na coxa
#   agachar          40 quadros: desce até o 20; do 21 ao 40, a descida de trás para a frente, exata (o plugin vira no
#                    meio: `Crouch`, "turned")
#   andar_agachado   o andar da própria pessoa, mais baixo e inclinado, passada mais curta (1,24 m/s): reto, os braços
#                    balançando, e no mesmo passo do andar em pé (quadro por quadro), para a passagem do passo_v3.py
#   agachado_andar   12 quadros do joelho ao andar agachado (o andar segue do 13)
#   agachado_parar   8 pedaços de 22 quadros (margens 6+12) do andar agachado ao joelho
#
#   blender -b <x_animada.blend> --python-exit-code 1 --python agachar_v3.py        (depois: engatar.py e passo_v3.py)
# As actions de antes ficam com _v2 na cena.
import os
exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'agachar_v2.py'), encoding='utf-8').read().split('# ---- the sources')[0])

X, Z = Vector((1, 0, 0)), Vector((0, 0, 1))


def turn_w(basis, n, axis, deg):
    """Turns bone n (and all under it) about its head, about a world axis. Pitch forward is +X (the model faces -Y)."""
    pose = fk(basis); p = world_pos(pose, n)
    R = Matrix.Translation(p) @ Matrix.Rotation(math.radians(deg), 4, axis) @ Matrix.Translation(-p)
    pose[n] = MWI @ R @ MW @ pose[n]
    loc, rot, _ = to_basis(pose, n).decompose()
    basis[n] = Matrix.Translation(loc) @ rot.to_matrix().to_4x4()


def lean(basis, deg, hips):
    """The torso forward by deg in all (hips: the hips' own part), the head kept nearly level, the arms hanging."""
    turn_w(basis, P + 'Hips', X, hips)
    for n in ('Spine', 'Spine1', 'Spine2'):
        turn_w(basis, P + n, X, (deg - hips) / 3)
    turn_w(basis, P + 'Neck', X, -0.35 * deg)
    turn_w(basis, P + 'Head', X, -0.45 * deg)


def side_of(pose, s):
    """Which way the knee points, off the hip-ankle line."""
    H, K, A = (world_pos(pose, n) for n in LEG(s))
    d = (A - H).normalized(); k = (K - H) - d * (K - H).dot(d)
    return k.normalized() if k.length > 0.01 else FWD.copy()


def keep(name):
    old = bpy.data.actions.get(name)
    if old and not bpy.data.actions.get(name + '_v2'):
        old.name = name + '_v2'; old.use_fake_user = True


for n in ('agachado', 'agachar', 'andar_agachado', 'agachado_andar', 'agachado_parar'):
    keep(n)
LEGS = [n for s in SIDES for n in LEG(s)]
idle = bpy.data.actions['parado']; walk = bpy.data.actions['andar']
I = basis_at(idle, idle.frame_range[0]); Ipose = fk(I)
foot_I = {s: world_pos(Ipose, P + s + 'Foot') for s in SIDES}
ball_I = {s: world_pos(Ipose, P + s + 'ToeBase') for s in SIDES}
rot_I = {s: foot_rot_w(Ipose, s) for s in SIDES}
S = world_pos(Ipose, P + 'Hips').z / 0.869              # sizes as a part of the tattooed man's

# ---- the pose: down on the right knee
HIPS_Z, BACK, HEEL_UP = 0.425 * S, 0.47 * S, 62.0
B = dict(I)
hip0 = world_pos(Ipose, P + 'Hips')
move_hips_world(B, Vector((0.0, 0.17 * S, HIPS_Z - hip0.z)))
turn_w(B, P + 'Hips', Z, -9.0)                          # the right hip a little back, the chest ahead again
turn_w(B, P + 'Spine1', Z, 7.0)
lean(B, 15.0, 5.0)
pose = fk(B)
Bfoot, Bfootrot, Bpole = {}, {}, {}
Bfoot['Left'], Bfootrot['Left'] = foot_I['Left'].copy(), rot_I['Left'].copy()
# the right foot on its toes: turned about its ball
ball = Vector((ball_I['Right'].x + 0.03 * S, ball_I["Right"].y + BACK, ball_I["Right"].z + 0.022 * S))
yaw = Quaternion(Z, math.radians(-4)); up = Quaternion(X, math.radians(HEEL_UP))
Bfootrot['Right'] = yaw @ up @ rot_I['Right']
Bfoot['Right'] = ball - (yaw @ up @ (ball_I['Right'] - foot_I['Right']))
Bpole['Left'] = Vector((0.16, -1, 0.1)); Bpole['Right'] = Vector((-0.10, -1, -1.3))
for s in SIDES:
    pose = ik_chain(pose, *LEG(s), Bfoot[s], Bfootrot[s], Bpole[s])
B = rebasis(pose, LEGS, B)
turn_w(B, P + 'RightToeBase', X, -HEEL_UP * 0.8)        # the toes bent, flat on the ground
pose = fk(B)
kL, kR = world_pos(pose, P + 'LeftLeg'), world_pos(pose, P + 'RightLeg')
hR = world_pos(pose, P + 'RightUpLeg')
hands = {'Left': kL + Vector((0.03, 0.075, 0.085)) * S,
         'Right': hR.lerp(kR, 0.42) + Vector((-0.045, -0.11, 0.05)) * S}
for s in SIDES:
    pose = ik_chain(pose, *ARM(s), hands[s], None, Vector(((1 if s == 'Left' else -1) * 0.6, 0.8, -0.1)))
B = rebasis(pose, [n for s in SIDES for n in ARM(s)[:2]], B)
for s in SIDES:                                         # the hands lying on the leg: pointing forward and down
    pose = fk(B); h = P + s + 'Hand'
    now = (world_pos(pose, h, tail=True) - world_pos(pose, h)).normalized()
    want = (Vector((-0.10, -1, -0.62)) if s == 'Left' else Vector((0.22, -0.75, -0.75))).normalized()
    q = now.rotation_difference(want); axis, ang = q.to_axis_angle()
    turn_w(B, h, axis, min(math.degrees(ang), 60.0))
Bpose = fk(B)
Bpole = {s: side_of(Bpose, s) for s in SIDES}
print("AGACHADO quadril %.2f cabeca %s joelhos E %.2f D %.2f" % (world_pos(Bpose, P + 'Hips').z,
      tuple(round(v, 2) for v in world_pos(Bpose, P + 'Head')), world_pos(Bpose, P + 'LeftLeg').z, world_pos(Bpose, P + 'RightLeg').z))

# ---- agachar: the right foot steps back first, the hips come down over it, the arms arrive last; then backwards
DELAY = {'Hips': 0.06, 'Spine': 0.06, 'Spine1': 0.08, 'Spine2': 0.10, 'Neck': 0.12, 'Head': 0.14, 'HeadTop_End': 0.14,
         'Shoulder': 0.12, 'Arm': 0.16, 'ForeArm': 0.18, 'Hand': 0.24}


def part(n):
    s = n[len(P):]
    if 'Leg' in s or 'Foot' in s or 'Toe' in s:
        return 0.0
    for k in ('HeadTop_End', 'Spine2', 'Spine1', 'Spine', 'Neck', 'Head', 'Shoulder', 'ForeArm', 'Hand', 'Arm', 'Hips'):
        if k in s:
            return DELAY[k]
    return 0.24


ease = lambda x: 0.0 if x <= 0 else 1.0 if x >= 1 else x * x * (3 - 2 * x)
Ipole = {s: (side_of(Ipose, s) * 0.3 + FWD) for s in SIDES}
down = {}
for f in range(1, 21):
    t = (f - 1) / 19
    if f in (1, 20):
        down[f] = dict(I if f == 1 else B); continue
    basis = {b.name: mix(I[b.name], B[b.name], ease((t - part(b.name)) / (1 - part(b.name)))) for b in bones}
    dip = 7.0 * bump(t, 0.45, 0.45)                     # the chest over the feet as the weight goes down
    for n in ('Spine', 'Spine1'):
        turn_w(basis, P + n, X, dip / 2)
    turn_w(basis, P + 'Neck', X, -dip * 0.6)
    pose = fk(basis)
    st = ease(t / 0.62)                                  # the step back: done before the knee is down
    lift = 0.05 * S * math.sin(math.pi * st)
    heel = ease(t / 0.75)
    rot = {'Left': rot_I['Left'], 'Right': rot_I['Right'].slerp(Bfootrot['Right'], heel)}
    b_now = ball_I['Right'].lerp(ball, st) + Vector((0, 0, lift))
    at = {'Left': foot_I['Left'], 'Right': b_now - (rot['Right'] @ (rot_I['Right'].inverted() @ (ball_I['Right'] - foot_I['Right'])))}
    for s in SIDES:
        pose = ik_chain(pose, *LEG(s), at[s], rot[s], Ipole[s].lerp(Bpole[s], ease(t)))
    down[f] = rebasis(pose, LEGS, basis)
write('agachar', [(f, down[f]) for f in range(1, 21)] + [(41 - f, down[f]) for f in range(20, 0, -1)])
write('agachado', [(1, B), (2, B)])

# ---- the crouched walk: the person's own walk, lower, leaning, with a shorter stride
c0, c1 = int(walk.frame_range[0]), int(walk.frame_range[1])
STRIDE, LOWER, LEAN = 0.83, 0.185 * S, 24.0
W = [basis_at(walk, f) for f in range(c0, c1 + 1)]
mid = sum(world_pos(fk(w), P + 'Hips').y for w in W) / len(W)
frames = []
for i, wb in enumerate(W):
    basis = dict(wb); wpose = fk(wb)
    move_hips_world(basis, Vector((0, 0.07 * S, -LOWER)))
    lean(basis, LEAN, 9.0)
    for s in SIDES:
        turn_w(basis, P + s + 'Arm', X, -LEAN * 0.55)      # hanging again, not carried back by the lean
        turn_w(basis, P + s + 'Arm', Vector((0, 1, 0)), -5.0 if s == 'Left' else 5.0)
        turn_w(basis, P + s + 'ForeArm', X, -26.0)        # the elbows bent
    pose = fk(basis)
    for s in SIDES:
        a = world_pos(wpose, P + s + 'Foot')
        tgt = Vector((a.x * 1.25, mid + (a.y - mid) * STRIDE, a.z))
        pose = ik_chain(pose, *LEG(s), tgt, foot_rot_w(wpose, s), FWD + Vector((0.14 if s == 'Left' else -0.14, 0, 0)))
    frames.append((c0 + i, rebasis(pose, LEGS, basis)))
frames[-1] = (frames[-1][0], frames[0][1])
cwalk = write('andar_agachado', frames)
CW = {f: b for f, b in frames}

# ---- agachado_andar: the left foot steps out as the hips rise, the right pushes off its toes
N_START = 12
end = CW[c0 + N_START - 1]; endpose = fk(end)
E = {s: (world_pos(endpose, P + s + 'Foot'), foot_rot_w(endpose, s), side_of(endpose, s)) for s in SIDES}
frames = []
for i in range(N_START):
    t = i / (N_START - 1)
    if i in (0, N_START - 1):
        frames.append((i + 1, dict(B if i == 0 else end))); continue
    wb = CW[c0 + i]
    basis = {n: mix(B[n], wb[n], ease(t)) for n in B}
    pose = fk(basis)
    for s in SIDES:
        st = ease(t / 0.9)
        p = Bfoot[s].lerp(E[s][0], st) + (Vector((0, 0, 0.07 * S * math.sin(math.pi * st))) if s == 'Left' else Vector((0, 0, 0)))
        pose = ik_chain(pose, *LEG(s), p, Bfootrot[s].slerp(E[s][1], st), Bpole[s].lerp(E[s][2], ease(t)))
    frames.append((i + 1, rebasis(pose, LEGS, basis)))
write('agachado_andar', frames)

# ---- agachado_parar: the foot in the air goes to its place first, then the other, the hips coming down on them
N_SETTLE, BEFORE, AFTER = 22, 6, 12
BLOCK = BEFORE + N_SETTLE + AFTER
cyc = c1 - c0
frames = []
low = lambda pose, s: world_pos(pose, P + s + 'Foot').z
for piece in range(PIECES):
    ph0 = c0 + piece * cyc / PIECES
    sp = fk(basis_at(cwalk, ph0)); ahead = fk(basis_at(cwalk, c0 + (ph0 - c0 + 4) % cyc))
    planted = min(SIDES, key=lambda s: low(sp, s) + low(ahead, s))
    P0 = {s: (world_pos(sp, P + s + 'Foot'), foot_rot_w(sp, s), side_of(sp, s)) for s in SIDES}
    neg = None
    for i in range(N_SETTLE):
        t = i / (N_SETTLE - 1); f = 1 + piece * BLOCK + BEFORE + i
        if i == N_SETTLE - 1:
            frames += [(f + h, dict(B)) for h in range(AFTER + 1)]; continue
        u = min(t / 0.35, 1.0)
        wb = basis_at(cwalk, c0 + (ph0 - c0 + 3.0 * (1 - (1 - u) ** 2)) % cyc)
        if neg is None:
            neg = {b.name: wb[b.name].to_quaternion().dot(B[b.name].to_quaternion()) < 0 for b in bones}
        basis = {}
        for b in bones:
            n = b.name; d = part(n)
            basis[n] = mix_sign(wb[n], B[n], smooth((t - d) / (0.96 - d)), neg[n])
        pose = fk(basis)
        if i > 0:
            for s in SIDES:
                a, b = (0.0, 0.52) if s != planted else (0.44, 0.90)
                st = ease((t - a) / (b - a)); q0, r0, k0 = P0[s]
                far = (Vector((q0.x, q0.y)) - Vector((Bfoot[s].x, Bfoot[s].y))).length
                p = q0.lerp(Bfoot[s], st) + Vector((0, 0, min(0.10, 0.03 + 0.2 * far) * S * math.sin(math.pi * st)))
                pose = ik_chain(pose, *LEG(s), p, r0.slerp(Bfootrot[s], st), k0.lerp(Bpole[s], smooth(t)))
        out = rebasis(pose, LEGS, basis) if i > 0 else basis
        if i == 0:
            frames += [(f - BEFORE + h, out) for h in range(BEFORE)]
        frames.append((f, out))
write('agachado_parar', frames)
print("NO PLUGIN: start frame(%d), piece frame(%d), pieces 8, margens %d+%d" % (N_START, N_SETTLE, BEFORE, AFTER))
use(bpy.data.actions['parado']); sc.frame_set(1)
bpy.ops.wm.save_mainfile()
