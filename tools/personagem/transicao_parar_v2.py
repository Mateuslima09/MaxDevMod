# MAXDEV MOD: parar de andar e de correr com freada natural (padrão de animação v1.1, roteiro de correção).
#
# Substitui o "settle" antigo (a pose do andar congelada e misturada em 0,3 s até o parado), que mostrava a troca:
# em cada um dos 8 pedaços (um por oitavo do ciclo, como o plugin já escolhe), agora:
#   - o corpo segue com o embalo e desacelera (o relógio do andar/corrida continua e freia nos primeiros quadros);
#   - o pé apoiado fica PRESO no chão (foot lock por IK): nada escorrega com a cápsula já parada;
#   - o outro pé dá um passo de verdade, em arco, até onde fica no parado; se o pé apoiado estiver longe do lugar
#     dele no parado, ele dá um passinho de ajuste depois (pés só se mexem no ar, nunca arrastando);
#   - quadril amortece (desce um pouco ao receber o peso) e o tronco faz o follow-through (corrida: inclina para
#     trás freando e depois para a frente);
#   - overlap: pernas e quadril chegam primeiro, coluna, ombros, braços, mãos e cabeça chegam depois;
#   - o último quadro de cada pedaço é o quadro 1 do parado, exato (a troca para o parado não tem salto).
#
#   blender -b <x_animada.blend> --python transicao_parar_v2.py -- [ambos|andar] [quadros 26] [pedacos por passo 16]
#
# Refaz a action `andar_parar` (jogo: settle): com `ambos`, 32 pedaços (0-15 andando, 16-31 correndo), todos com o
# mesmo número de quadros; guarda a antiga como `andar_parar_v1` (para voltar) e salva a cena.
# Funciona no Blender 3.6 (o do SCS Blender Tools) e no 4.x/5.x.
import bpy, sys, math
from mathutils import Matrix, Vector, Quaternion

A = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
WHICH = A[0] if len(A) > 0 else 'ambos'
N_WALK = int(A[1]) if len(A) > 1 else 26
N_RUN = int(A[1]) if len(A) > 1 else 26
PIECES = int(A[2]) if len(A) > 2 else 16   # per gait: 16 (one each 1/16 of the cycle: the switch at most ~1 frame off)
LOOK = dict(walk=4.0, run=3.0)   # frames ahead to see which foot is on the ground
# Margens (2026-12-11, o dono: "no finalzinho ele começa a animação de novo"): cada pedaço fica entre MARGEM_ANTES
# quadros com o seu 1º quadro parado e MARGEM_DEPOIS quadros com o quadro 1 do parado. O plugin pula as duas
# (Settle { lead, tail }); se o jogo desenhar um pouco adiantado ou atrasado, aparece o parado (ou o passo) imóvel,
# nunca o começo do pedaço seguinte. Devem bater com MARGIN_BEFORE e MARGIN_AFTER em animation.rs.
GROUND_BALL = 0.03   # the ball of the foot on the ground: this close to the floor (m)
MARGEM_ANTES = int(A[3]) if len(A) > 3 else 6
MARGEM_DEPOIS = int(A[4]) if len(A) > 4 else 12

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


