# MAXDEV MOD: agachar natural (padrão de animação v1.1, Tatuado, 2026-12-11). O dono: "horrível, toda bugada".
# Medido antes: ao descer, os pés davam um passo para trás e para o lado (15 cm por quadro), os braços abriam como
# macaco, e no fundo ficava curvado com as mãos no chão; o andar agachado tinha o dedo do pé virando num quadro.
#
# Refaz, para que tudo case:
#   agachado         a pose no fundo: os pés onde estão no parado (sem passo), quadril baixo e para trás,
#                    calcanhar levemente erguido, tronco menos curvado, olhando para a frente, antebraços nos joelhos
#   agachar          40 quadros: desce até o 20 (quadril e pernas na frente, tronco, cabeça e braços depois) e sobe
#                    até o 40 (inclina para a frente, empurra com as pernas, os braços saem dos joelhos por último);
#                    1º e último quadros = quadro 1 do parado; pés presos no chão o tempo todo
#   andar_agachado   o mesmo andar, com o quadril 6 cm mais baixo e o tronco/cabeça na postura do agachado (pés nos
#                    mesmos lugares: a velocidade dos pés não muda), e o dedo do pé sem o quadro virado
#   agachado_andar   10 quadros do agachado para o andar agachado (já no passo)
#   agachado_parar   8 pedaços de 16 quadros do andar agachado para o agachado (pé apoiado preso, o outro dá o passo)
# Depois rode engatar.py (ele faz o `engatar` a partir do agachar novo).
#
#   blender -b <x_animada.blend> --python agachar_v2.py
# Guarda as actions antigas com o sufixo _v1 e salva a cena. Blender 3.6 e 4.x/5.x.
import bpy, sys, math
from mathutils import Matrix, Vector, Quaternion
PIECES = 8
LOOK = dict(walk=4.0, run=3.0, cwalk=4.0)
arm = [o for o in bpy.data.objects if o.type == 'ARMATURE'][0]
sc = bpy.context.scene
MW = arm.matrix_world.copy(); MWI = MW.inverted()
PB = arm.pose.bones
P = 'mixamorig:'
bones = list(arm.data.bones)                       # parents always before children
rest = {b.name: b.matrix_local.copy() for b in bones}
parent = {b.name: (b.parent.name if b.parent else None) for b in bones}
if not arm.animation_data:
    arm.animation_data_create()


def use(action):
    arm.animation_data.action = action
    slots = getattr(action, 'slots', None)
    if slots and len(slots) and hasattr(arm.animation_data, 'action_slot'):
        try:
            arm.animation_data.action_slot = slots[0]
        except Exception:
            pass


def basis_at(action, frame):
    # The bones the action has no keys for (the hands, the end bones, in the walk, the run and standing) at rest, as
    # the game shows them (their .pia has no channel for them), not left as the last action evaluated had them: that
    # left the right hand turned 21° in every way into standing and in the crouch (medir_parar.py, 2026-12-11).
    for pb in PB:
        pb.matrix_basis = Matrix.Identity(4)
    use(action)
    f = math.floor(frame)
    sc.frame_set(f, subframe=frame - f)
    return {b.name: PB[b.name].matrix_basis.copy() for b in bones}


def fk(basis):
    pose = {}
    for b in bones:
        n = b.name; p = parent[n]
        local = rest[n] if p is None else pose[p] @ rest[p].inverted() @ rest[n]
        pose[n] = local @ basis[n]
    return pose


def to_basis(pose, n):
    p = parent[n]
    local = rest[n] if p is None else pose[p] @ rest[p].inverted() @ rest[n]
    return local.inverted() @ pose[n]


def split(m):
    loc, rot, _ = m.decompose()
    return loc, rot


def mix(ma, mb, w):
    la, ra = split(ma); lb, rb = split(mb)
    if ra.dot(rb) < 0:
        rb.negate()
    return Matrix.Translation(la.lerp(lb, w)) @ ra.slerp(rb, w).to_matrix().to_4x4()


