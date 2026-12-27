# MAXDEV MOD: procura os braços cruzados sem nada atravessando (2026-12-24, TRANSICOES.md §21): mede na malha quanto cada
# braço entra no outro e no corpo, e ajusta CROSSED (gestos.py) até sumir.
#
#   blender -b <x_animada.blend> --python cruzar_busca.py -- x.blend rapido [semente]
import os, sys, random
_dir = os.path.dirname(os.path.abspath(__file__))
exec(open(os.path.join(_dir, 'gestos.py'), encoding='utf-8').read().split('def gesture(name, u)')[0].replace('__file__', "os.path.join(_dir, 'x')"))
import numpy as np
from mathutils.bvhtree import BVHTree

rig.animation_data.action = None
mesh = max((o for o in bpy.data.objects if o.type == 'MESH' and o.vertex_groups), key=lambda o: len(o.data.vertices))
for m in mesh.modifiers:                                   # off in the scene: the mesh would stay in its rest pose
    m.show_viewport = m.type == 'ARMATURE'
names = {g.index: g.name[len(P):] for g in mesh.vertex_groups}


def part(v):
    n = names[max(v.groups, key=lambda g: g.weight).group] if v.groups else ''
    for s in SIDES:
        if n.startswith(s) and ('Arm' in n or 'Hand' in n):
            return s[0] + ('F' if 'Fore' in n else 'H' if 'Hand' in n else 'U')
    return 'T'


parts = [part(v) for v in mesh.data.vertices]
groups = {'L': {'LU', 'LF', 'LH'}, 'R': {'RU', 'RF', 'RH'}, 'T': {'T'}}
polys = {g: [tuple(p.vertices) for p in mesh.data.polygons if all(parts[v] in names_ for v in p.vertices)] for g, names_ in groups.items()}
# Each part's points: its vertices, and the middles of its faces and edges (the right forearm has few vertices).
points = {k: sorted({t for p in mesh.data.polygons if all(parts[v] == k for v in p.vertices)
                     for t in [tuple(p.vertices), *[(v,) for v in p.vertices], *[tuple(sorted(e)) for e in p.edge_keys]]})
          for k in ('LU', 'LF', 'LH', 'RU', 'RF', 'RH')}
PAIRS = [('LF', 'R'), ('LH', 'R'), ('LU', 'R'), ('RF', 'L'), ('RH', 'L'), ('RU', 'L'), ('LF', 'T'), ('LH', 'T'), ('RF', 'T'), ('RH', 'T')]


def measure(basis):
    for b in rig.pose.bones:
        b.matrix_basis = basis[b.name]
    dg = bpy.context.evaluated_depsgraph_get(); dg.update()
    ev = mesh.evaluated_get(dg); me = ev.to_mesh()
    co = [ev.matrix_world @ v.co for v in me.vertices]
    ev.to_mesh_clear()
    trees = {g: BVHTree.FromPolygons(co, p) for g, p in polys.items()}
    found = {}
    for k, g in PAIRS:
        deep = []
        for t in points[k]:
            c = sum((co[i] for i in t), Vector()) / len(t)
            at, normal, _, far = trees[g].find_nearest(c, 0.12)
            if at is not None and (c - at).dot(normal) < 0:
                deep.append(far)
        found[k + '>' + g] = (len(deep), max(deep, default=0.0), sum(d * d for d in deep))
    # Resting: how far from it each is, on the average (metres).
    for k, g in RESTS:
        far = [trees[g].find_nearest(co[t[0]])[3] for t in points[k] if len(t) == 1]
        found[k + '~' + g] = sum(far) / len(far)
    return found


RESTS = {('LH', 'R'): 3.0, ('LF', 'R'): 1.0, ('RF', 'T'): 0.6, ('RH', 'T'): 1.0}
START = {s: list(v) for s, v in CROSSED.items()}
SIZE = [0.02, 0.02, 0.02, 0.15, 0.15, 0.3, 0.25, 0.10]
LOW = {'Right': [-0.10, 0.12, 0.12, -0.1, -0.4, 0.4, 0.1, 0.0], 'Left': [-0.17, 0.03, -0.08, -0.5, -0.3, 0.4, 0.1, 0.0]}
HIGH = {'Right': [0.12, 0.36, 0.32, 1.3, 0.9, 2.5, 1.4, 0.45], 'Left': [-0.04, 0.16, 0.08, 0.9, 0.8, 2.5, 1.4, 0.65]}


def cost(found):
    away = sum(((a - b) / z) ** 2 for s in SIDES for a, b, z in zip(CROSSED[s], START[s], SIZE))
    rest_ = sum(w * found[k + '~' + g] ** 2 for (k, g), w in RESTS.items())
    return (sum(f[2] + 0.4 * f[1] ** 2 for f in found.values() if isinstance(f, tuple)) + rest_) * 1e4 + 0.004 * away


def tell(what, found):
    print('CRUZA', what, ' '.join('%s %d/%.1fcm' % (k, n, 100 * d) for k, (n, d, _) in ((k, f) for k, f in found.items() if isinstance(f, tuple)) if n),
          ' '.join('%s %.1fcm' % (k, 100 * f) for k, f in found.items() if not isinstance(f, tuple)), flush=True)


if 'caminho' in sys.argv:                                   # crossing them, a frame at a time
    for first in ('Right', 'Left'):
        FIRST = first
        for n in range(0, 28):
            f = measure(leaning(still, n / 27, max(0.0, (n / 44 - 0.42) / 0.58)))
            tell('%s primeiro %d' % (first, n), {k: v for k, v in f.items() if isinstance(v, tuple) and v[1] > 0.008})
    sys.exit()

if __name__ == '__main__':
    import time
    seed = int(sys.argv[-1]) if sys.argv[-1].isdigit() else 5
    random.seed(seed); rounds = 9999
    found = measure(leaning(still, 1.0, 1.0)); best = cost(found); tell('antes %.2f' % best, found)
    size, t0 = 1.0, time.time()
    for n in range(rounds):
        kept = {s: list(v) for s, v in CROSSED.items()}
        for s in random.choice((SIDES, SIDES[:1], SIDES[1:])):
            for k in random.sample(range(8), random.choice((1, 2, 4))):
                CROSSED[s][k] = min(HIGH[s][k], max(LOW[s][k], CROSSED[s][k] + random.gauss(0, size) * SIZE[k]))
        f = measure(leaning(still, 1.0, 1.0)); c = cost(f)
        if c < best:
            best, found = c, f; size = min(1.5, size * 1.15)
        else:
            CROSSED.update(kept); size = max(0.15, size * 0.985)
        if time.time() - t0 > 50:
            print('CRUZA voltas', n); break
    tell('depois %.2f' % best, found)
    print('CRUZA CROSSED = {%s}' % ', '.join("'%s': [%s]" % (s, ', '.join('%.3f' % v for v in CROSSED[s])) for s in ('Right', 'Left')))