def make(src_name, idle_name, N, kind, first):
    global fk_cache_basis
    src = bpy.data.actions[src_name]; idle = bpy.data.actions[idle_name]
    s0, s1 = src.frame_range; cycle = s1 - s0
    i0 = idle.frame_range[0]
    idle_basis = basis_at(idle, i0); idle_pose = fk(idle_basis)
    floor = min(foot_z(idle_pose, 'Left'), foot_z(idle_pose, 'Right'))
    cfg = dict(walk=dict(adv=3.0, adv_t=0.35, dip=0.02, lean=[(0.30, 3.0), (0.62, -1.0)], lift1=0.06, lift2=0.035,
                         step1=(0.0, 0.50), step2=(0.45, 0.82)),
               run=dict(adv=4.0, adv_t=0.30, dip=0.04, lean=[(0.18, -6.0), (0.50, 3.5), (0.75, -0.8)], lift1=0.10,
                        lift2=0.05, step1=(0.04, 0.50), step2=(0.45, 0.84)))[kind]
    frames = []                                            # (frame, {bone: basis})
    for piece in range(PIECES):
        phase0 = s0 + piece * cycle / PIECES
        start_pose = fk(basis_at(src, phase0))
        # the planted foot: the one whose heel is down (now and a few frames on); a heel up is pushing off and steps
        ahead = fk(basis_at(src, s0 + (phase0 - s0 + LOOK[kind]) % cycle))
        heel = lambda pose, side: world_pos(pose, P + side + 'Foot').z
        lz = heel(start_pose, 'Left') + heel(ahead, 'Left'); rz = heel(start_pose, 'Right') + heel(ahead, 'Right')
        planted, swing = ('Left', 'Right') if lz <= rz else ('Right', 'Left')
        pin0 = world_pos(start_pose, P + planted + 'Foot')
        sw0 = world_pos(start_pose, P + swing + 'Foot')
        goal = {s: world_pos(idle_pose, P + s + 'Foot') for s in ('Left', 'Right')}
        ankle_h = {s: goal[s].z - floor for s in ('Left', 'Right')}      # ankle height over the floor when flat
        pin_rot0 = foot_rot_w(start_pose, planted)
        # Heel up (pushing off, as running stops), the foot comes down flat turning about its ball, which stays on
        # the ground: turned about the ankle the toes slid up to 20 cm (medir_parar.py, 2026-12-11).
        ball0 = world_pos(start_pose, P + planted + 'ToeBase')
        ball_off = pin_rot0.inverted() @ (ball0 - pin0)
        # (only with the ball down: a foot all in the air comes down to the floor as before)
        heel_up = pin0.z - (floor + ankle_h[planted]) > 0.02 and ball0.z - floor < GROUND_BALL
        sw_rot0 = foot_rot_w(start_pose, swing)
        # each knee's side for the whole piece: where it points as the piece starts (forward-biased, so a straight
        # leg doesn't flip it)
        poles = {}
        for side in ('Left', 'Right'):
            Hs = world_pos(start_pose, P + side + 'UpLeg'); Ks = world_pos(start_pose, P + side + 'Leg')
            As = world_pos(start_pose, P + side + 'Foot'); dv = (As - Hs).normalized()
            kp = (Ks - Hs) - dv * (Ks - Hs).dot(dv)
            poles[side] = kp.normalized() * 0.08 + Vector((0, -1, 0)) * 0.02 if kp.length > 1e-4 else Vector((0, -1, 0))
        far = (Vector((pin0.x, pin0.y)) - Vector((goal[planted].x, goal[planted].y))).length > 0.02
        base = first + piece * (MARGEM_ANTES + N + MARGEM_DEPOIS)
        for i in range(N):
            t = i / (N - 1)
            # momentum: the cycle goes on and brakes (ease-out), upper body keeps its swing a little
            u = min(t / cfg['adv_t'], 1.0)
            ph = phase0 + cfg['adv'] * (1 - (1 - u) ** 2)
            ph = s0 + (ph - s0) % cycle
            sb = basis_at(src, ph)
            basis = {}
            for b in bones:
                n = b.name; d = delay(n)
                w = smooth((t - d) / (0.92 - d))
                basis[n] = mix(sb[n], idle_basis[n], w) if i < N - 1 else idle_basis[n].copy()
            if i < N - 1:
                # hips: absorb the weight (dip), torso follow-through (pitch about the hips' x)
                hip = P + 'Hips'
                dip = -cfg['dip'] * bump(t, 0.33, 0.30)
                loc, rot, scl = basis[hip].decompose()
                up_local = (rest[hip].to_3x3().inverted() @ MWI.to_3x3() @ Vector((0, 0, 1)))
                basis[hip] = Matrix.Translation(loc + up_local * dip) @ rot.to_matrix().to_4x4()
                lean = sum(a * bump(t, c, 0.22) for c, a in cfg['lean'])
                for n, share in ((P + 'Spine', 0.4), (P + 'Spine1', 0.35), (P + 'Spine2', 0.25)):
                    q = Quaternion((1, 0, 0), math.radians(lean * share))   # bone x: side axis (Mixamo)
                    basis[n] = basis[n] @ q.to_matrix().to_4x4()
            fk_cache_basis = basis
            pose = fk(basis)
            if i < N - 1:
                # Full from the 2nd frame (2026-12-11, medir_parar.py): blended in over 3 frames, the walk's own legs
                # (going on and braking) slid the planted foot back up to 20 cm while the body had stopped (the
                # "little hop forward"). The targets start where the walk's feet are, so there is no jump.
                ik_w = min(1.0 if i > 0 else 0.0, 1.0 - smooth((t - 0.86) / 0.14))
                # the planted foot: pinned where it was, down to the floor; a small step later if far from its place
                a2, b2 = cfg['step2']
                g = goal[planted]
                rot_p = pin_rot0.slerp(foot_rot_w(idle_pose, planted), smooth(t / 0.25))
                at = ball0 - (rot_p @ ball_off) if heel_up else pin0   # the ankle, the foot turned about its ball
                if far and heel_up:
                    s = smooth((t - a2) / (b2 - a2))
                    xy = at.lerp(g, smooth((s - 0.15) / 0.7))
                    z = at.z * (1 - s) + g.z * s + cfg['lift2'] * math.sin(math.pi * s) * (0 < s < 1)
                elif heel_up:
                    s = smooth((t - 0.5) / 0.4)
                    xy = at.lerp(g, s); z = at.z + (g.z - at.z) * s
                elif far:
                    s = smooth((t - a2) / (b2 - a2))
                    xy = pin0.lerp(g, smooth((s - 0.15) / 0.7))      # up first, across, down last: no scraping
                    z_flat = floor + ankle_h[planted]
                    z = (pin0.z + (z_flat - pin0.z) * smooth(t / 0.2)) * (1 - s) + g.z * s + cfg['lift2'] * math.sin(math.pi * s) * (0 < s < 1)
                else:
                    s = smooth((t - 0.5) / 0.4)
                    xy = pin0.lerp(g, s); z = pin0.z + (g.z - pin0.z) * smooth(t / 0.3)
                tgt_p = Vector((xy.x, xy.y, z))
                # the swing foot: an arc to its place in standing
                a1, b1 = cfg['step1']
                s = smooth((t - a1) / (b1 - a1))
                xy = sw0.lerp(goal[swing], smooth((s - 0.15) / 0.7))  # up first, across, down last: no scraping
                dist = (Vector((sw0.x, sw0.y)) - Vector((goal[swing].x, goal[swing].y))).length
                lift = max(cfg['lift1'], min(0.14, 0.04 + 0.18 * dist)) * math.sin(math.pi * s) if 0 < s < 1 else 0.0
                z = sw0.z + (goal[swing].z - sw0.z) * s + lift
                tgt_s = Vector((xy.x, xy.y, max(z, floor + 0.5 * ankle_h[swing])))
                # from its own turn as the piece starts, not the walk's going on (pushing off, it turned the foot on its
                # toes while the ankle stayed: the toes slid along the ground, 20 cm running; 2026-12-11)
                rot_s = sw_rot0.slerp(foot_rot_w(idle_pose, swing), smooth(s / 0.6))
                fk_pose = {k: v.copy() for k, v in pose.items()}
                for side, tgt, rot in ((planted, tgt_p, rot_p), (swing, tgt_s, rot_s)):
                    pose = ik_leg(pose, side, tgt, rot, poles[side])
                # blend IK back to FK at the very end (targets are standing's own: no change in practice)
                if ik_w < 1:
                    for side in ('Left', 'Right'):
                        for part in ('UpLeg', 'Leg', 'Foot'):
                            n = P + side + part
                            pose[n] = mix(fk_pose[n], pose[n], ik_w)
                out = {n: (to_basis(pose, n) if any(k in n for k in ('UpLeg', 'Leg', 'Foot')) and 'Toe' not in n else basis[n]) for n in basis}
                # children of the feet keep their basis: they follow the new foot
            else:
                out = basis
            if i == 0:
                for h in range(MARGEM_ANTES):                       # the margin before: the piece's first frame
                    frames.append((base + h, out))
            frames.append((base + MARGEM_ANTES + i, out))
        for h in range(MARGEM_DEPOIS):                               # the margin after: standing's first frame
            frames.append((base + MARGEM_ANTES + N + h, {n: m.copy() for n, m in idle_basis.items()}))
        print("PEDACO %d (%s): pe apoiado %s, outro %s, ajuste do apoiado: %s" % (piece, kind, planted, swing, 'sim' if far else 'nao'))
    return frames


