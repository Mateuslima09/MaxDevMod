# The desk's chair of the hotel room (owner 2026-12-31: "he sits on the chair and then uses the computer"): the player sits on it
# with the beach chair's gesture, so its seat, back and arms are where that one's are (`tools/personagem/base/cadeira/cadeira.py`)
# and in its own coordinates: x across, d = depth back from the front edge, z up (metres), who sits facing -d.
import bpy, math
from mathutils import Matrix, Vector
def _poe(o, col, m): o.data.materials.clear(); o.data.materials.append(m); [c.objects.unlink(o) for c in list(o.users_collection)]; col.objects.link(o) if col else None; return o
def macio(col, m, c, lados, gira=0., r=.03, corte=5):
    """A cushion: a box round at its edges, its middle at `c`, leant back `gira` degrees."""
    bpy.ops.mesh.primitive_cube_add(size=1); o = bpy.context.object; o.data.transform(Matrix.Diagonal((*lados, 1)))
    b = o.modifiers.new('b', 'BEVEL'); b.width = min(r, .49*min(lados)); b.segments = 4; s = o.modifiers.new('s', 'REMESH'); s.mode = 'SMOOTH'; s.octree_depth = corte; s.scale = .95; s.use_smooth_shade = True
    bpy.ops.object.convert(target='MESH'); o.data.transform(Matrix.Translation(c)@Matrix.Rotation(-math.radians(gira), 4, 'X'))
    for p in o.data.polygons: p.use_smooth = True
    return _poe(o, col, m)
def barra(col, m, a, b, r, seg=12):
    a, b = Vector(a), Vector(b); bpy.ops.mesh.primitive_cylinder_add(vertices=seg, radius=r, depth=(b-a).length); o = bpy.context.object
    o.data.transform(Matrix.Translation((a+b)/2)@(b-a).to_track_quat('Z', 'Y').to_matrix().to_4x4())
    for p in o.data.polygons: p.use_smooth = len(p.vertices) == 4
    return _poe(o, col, m)
def faz(M, col=None):
    """Its pieces; `M`: the materials `couro`, `preto`, `cromo`."""
    q = math.degrees(math.atan2(.125, .388)); o = []
    # the seat, sinking to the back; the back, as leant as who sits, over the shoulders
    o.append(macio(col, M['couro'], (0, .205, .296), (.47, .46, .09), -4.5, .035))
    for z0, z1, w in ((.36, .60, .42), (.605, .86, .40)):
        z = (z0+z1)/2; d = .385+(z-.325)*.125/.388+.062; o.append(macio(col, M['couro'], (0, d, z), (w, .07, (z1-z0)*1.03), q, .03))
    o.append(barra(col, M['preto'], (0, .30, .23), (0, .46, .235), .02)); o.append(barra(col, M['preto'], (0, .46, .235), (0, .615, .72), .02))
    # the arms, on their posts
    for s in (-1, 1):
        o.append(macio(col, M['preto'], (s*.267, .262, .474), (.055, .32, .034), 1.7, .015, 5))
        o.append(barra(col, M['cromo'], (s*.267, .26, .462), (s*.267, .26, .245), .011)); o.append(barra(col, M['cromo'], (s*.267, .26, .245), (s*.10, .26, .232), .011))
    # the foot: a column and five legs on castors
    o.append(barra(col, M['cromo'], (0, .22, .075), (0, .22, .245), .025, 20))
    for k in range(5):
        a = math.radians(72*k+90); x, d = math.cos(a), math.sin(a); o.append(barra(col, M['preto'], (0, .22, .085), (.27*x, .22+.27*d, .058), .016)); o.append(barra(col, M['preto'], (.27*x-.022*d, .22+.27*d+.022*x, .026), (.27*x+.022*d, .22+.27*d-.022*x, .026), .025, 16))
    return o
