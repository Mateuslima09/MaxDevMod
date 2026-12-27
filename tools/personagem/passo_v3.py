# MAXDEV MOD: a passagem entre correr e andar (2026-12-22). O dono: "quando eu tô correndo e solto, e continuo andando,
# a animação dá aquela paralisada, troca brusca". O jogo não mistura animações, então a mistura vem pronta, em pedaços.
#
#   mudar_passo      blocos de 16 pedaços, um por 1/16 do ciclo de onde se sai: correr->andar, andar->correr e, com
#                    `agachado` (precisa do andar agachado do agachar_v3.py), andar->andar agachado e a volta.
#                    Cada pedaço: 14 quadros (0,43 s), com 4 antes (o passo de onde se sai) e 10 depois (o passo para
#                    onde se vai, já andando): o jogo desenhando adiantado mostra o passo certo.
#
#   blender -b <x_animada.blend> --python-exit-code 1 --python passo_v3.py -- <fase da corrida: 0.03 homem, 0.06 mulher> [agachado]
#
# O plugin segue do quadro depois do pedaço: a fase anda (1/ciclo A + 1/ciclo B) x 13/30 / 2 (`Shift::gone`).
import os
exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'agachar_v2.py'), encoding='utf-8').read().split('# ---- the sources')[0])
args = sys.argv[sys.argv.index('--') + 1:]
RUN_PHASE = float(args[0]); CROUCHED = 'agachado' in args
for o in bpy.data.objects:                              # only the bones are read: quicker without the mesh
    if o.type == 'MESH':
        for m in o.modifiers:
            m.show_viewport = False
N, BEFORE, AFTER, WAYS = 14, 4, 10, 16
LEGS = [n for s in SIDES for n in LEG(s)]


class Pace:
    """A gait: its action and where its cycle is when walking's is at 0."""
    def __init__(self, name, phase):
        self.act = bpy.data.actions[name]; self.phase = phase
        self.f0, f1 = self.act.frame_range; self.cycle = f1 - self.f0

    def at(self, psi):
        return basis_at(self.act, self.f0 + ((psi + self.phase) % 1.0) * self.cycle)


def knee(pose, s):
    H, K, A = (world_pos(pose, n) for n in LEG(s))
    d = (A - H).normalized(); k = (K - H) - d * (K - H).dot(d)
    return k.normalized() if k.length > 0.02 else FWD.copy()


def turn_x(basis, n, deg):
    pose = fk(basis); p = world_pos(pose, n)
    pose[n] = MWI @ Matrix.Translation(p) @ Matrix.Rotation(math.radians(deg), 4, 'X') @ Matrix.Translation(-p) @ MW @ pose[n]
    loc, rot, _ = to_basis(pose, n).decompose()
    basis[n] = Matrix.Translation(loc) @ rot.to_matrix().to_4x4()


walk, run = Pace('andar', 0.0), Pace('correr', RUN_PHASE)
pairs = [(run, walk, -4.0), (walk, run, 4.0)]           # the torso: held back slowing down, ahead speeding up
if CROUCHED:
    low = Pace('andar_agachado', 0.0)
    pairs += [(walk, low, 3.0), (low, walk, 0.0)]
frames, at = [], 1
for A, B, lean in pairs:
    for piece in range(WAYS):
        psi0 = piece / WAYS - A.phase
        neg = None
        for i in range(-BEFORE, N + AFTER):
            t = i / (N - 1)
            w = smooth(t)
            psi = psi0 + (i / A.cycle if i <= 0 else 0.0)
            for j in range(1, i + 1):                   # the cadence goes from one's to the other's
                m = (smooth((j - 1) / (N - 1)) + smooth(j / (N - 1))) / 2
                psi += (1 - m) / A.cycle + m / B.cycle
            if w <= 0 or w >= 1:
                frames.append((at, (A if w <= 0 else B).at(psi))); at += 1; continue
            a, b = A.at(psi), B.at(psi)
            if neg is None:
                neg = {n: a[n].to_quaternion().dot(b[n].to_quaternion()) < 0 for n in a}
            else:                                       # each bone the same way round all along
                for n in a:
                    if (a[n].to_quaternion().dot(b[n].to_quaternion()) < 0) != neg[n] and abs(a[n].to_quaternion().dot(b[n].to_quaternion())) > 0.5:
                        neg[n] = not neg[n]
            basis = {n: mix_sign(a[n], b[n], w, neg[n]) for n in a}
            if lean:
                turn_x(basis, P + 'Spine', lean * bump(t, 0.42, 0.42))
                turn_x(basis, P + 'Neck', -0.8 * lean * bump(t, 0.42, 0.42))
            pose, pa, pb = fk(basis), fk(a), fk(b)
            fkpose = {k: v.copy() for k, v in pose.items()}
            for s in SIDES:                             # the feet between the two gaits' own, not where the mixed legs fall
                f = P + s + 'Foot'
                pose = ik_chain(pose, *LEG(s), world_pos(pa, f).lerp(world_pos(pb, f), w),
                                foot_rot_w(pa, s).slerp(foot_rot_w(pb, s), w), knee(pa, s).lerp(knee(pb, s), w))
            k = smooth(min(w, 1 - w) / 0.06)            # in and out of it softly (its knees never quite straighten)
            for n in LEGS:
                pose[n] = mix(fkpose[n], pose[n], k)
            frames.append((at, rebasis(pose, LEGS, basis))); at += 1
write('mudar_passo', frames)
print("NO PLUGIN: %d pedacos, %d quadros" % (len(pairs) * WAYS, len(frames)))

# How far the joints go from one frame to the next, at the worst (cm): in the pieces, against the gaits' own.
def joints(b):
    p = fk(b); return {n: world_pos(p, n) for n in p}
def step(p, q):
    return max((p[n] - q[n]).length for n in p)
own = 0.0
for g in {id(g): g for p in pairs for g in p[:2]}.values():
    ps = [joints(g.at(i / g.cycle)) for i in range(int(g.cycle) + 1)]
    own = max(own, max(step(p, q) for p, q in zip(ps, ps[1:])))
BLOCK = BEFORE + N + AFTER
floor = min(foot_z(fk(walk.at(i / 31)), s) for i in range(31) for s in SIDES)
for k, name in enumerate(['correr->andar', 'andar->correr', 'andar->agachado', 'agachado->andar'][:len(pairs)]):
    worst, deep = 0.0, 0.0
    for piece in range(k * WAYS, (k + 1) * WAYS):
        ps = [fk(b) for _, b in frames[piece * BLOCK:(piece + 1) * BLOCK]]
        js = [{n: world_pos(p, n) for n in p} for p in ps]
        worst = max(worst, max(step(p, q) for p, q in zip(js, js[1:])))
        deep = max(deep, max(floor - foot_z(p, s) for p in ps for s in SIDES))
    print("PASSO %-16s maior passo de uma junta %.1f cm por quadro (os proprios: %.1f); pe abaixo do chao %.1f cm" % (name, worst * 100, own * 100, deep * 100))
for o in bpy.data.objects:
    if o.type == 'MESH':
        for m in o.modifiers:
            m.show_viewport = True
use(bpy.data.actions['parado']); sc.frame_set(1)
bpy.ops.wm.save_mainfile()
