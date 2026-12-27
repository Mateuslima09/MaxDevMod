# MAXDEV MOD: os gestos da roleta andando (o dono, 2026-12-24: "ficar com a mão na cabeça andando, o joinha andando";
# TRANSICOES.md §22). As pernas são as do andar; os braços, os do gesto, amarrados ao ciclo do passo (31 quadros; 29 nas mulheres), então o
# corpo inteiro depende só da fase. Todos menos o encostado (NAMES[:7]). Blocos em quadros, tudo em sequência:
#
#   gandar_1   para cada gesto e cada oitavo do passo, levantar: 4 antes (o andar), UP, 6 depois (o gesto); depois, na mesma
#              ordem, abaixar: 4, DOWN, 6
#   gandar_2   para cada gesto, 2 passadas com ele (62 quadros; 58 nas mulheres) e o começo da seguinte: 64 ao todo
#   gandar_3   para cada gesto: sair do gesto parado (4, 14, 4), um para cada ponto (GO_FROM); depois parar (4, 26, 6), um
#              para cada 1/16 do passo: os que ficam, no gesto parado; os outros, abaixando até o parado
#
#   blender -b <x_animada.blend> --python-exit-code 1 --python gestos_andando.py -- <cena a salvar.blend> [rapido]
import os
_dir = os.path.dirname(os.path.abspath(__file__))
exec(open(os.path.join(_dir, 'gestos.py'), encoding='utf-8').read().split("\nshow, marks = ")[0])
WALKED = NAMES[:7]
KEPT = ('continencia', 'rendido', 'cabeca')
UP = {n: 18 for n in WALKED} | {'rendido': 24, 'cabeca': 24}
DOWN = {n: 18 for n in WALKED} | {'rendido': 22, 'cabeca': 22}
PHASES, STOPS, GO_N, STOP_N = 8, 16, 14, 26
walk, CYCLE = Pace('andar') if 'Pace' in globals() else None, round(bpy.data.actions['andar'].frame_range[1]) - 1
if walk is None:
    class _Walk:
        act = bpy.data.actions['andar']
        def at(self, psi): return basis_at(self.act, 1 + (psi % 1.0) * CYCLE)
    walk = _Walk()
WALK = [walk.at(k / (CYCLE * 4)) for k in range(CYCLE * 4)]       # every quarter of a frame


def walking(f):
    return WALK[int(round(f * 4)) % (CYCLE * 4)]


UPPER = [b.name for b in bones if any(k in b.name for k in ('Shoulder', 'Arm', 'Hand'))]
LOWER_BODY = [b.name for b in bones if any(k in b.name for k in ('Leg', 'Foot', 'Toe', 'Hips'))]
right_only = lambda n: n in ('acenar', 'joinha', 'vem_ca', 'continencia')
# How much of the gesture's own time passes in a step's cycle: 2 waves, 1 thumb up pushed, 1 beckoning, 3 claps.
RATE_ = {'acenar': 2 / 3, 'joinha': 1 / 2, 'vem_ca': 1 / 3, 'palmas': 1 / 2}
BREATH = 0.0
ARMS_ = {n: [gesture(n, k / (CYCLE * 4) * RATE_.get(n, 1.0)) for k in range(CYCLE * 4)] for n in WALKED}
BREATH = 0.8


def with_it(n, f):
    """Walking with the gesture, `f` frames into the walk's cycle."""
    b = {k: v.copy() for k, v in walking(f).items()}
    g = ARMS_[n][int(round(f * 4)) % (CYCLE * 4)]
    for k in UPPER:
        if not (right_only(n) and 'Left' in k):
            b[k] = g[k].copy()
    for k, much in ((P + 'Neck', 0.75), (P + 'Head', 0.75)):
        w = 1.0 if n in ('cabeca', 'continencia') else 0.5
        b[k] = mix(b[k], g[k], w * much if w < 1 else 1.0)
    give = 1.6 * math.sin(2 * math.tau * f / CYCLE - 0.9)         # the arms give a little at each step
    if n != 'cabeca':
        for s in SIDES:
            if not (right_only(n) and s == 'Left'):
                turn_x(b, P + s + 'Arm', give)
    return b