smooth = lambda x: 0.0 if x <= 0 else 1.0 if x >= 1 else x * x * x * (x * (6 * x - 15) + 10)   # smootherstep
bump = lambda t, c, w: max(0.0, math.cos(min(1.0, abs(t - c) / w) * math.pi / 2)) ** 2


# overlap: when each part starts settling (fraction of the piece); legs/hips first, extremities last
def delay(n):
    s = n[len(P):] if n.startswith(P) else n
    if s in ('Hips',) or 'Leg' in s or 'Foot' in s or 'Toe' in s:
        return 0.0
    for key, d in (('Spine2', 0.10), ('Spine1', 0.07), ('Spine', 0.04), ('Neck', 0.14), ('HeadTop', 0.18), ('Head', 0.18),
                   ('Shoulder', 0.12), ('ForeArm', 0.22), ('Arm', 0.16), ('Hand', 0.26)):
        if key in s:
            return d
    return 0.1


def world_pos(pose, n, tail=False):
    b = arm.data.bones[n]
    v = Vector((0, b.length, 0)) if tail else Vector((0, 0, 0))
    return MW @ (pose[n] @ v)


def ik_leg(pose, side, target_w, foot_rot_w, pole_ref=None):
    """Two-bone IK in world space: thigh and shin turned so the ankle reaches target_w (knee kept in the FK plane);
    the foot set to the world rotation foot_rot_w. Returns the pose, changed in place."""
    up, lo, ft = P + side + 'UpLeg', P + side + 'Leg', P + side + 'Foot'
    H = world_pos(pose, up); K0 = world_pos(pose, lo); A0 = world_pos(pose, ft)
    a = (K0 - H).length; b = (A0 - K0).length
    d_vec = target_w - H; d = max(d_vec.length, abs(a - b) + 1e-4)
    L = a + b; soft = 0.04 * L; da = L - soft           # soft IK: no snap of the knee at full stretch
    if d > da:
        d = da + soft * (1 - math.exp(-(d - da) / soft))
    dirv = d_vec.normalized()
    # the knee's side: forward of the body (the model faces -Y), leaning toward where FK had it: stable when straight
    pole = pole_ref.copy() if pole_ref is not None else (K0 - H) + Vector((0, -0.25, 0))
    pole = pole - dirv * pole.dot(dirv)
    if pole.length < 1e-6:
        pole = Vector((0, -1, 0)) - dirv * dirv.y * -1
    pole.normalize()
    x = (a * a - b * b + d * d) / (2 * d); h = math.sqrt(max(a * a - x * x, 0.0))
    K = H + dirv * x + pole * h
    T = H + dirv * d

    def turn(m_arm, pivot_w, frm, to):
        q = frm.normalized().rotation_difference(to.normalized())
        R = Matrix.Translation(pivot_w) @ q.to_matrix().to_4x4() @ Matrix.Translation(-pivot_w)
        return MWI @ R @ MW @ m_arm

    pose[up] = turn(pose[up], H, K0 - H, K - H)
    # the shin moved with its parent: recompute its world points
    shin = pose[up] @ rest[up].inverted() @ rest[lo] @ (fk_cache_basis[lo])
    pose[lo] = shin
    K1 = world_pos(pose, lo); A1 = world_pos(pose, lo, tail=True)
    pose[lo] = turn(pose[lo], K1, A1 - K1, T - K1)
    # the foot: at the ankle, with the wanted world rotation
    loc_arm = MWI @ T
    rot_arm = (MWI.to_3x3() @ foot_rot_w.to_matrix()).to_quaternion()
    scale = pose[ft].to_scale()
    pose[ft] = Matrix.Translation(loc_arm) @ rot_arm.to_matrix().to_4x4() @ Matrix.Diagonal(scale.to_4d())
    return pose


def foot_rot_w(pose, side):
    return (MW.to_3x3() @ pose[P + side + 'Foot'].to_3x3()).to_quaternion()


def foot_z(pose, side):
    return min(world_pos(pose, P + side + 'Foot').z, world_pos(pose, P + side + 'ToeBase').z)


fk_cache_basis = {}


def mix_sign(ma, mb, w, neg):
    la, ra = split(ma); lb, rb = split(mb)
    if neg:
        rb.negate()
    return Matrix.Translation(la.lerp(lb, w)) @ ra.slerp(rb, w).to_matrix().to_4x4()


