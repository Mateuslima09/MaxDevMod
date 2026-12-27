# MAXDEV MOD: os gestos andando na ordem em que o plugin os toca (a lista vem do teste `the_walked_gestures_frames`):
# o maior salto do corpo entre um quadro e o seguinte, dentro dos pedaços e na passagem de um para outro.
#   blender -b tatuado.gandar.blend --python conferir_gestos_andando.py -- <cena com gesto_2.blend> <lista.txt>
import os
exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'agachar_v2.py'), encoding='utf-8').read().split('# ---- the sources')[0])
for o in bpy.data.objects:
    if o.type == 'MESH':
        for m in o.modifiers:
            m.show_viewport = False
with bpy.data.libraries.load(sys.argv[-2]) as (there, here):
    here.actions = ['gesto_2']
NAMES = ('acenar', 'joinha', 'vem_ca', 'palmas', 'continencia', 'rendido', 'cabeca')
SKIP = ('Index', 'Thumb', 'Middle', 'Ring', 'Pinky')
runs, name = [], None
for line in open(sys.argv[-1]):
    if line[0] == '#':
        runs.append((line.split()[1:], []))
    else:
        a, f = line.split(); runs[-1][1].append((a, float(f)))
lists = {}
def pose_at(a, f):
    f = round(f * 4) / 4
    if (a, f) not in lists:
        p = fk(basis_at(bpy.data.actions[a], f)); lists[a, f] = {n: world_pos(p, n) for n in p if not any(k in n for k in SKIP)}
    return lists[a, f]
own = [pose_at('andar', 1 + k) for k in range(32)]
print('SALTO o proprio andar: %.1f cm' % max(100 * (p[n] - q[n]).length for p, q in zip(own, own[1:]) for n in p))
for (which, case), frames in runs:
    inside, across = (0, ''), (0, '')
    ps = [pose_at(*x) for x in frames]
    for (a, fa), (b, fb), p, q in zip(frames, frames[1:], ps, ps[1:]):
        d, n = max((100 * (p[n] - q[n]).length, n) for n in p)
        what = (d, '%s %.1f -> %s %.1f %s' % (a, fa, b, fb, n.split(':')[-1]))
        if a == b: inside = max(inside, what)
        else: across = max(across, what)
    print('SALTO %-12s %s dentro %4.1f cm (%s) | passagem %4.1f cm (%s)' % (NAMES[int(which)], case, *inside, *across))