class Mixer:
    """Two poses mixed bone by bone, each the same way round from the first frame to the last."""
    def __init__(self):
        self.neg = {}

    def __call__(self, a, b, w):
        out = {}
        for n in a:
            d = a[n].to_quaternion().dot(b[n].to_quaternion())
            if n not in self.neg or (d < 0) != self.neg[n] and abs(d) > 0.5:
                self.neg[n] = d < 0
            out[n] = mix_sign(a[n], b[n], w(n), self.neg[n])
        return out


def late(t):
    """The upper arm first, then the forearm, the hand and the fingers (as `between`)."""
    return lambda n: smooth((t - (0.08 if 'Fore' in n else 0.16 if 'Hand' in n else 0.0)) / 0.84)


def block(lead, count, tail, make):
    """`make(i, t)`: frame `i` from -lead to count + tail, `t` clamped 0 to 1 over the piece."""
    return [make(i, min(1.0, max(0.0, i / count))) for i in range(-lead, count + tail)]


def raising(n, p, down=False):
    m, f0, count = Mixer(), p * CYCLE / PHASES, (DOWN if down else UP)[n]
    def make(i, t):
        a, b = walking(f0 + i), with_it(n, f0 + i)
        return m(b, a, late(t)) if down else m(a, b, late(t))
    return block(4, count, 6, make)


# ---- setting off with it, from the gesture stood still: the body of `sair` (its first piece: standing's first frame)
SIDE = float(sc.get('sair_andar', {'woman': 0.5275, 'obra': 0.5250, 'gordinho': 0.4975}.get(WHO, 0.4950)))                        # walking's cycle at its first frame (`Go::walk`)
go_act, stop_act = bpy.data.actions['sair'], bpy.data.actions['andar_parar']
GO_BODY = [basis_at(go_act, 1 + 7 + i) for i in range(GO_N)]
f, GO_AT = SIDE * CYCLE, []
for i in range(GO_N):
    if i:
        f += (2 * 0.5 + 0.5 * (smooth((i - 1) / (GO_N - 1)) + smooth(i / (GO_N - 1)))) / 2
    GO_AT.append(f)
GO_FROM = {n: [6 * k for k in range(1, 9) if 6 * k < RAISE[n]] for n in WALKED}   # while it's raised, then the loop