def keep_old(name):
    old = bpy.data.actions.get(name)
    if old and not bpy.data.actions.get(name + '_v1'):
        old.name = name + '_v1'; old.use_fake_user = True
        return bpy.data.actions[name + '_v1']
    return bpy.data.actions.get(name + '_v1') or old


def write(name, frames):
    old = bpy.data.actions.get(name)
    if old:
        bpy.data.actions.remove(old)
    act = bpy.data.actions.new(name); act.use_fake_user = True
    use(act)
    for f, basis in frames:
        for b in bones:
            pb = PB[b.name]; loc, rot, _ = basis[b.name].decompose()
            pb.location = loc; pb.rotation_quaternion = rot
            pb.keyframe_insert('location', frame=f, group=b.name)
            pb.keyframe_insert('rotation_quaternion', frame=f, group=b.name)
    print("FEITO %s: %d quadros" % (name, len(frames)))
    return act


def rot_local(basis, n, axis, deg):
    basis[n] = basis[n] @ Quaternion(axis, math.radians(deg)).to_matrix().to_4x4()


def move_hips_world(basis, dw):
    n = P + 'Hips'
    loc, rot, _ = basis[n].decompose()
    dl = (MW.to_3x3() @ rest[n].to_3x3()).inverted() @ dw
    basis[n] = Matrix.Translation(loc + dl) @ rot.to_matrix().to_4x4()


def ik_chain(pose, up, lo, end, target_w, end_rot_w, pole_w):
    """Two-bone IK in world space (as ik_leg), any chain: up-lo reach target_w with the end at it."""
    H = world_pos(pose, up); K0 = world_pos(pose, lo); A0 = world_pos(pose, end)
    a = (K0 - H).length; b = (A0 - K0).length
    d_vec = target_w - H; d = max(d_vec.length, abs(a - b) + 1e-4)
    L = a + b; soft = 0.04 * L; da = L - soft
    if d > da:
        d = da + soft * (1 - math.exp(-(d - da) / soft))
    dirv = d_vec.normalized()
    pole = pole_w - dirv * pole_w.dot(dirv)
    pole.normalize()
    x = (a * a - b * b + d * d) / (2 * d); h = math.sqrt(max(a * a - x * x, 0.0))
    K = H + dirv * x + pole * h; T = H + dirv * d

    def turn(m, pivot, frm, to):
        q = frm.normalized().rotation_difference(to.normalized())
        R = Matrix.Translation(pivot) @ q.to_matrix().to_4x4() @ Matrix.Translation(-pivot)
        return MWI @ R @ MW @ m
    basis_lo = to_basis(pose, lo)
    pose[up] = turn(pose[up], H, K0 - H, K - H)
    pose[lo] = pose[up] @ rest[up].inverted() @ rest[lo] @ basis_lo
    K1 = world_pos(pose, lo); A1 = world_pos(pose, lo, tail=True)
    pose[lo] = turn(pose[lo], K1, A1 - K1, T - K1)
    rot = end_rot_w if end_rot_w is not None else (MW.to_3x3() @ pose[end].to_3x3()).to_quaternion()
    rot_arm = (MWI.to_3x3() @ rot.to_matrix()).to_quaternion()
    pose[end] = Matrix.Translation(MWI @ T) @ rot_arm.to_matrix().to_4x4() @ Matrix.Diagonal(pose[end].to_scale().to_4d())
    return pose


def rebasis(pose, names, basis):
    out = dict(basis)
    for n in names:
        out[n] = to_basis(pose, n)
    return out


LEG = lambda s: (P + s + 'UpLeg', P + s + 'Leg', P + s + 'Foot')
ARM = lambda s: (P + s + 'Arm', P + s + 'ForeArm', P + s + 'Hand')
FWD = Vector((0, -1, 0))
SIDES = ('Left', 'Right')