# one action, as the game has one `settle` mover: pieces 0-7 walking into standing, 8-15 running into standing
# (all the same length: the plugin finds piece k at k x (N+1)/30 s). `andar` alone: only the 8 walking pieces.
N = N_WALK if WHICH == 'andar' else max(N_WALK, N_RUN)
frames = make('andar', 'parado', N, 'walk', 1)
if WHICH == 'ambos':
    frames += make('correr', 'parado', N, 'run', 1 + PIECES * (MARGEM_ANTES + N + MARGEM_DEPOIS))
OUT = 'andar_parar'
old = bpy.data.actions.get(OUT)
if old and not bpy.data.actions.get(OUT + '_v1'):
    old.name = OUT + '_v1'; old.use_fake_user = True        # the 0,3 s version, kept to go back
elif old:
    bpy.data.actions.remove(old)
act = bpy.data.actions.new(OUT); act.use_fake_user = True
use(act)
for f, basis in frames:
    for b in bones:
        pb = PB[b.name]; loc, rot, scl = basis[b.name].decompose()
        pb.location = loc; pb.rotation_quaternion = rot
        pb.keyframe_insert('location', frame=f, group=b.name)
        pb.keyframe_insert('rotation_quaternion', frame=f, group=b.name)
total = len(frames); BLOCK = MARGEM_ANTES + N + MARGEM_DEPOIS
print("FEITO %s: %d pedacos de %d quadros (%.2f s cada) com margens %d+%d, %d quadros no total" % (OUT, total // BLOCK, N, (N - 1) / 30, MARGEM_ANTES, MARGEM_DEPOIS, total))
print("NO PLUGIN: Settle { piece: frame(%d.0), pieces: %d, lead: %d/30, tail: %d/30 }" % (N, total // BLOCK, MARGEM_ANTES, MARGEM_DEPOIS))
use(bpy.data.actions['andar']); sc.frame_set(1)
if '--nao-salvar' not in sys.argv:
    bpy.ops.wm.save_mainfile()