def standing_gesture(n, point):
    raised = GO_FROM[n]
    if point < len(raised):
        return raises[n][raised[point]]
    return loops[n][(point - len(raised)) * LOOP // POINTS]


def points(n):
    return len(GO_FROM[n]) + (1 if n in KEPT else POINTS)


def going(n, point):
    a, m = standing_gesture(n, point), Mixer()
    def make(i, t):
        if i <= 0: return a
        if i >= GO_N - 1: return with_it(n, GO_AT[-1] + i - (GO_N - 1))
        t = i / (GO_N - 1)
        g, base = with_it(n, GO_AT[i]), GO_BODY[i]
        aim = {k: base[k] if k in LOWER_BODY else g[k] if k in UPPER or 'Head' in k or 'Neck' in k else base[k] for k in base}
        return m(a, aim, lambda k: 1.0 if k in LOWER_BODY else smooth(t))
    return block(4, GO_N, 4, make)


def stopping(n, p):
    m, f0 = Mixer(), p * CYCLE / STOPS
    def make(i, t):
        if i <= 0: return with_it(n, f0 + i)
        end = still if n not in KEPT else loops[n][max(0, i - (STOP_N - 1)) % LOOP]
        if i >= STOP_N - 1: return end if n in KEPT else idle.at((i - (STOP_N - 1)) / idle.cycle)
        t = i / (STOP_N - 1)
        base, g = basis_at(stop_act, 1 + p * 44 + 6 + i), with_it(n, f0 + i * (1 - 0.5 * t))
        own = {k: g[k] if k in UPPER or 'Head' in k or 'Neck' in k else base[k] for k in base}
        w = late(min(1.0, t / 0.9))
        return m(own, end, lambda k: 0.0 if k in LOWER_BODY else w(k) if k in UPPER else smooth(t))
    return block(4, STOP_N, 6, make)


far = lambda a, b: turned_most(a, b)
print('ANDANDO emenda do parar com o andar: %.1f graus %.1f cm; do sair: %.1f graus %.1f cm' % (
    *max(far(basis_at(stop_act, 1 + p * 44 + 6), walking(p * CYCLE / STOPS)) for p in range(STOPS)), *far(GO_BODY[-1], walking(GO_AT[-1]))))


def worst(frames):
    return max(far(a, b) for a, b in zip(frames, frames[1:]))


own_step = worst([walking(k) for k in range(CYCLE + 1)])
print('ANDANDO ciclo %d, sair no %.4f' % (CYCLE, SIDE))
print('ANDANDO o proprio andar: %.1f graus %.1f cm' % own_step)
show, marks = [], []
for n in WALKED:
    up, down, loop = raising(n, 0), raising(n, (UP[n] % CYCLE) * 0 + 4, True), [with_it(n, k) for k in range(CYCLE + 1)]
    go, stop = going(n, len(GO_FROM[n])), stopping(n, 5)
    print('ANDANDO %-12s levantar %4.1f/%4.1f | andar %4.1f/%4.1f | abaixar %4.1f/%4.1f | sair %4.1f/%4.1f | parar %4.1f/%4.1f' % (
        n, *worst(up), *worst(loop), *worst(down), *worst(go), *worst(stop)))
    marks.append(len(show))
    # walking, raised, walked with, stopped with it (kept: stood a while, set off again), lowered
    f0 = 0
    show += [walking(k) for k in range(-16, 0)] + up[4:-6]
    at = UP[n]
    while at % CYCLE != 5 * CYCLE // STOPS + 0 or at < UP[n] + 40:
        show.append(with_it(n, at)); at += 1
    show += stop[4:-6]
    if n in KEPT:
        show += [loops[n][k] for k in range(0, 30)] + go[4:-4]
        at = GO_AT[-1] + 1
        while abs((at % CYCLE) - 4 * CYCLE / PHASES) > 0.51 or at < GO_AT[-1] + 30:
            show.append(with_it(n, at)); at += 1
        show += down[4:-6] + [walking(4 * CYCLE / PHASES + DOWN[n] + k) for k in range(16)]
    else:
        show += [idle.at(k / idle.cycle) for k in range(20)]
sc['marks'] = marks + [len(show)]
# how far the ground goes back at each frame: with the foot on it
ground, at, pose0 = [0.0], 0.0, None
for b in show:
    p = fk(b); feet = {s: world_pos(p, P + s + 'Foot') for s in SIDES}
    if pose0 is not None:
        low = min(SIDES, key=lambda s: feet[s].z + pose0[s].z)
        d = feet[low].y - pose0[low].y
        at += d if abs(d) < 0.09 else 0.0
        ground.append(at)
    pose0 = feet
sc['ground'] = ground
write('gandar_previa', [(i + 1, b) for i, b in enumerate(show)])
if not QUICK:
    number = lambda fr: [(i + 1, b) for i, b in enumerate(fr)]
    one = [b for down in (False, True) for n in WALKED for p in range(PHASES) for b in raising(n, p, down)]
    write('gandar_1', number(one))
    two = [with_it(n, k) for n in WALKED for k in range(64)]
    write('gandar_2', number(two))
    three = [b for n in WALKED for b in [x for q in range(points(n)) for x in going(n, q)] + [x for p in range(STOPS) for x in stopping(n, p)]]
    write('gandar_3', number(three))
    print('ANDANDO quadros: gandar_1 %d, gandar_2 %d, gandar_3 %d; pontos de saida %s' % (len(one), len(two), len(three), [points(n) for n in WALKED]))
for o in bpy.data.objects:
    if o.type == 'MESH':
        for m in o.modifiers:
            m.show_viewport = True
use(act('parado')); sc.frame_set(1)
bpy.ops.wm.save_as_mainfile(filepath=SAVE, copy=True)