# ---- the sources (the old ones kept as _v1)
idle = bpy.data.actions['parado']
old_crouch = keep_old('agachar'); keep_old('agachado'); keep_old('agachado_andar'); keep_old('agachado_parar')
old_cwalk = keep_old('andar_agachado')
I = basis_at(idle, idle.frame_range[0]); Ipose = fk(I)
foot_I = {s: world_pos(Ipose, P + s + 'Foot') for s in SIDES}
footrot_I = {s: foot_rot_w(Ipose, s) for s in SIDES}

# ---- the crouched walk: the one-frame flips out, then lower and in the crouch's posture
c0, c1 = int(old_cwalk.frame_range[0]), int(old_cwalk.frame_range[1])
W = [basis_at(old_cwalk, f) for f in range(c0, c1 + 1)]
for i in range(1, len(W) - 1):
    for b in bones:
        n = b.name
        qa, qb, qc = (W[i - 1][n].to_quaternion(), W[i][n].to_quaternion(), W[i + 1][n].to_quaternion())
        ang = lambda p, q: math.degrees(2 * math.acos(min(1, abs(p.dot(q)))))
        if ang(qa, qb) > 25 and ang(qb, qc) > 25 and ang(qa, qc) < 25:      # a flip for one frame
            W[i][n] = mix(W[i - 1][n], W[i + 1][n], 0.5)
            print("ANDAR_AGACHADO: quadro %d, %s virado: corrigido" % (c0 + i, n.split(':')[1]))

# ---- the crouch pose (agachado): the old bottom, the feet back where standing has them, a better posture
OUT = {'Left': 1.0, 'Right': -1.0}           # +x is the left side (the model faces -Y)
SPINE_UP = float(dict(a.split('=') for a in sys.argv if a.startswith('spine=')).get('spine', '-7')) if any(a.startswith('spine=') for a in sys.argv) else -7.0
B = basis_at(old_crouch, 20); B0pose = fk(B)
foot_B0 = {s: world_pos(B0pose, P + s + 'Foot') for s in SIDES}
footrot_B0 = {s: foot_rot_w(B0pose, s) for s in SIDES}
cI = (foot_I['Left'] + foot_I['Right']) / 2; cB = (foot_B0['Left'] + foot_B0['Right']) / 2
move_hips_world(B, Vector((cI.x - cB.x, cI.y - cB.y, 0.0)))
for n, share in ((P + 'Spine', 0.4), (P + 'Spine1', 0.35), (P + 'Spine2', 0.25)):
    rot_local(B, n, (1, 0, 0), SPINE_UP * share * 3)          # less hunched
rot_local(B, P + 'Neck', (1, 0, 0), -SPINE_UP * 0.8)             # the head up again: looking ahead
rot_local(B, P + 'Head', (1, 0, 0), -SPINE_UP * 1.2)
Bpose = fk(B)
for s in SIDES:                                               # the feet where they stand, heels a little up
    tgt = Vector((foot_I[s].x, foot_I[s].y, foot_B0[s].z))
    Bpose = ik_chain(Bpose, *LEG(s), tgt, footrot_B0[s], FWD + Vector((OUT[s] * 1.1, 0, 0)))
B = rebasis(Bpose, [n for s in SIDES for n in LEG(s)], B)
Bpose = fk(B)
knee = {s: world_pos(Bpose, P + s + 'Leg') for s in SIDES}
for s in SIDES:                                               # the forearms resting on the knees
    tgt = knee[s] + Vector((OUT[s] * 0.01, -0.09, 0.09))
    Bpose = ik_chain(Bpose, *ARM(s), tgt, None, Vector((OUT[s] * 1.0, 0.4, -0.3)))
B = rebasis(Bpose, [n for s in SIDES for n in ARM(s)[:2]], B)
for s in SIDES:                                               # the hands hanging relaxed over the knees
    rot_local(B, P + s + 'Hand', (1, 0, 0), 25)
Bpose = fk(B)
print("AGACHADO: quadril a %.2f m, pés no lugar do parado" % world_pos(Bpose, P + 'Hips').z)

# ---- agachar: down by frame 20 (the pose held there by the plugin), up by 40; feet held on the floor throughout
DOWN_D = {'Hips': 0.0, 'Spine': 0.05, 'Spine1': 0.08, 'Spine2': 0.11, 'Neck': 0.16, 'Head': 0.2, 'HeadTop_End': 0.2,
          'Shoulder': 0.12, 'Arm': 0.16, 'ForeArm': 0.22, 'Hand': 0.28}
