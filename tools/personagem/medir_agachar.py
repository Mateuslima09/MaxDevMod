# MAXDEV MOD: mede o agachar v3 (pontas, pé preso no chão, saltos). Não muda a cena.
#   blender -b <x_animada.blend> --python medir_agachar.py
import os
exec(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'agachar_v2.py'), encoding='utf-8').read().split('# ---- the sources')[0])
A = lambda n: bpy.data.actions[n]
def J(n, f):
    p = fk(basis_at(A(n), f)); return {b: world_pos(p, b) for b in p}
far = lambda a, b: 100 * max((a[n] - b[n]).length for n in a)
I, B = J('parado', 1), J('agachado', 1)
print('PONTAS agachar 1xparado %.2f 20xagachado %.2f 40xparado %.2f; agachado_andar 1xagachado %.2f 12xandar_agachado12 %.2f (cm)' % (
    far(J('agachar', 1), I), far(J('agachar', 20), B), far(J('agachar', 40), I), far(J('agachado_andar', 1), B), far(J('agachado_andar', 12), J('andar_agachado', 12))))
def run(name, frames):
    js = [J(name, f) for f in frames]
    slide = 0
    for s in SIDES:
        n = P + s + 'ToeBase'
        slide = max(slide, sum((Vector((q[n].x - p[n].x, q[n].y - p[n].y, 0))).length for p, q in zip(js, js[1:]) if max(p[n].z, q[n].z) < 0.03))
    return max(far(p, q) for p, q in zip(js, js[1:])), 100 * slide
print('AGACHAR maior passo %.1f cm, pe no chao escorrega %.1f cm' % run('agachar', range(1, 21)))
print('AGACHADO_ANDAR maior passo %.1f cm, escorrega %.1f cm' % run('agachado_andar', range(1, 13)))
for k in range(8):
    b = 1 + k * 40 + 6
    print('PARAR %d: 1o x andar %.2f cm, fim %.2f cm, maior passo %.1f cm, escorrega %.1f cm' % ((k, far(J('agachado_parar', b), J('andar_agachado', 1 + k * 31 / 8)), far(J('agachado_parar', b + 21), B)) + run('agachado_parar', range(b, b + 22))))
W = [J('andar_agachado', f) for f in range(1, 32)]
v = [(q[P + 'LeftToeBase'].y - p[P + 'LeftToeBase'].y) * 30 for p, q in zip(W, W[1:]) if max(p[P + 'LeftToeBase'].z, q[P + 'LeftToeBase'].z) < 0.03]
print('ANDAR_AGACHADO pe no chao a %.2f m/s; cabeca %.2f m (parado %.2f), a frente %.2f; joelho: cabeca %.2f, a frente %.2f' % (
    sum(v) / len(v), sum(j[P + 'Head'].z for j in W) / 31, I[P + 'Head'].z, -sum(j[P + 'Head'].y for j in W) / 31, B[P + 'Head'].z, -B[P + 'Head'].y))