UP_D = {'Hips': 0.0, 'Spine': 0.12, 'Spine1': 0.16, 'Spine2': 0.2, 'Neck': 0.24, 'Head': 0.28, 'HeadTop_End': 0.28,
        'Shoulder': 0.2, 'Arm': 0.24, 'ForeArm': 0.3, 'Hand': 0.34}


def part_delay(n, table):
    s = n[len(P):]
    if 'Leg' in s or 'Foot' in s or 'Toe' in s:
        return 0.0
    for k in ('HeadTop_End', 'Spine2', 'Spine1', 'Spine', 'Neck', 'Head', 'Shoulder', 'ForeArm', 'Hand', 'Arm', 'Hips'):
        if k in s:
            return table[k]
    return table['Hand'] if ('Thumb' in s or 'Index' in s or 'Middle' in s or 'Ring' in s or 'Pinky' in s) else 0.1


def ground_feet(basis, t_feet, rot_w_of):
    """FK of basis with the feet held at their standing places (heels rising with t_feet toward the crouch's)."""
    pose = fk(basis)
    for s in SIDES:
        tgt = foot_I[s].lerp(Vector((foot_I[s].x, foot_I[s].y, Bfoot[s].z)), t_feet)
        pose = ik_chain(pose, *LEG(s), tgt, rot_w_of(s), FWD + Vector((OUT[s] * 1.1, 0, 0)))
    return rebasis(pose, [n for s in SIDES for n in LEG(s)], basis)


Bfoot = {s: world_pos(Bpose, P + s + 'Foot') for s in SIDES}
Bfootrot = {s: foot_rot_w(Bpose, s) for s in SIDES}
frames = []
for f in range(1, 41):
    if f == 1 or f == 40:
        frames.append((f, dict(I))); continue
    if f == 20:
        frames.append((f, dict(B))); continue
    down = f < 20
    t = (f - 1) / 19 if down else (f - 20) / 20
    a, b, table = (I, B, DOWN_D) if down else (B, I, UP_D)
    basis = {}
    for bn in bones:
        n = bn.name; d = part_delay(n, table)
        basis[n] = mix(a[n], b[n], smooth((t - d) / (1 - d)))
    if not down:                       # standing up: the chest goes forward over the feet first, then up
        lean = 9.0 * bump(t, 0.28, 0.28)
        for n, share in ((P + 'Spine', 0.4), (P + 'Spine1', 0.35), (P + 'Spine2', 0.25)):
            rot_local(basis, n, (1, 0, 0), lean * share)
    heel = smooth(t / 0.8) if down else 1 - smooth(t / 0.6)
    basis = ground_feet(basis, heel, lambda s: footrot_I[s].slerp(Bfootrot[s], heel))
    frames.append((f, basis))
write('agachar', frames)
write('agachado', [(1, B), (2, B)])

# ---- the crouched walk, lower and in the crouch's posture (its feet where they were: the same pace)
CW_DROP = 0.06
Bspine = {n: B[n] for n in (P + 'Spine', P + 'Spine1', P + 'Spine2', P + 'Neck', P + 'Head')}
walk_frames = []
for i, wb in enumerate(W):
    basis = dict(wb)
    wpose = fk(wb)
    feet = {s: (world_pos(wpose, P + s + 'Foot'), foot_rot_w(wpose, s)) for s in SIDES}
    move_hips_world(basis, Vector((0, 0, -CW_DROP)))
    for n, sb in Bspine.items():        # the torso and head halfway to the crouch's
        basis[n] = mix(wb[n], sb, 0.5)
    pose = fk(basis)
    for s in SIDES:
        pose = ik_chain(pose, *LEG(s), feet[s][0], feet[s][1], FWD + Vector((OUT[s] * 0.4, 0, 0)))
    basis = rebasis(pose, [n for s in SIDES for n in LEG(s)], basis)
    walk_frames.append((c0 + i, basis))
walk_frames[-1] = (walk_frames[-1][0], walk_frames[0][1])      # the loop closes exactly
cwalk = write('andar_agachado', walk_frames)
CW = {f: b for f, b in walk_frames}

# ---- agachado_andar: from the crouch into walking crouched, 10 frames, ending at the walk's frame 10 (the plugin
# goes on from 11); the foot that is forward in the walk steps (lifted), the other stays and goes back with the ground
N_START = 10
end = CW[c0 + N_START - 1]; endpose = fk(end)
efoot = {s: (world_pos(endpose, P + s + 'Foot'), foot_rot_w(endpose, s)) for s in SIDES}
stepper = min(SIDES, key=lambda s: efoot[s][0].y)              # the more forward (-Y) one steps
frames = []
for i in range(N_START):
    t = i / (N_START - 1)
    wb = CW[c0 + i]
    basis = {n: mix(B[n], wb[n], smooth(t)) for n in B}
    if i == 0:
        frames.append((1, dict(B))); continue
    if i == N_START - 1:
        frames.append((N_START, dict(wb))); continue
    pose = fk(basis)
    for s in SIDES:
        st = smooth(t)
        p = Bfoot[s].lerp(efoot[s][0], st)
        if s == stepper:
            p = p + Vector((0, 0, 0.07 * math.sin(math.pi * t)))
        pose = ik_chain(pose, *LEG(s), p, Bfootrot[s].slerp(efoot[s][1], st), FWD + Vector((OUT[s] * 0.8, 0, 0)))
    frames.append((i + 1, rebasis(pose, [n for s in SIDES for n in LEG(s)], basis)))
write('agachado_andar', frames)

# ---- agachado_parar: walking crouched into the crouch, 8 pieces of N_SETTLE frames (one per eighth of the walk's
# cycle, as the plugin picks), the planted foot held, the other stepping to its place, the body braking and settling
N_SETTLE = 16
# Margens de cada pedaço (2026-12-11), como em transicao_parar_v2.py: o 1º quadro antes, o agachado depois; o plugin
# pula as duas (WT_CROUCH_WALKING: lead 6/30, tail 12/30).
MARGEM_ANTES, MARGEM_DEPOIS = 6, 12
CS_BLOCK = MARGEM_ANTES + N_SETTLE + MARGEM_DEPOIS
cyc = c1 - c0
frames = []
for piece in range(PIECES):
    ph0 = c0 + piece * cyc / PIECES
    sp = fk(basis_at(cwalk, ph0)); ahead = fk(basis_at(cwalk, c0 + (ph0 - c0 + 4) % cyc))
    heel = lambda pose, s: world_pos(pose, P + s + 'Foot').z
    planted = min(SIDES, key=lambda s: heel(sp, s) + heel(ahead, s)); swing = [s for s in SIDES if s != planted][0]
    pin0 = world_pos(sp, P + planted + 'Foot'); sw0 = world_pos(sp, P + swing + 'Foot')
    ball0 = world_pos(sp, P + planted + 'ToeBase')
    prot0 = foot_rot_w(sp, planted); srot0 = foot_rot_w(sp, swing)
    # Far from its place in the crouch where it ends up turned about its ball (heel up), not where it is now: by
    # where it is now, 13 cm off looked near, and the foot slid there on its toes (medir_parar.py, 2026-12-11).
    end_at = ball0 - (Bfootrot[planted] @ (prot0.inverted() @ (ball0 - pin0)))
    far = (Vector((end_at.x, end_at.y)) - Vector((Bfoot[planted].x, Bfoot[planted].y))).length > 0.02
    for i in range(N_SETTLE):
        t = i / (N_SETTLE - 1); f = 1 + piece * CS_BLOCK + MARGEM_ANTES + i
        if i == N_SETTLE - 1:
            frames.append((f, dict(B)))
            for h in range(MARGEM_DEPOIS):                     # the margin after: the crouch itself
                frames.append((f + 1 + h, dict(B)))
            continue
        u = min(t / 0.35, 1.0)
        ph = c0 + (ph0 - c0 + 3.0 * (1 - (1 - u) ** 2)) % cyc
        wb = basis_at(cwalk, ph)
        if i == 0:     # one way round for each bone for the whole piece (a sign flip midway would spin it)
            neg = {bn.name: wb[bn.name].to_quaternion().dot(B[bn.name].to_quaternion()) < 0 for bn in bones}
        basis = {}
        for bn in bones:
            n = bn.name; d = part_delay(n, DOWN_D)
            basis[n] = mix_sign(wb[n], B[n], smooth((t - d) / (0.92 - d)), neg[n])
        pose = fk(basis); fkpose = {k: v.copy() for k, v in pose.items()}
        # the planted foot
        if far:
            s2 = smooth((t - 0.45) / 0.37)
            xy = pin0.lerp(Bfoot[planted], smooth((s2 - 0.15) / 0.7))
            z = pin0.z * (1 - s2) + Bfoot[planted].z * s2 + 0.035 * math.sin(math.pi * s2) * (0 < s2 < 1)
        else:
            s2 = smooth((t - 0.5) / 0.4); xy = pin0.lerp(Bfoot[planted], s2); z = pin0.z + (Bfoot[planted].z - pin0.z) * s2
        # the planted foot turns heel-up about its ball (the ball stays on the floor) until it moves
        rp = prot0.slerp(Bfootrot[planted], smooth(t / 0.4))
        ball_off = prot0.inverted() @ (ball0 - pin0)
        pivoted = ball0 - (rp @ ball_off)
        lift = s2 if far else smooth((t - 0.5) / 0.4)
        if far:
            # the small step of the planted foot from where it is (heel up about its ball), not from where it was
            # flat: from there the ankle jumped 16 cm in a frame, twice (medir_parar.py, 2026-12-11)
            m = smooth((s2 - 0.15) / 0.7)
            tp = pivoted.lerp(Bfoot[planted], m) + Vector((0, 0, 0.07 * math.sin(math.pi * s2) if 0 < s2 < 1 else 0.0))   # the toes clear
        else:
            tp = pivoted.lerp(Vector((xy.x, xy.y, z)), lift) if lift < 1 else Vector((xy.x, xy.y, z))
        # the stepping foot
        s1 = smooth(t / 0.5)
        dist = (Vector((sw0.x, sw0.y)) - Vector((Bfoot[swing].x, Bfoot[swing].y))).length
        xy = sw0.lerp(Bfoot[swing], smooth((s1 - 0.15) / 0.7))
        z = sw0.z + (Bfoot[swing].z - sw0.z) * s1 + (max(0.08, min(0.14, 0.05 + 0.18 * dist)) * math.sin(math.pi * s1) if 0 < s1 < 1 else 0)
        ts = Vector((xy.x, xy.y, z)); rs = srot0.slerp(Bfootrot[swing], smooth(s1 / 0.6))
        knees = 0.4 + 0.7 * smooth(t)
        for s, tg, rg in ((planted, tp, rp), (swing, ts, rs)):
            pose = ik_chain(pose, *LEG(s), tg, rg, FWD + Vector((OUT[s] * knees, 0, 0)))
        w = min(1.0 if i > 0 else 0.0, 1.0 - smooth((t - 0.86) / 0.14))   # pinned from the 2nd frame (as parar)
        for s in SIDES:
            for n in LEG(s):
                pose[n] = mix(fkpose[n], pose[n], w)
        out = rebasis(pose, [n for s in SIDES for n in LEG(s)], basis)
        if i == 0:                                             # the margin before: the piece's first frame
            for h in range(MARGEM_ANTES):
                frames.append((f - MARGEM_ANTES + h, out))
        frames.append((f, out))
    print("PEDACO %d (agachado): pe apoiado %s, outro %s" % (piece, planted, swing))
write('agachado_parar', frames)
print("NO PLUGIN: CrouchWalk { cycle: %d/30, start: frame(%d), settle: Settle { piece: frame(%d), pieces: 8, lead: %d/30, tail: %d/30 } }" % (cyc, N_START, N_SETTLE, MARGEM_ANTES, MARGEM_DEPOIS))
use(bpy.data.actions['parado']); sc.frame_set(1)
if '--nao-salvar' not in sys.argv:
    bpy.ops.wm.save_mainfile()
