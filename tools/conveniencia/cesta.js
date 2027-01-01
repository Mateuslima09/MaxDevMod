// The shop's basket as the mod keeps it: `crates/setup/assets/basket.bin` (places, normals, texture places, triangles, as `chair.bin`).
// Its space: metres, +x the right of who carries it, +y up, -z ahead; the origin the middle of its handle.
// (Hung `OUT` to the right of the hand, clear of the leg.) Its light is in its texture
// place: across from dark to bright, plastic above and the grip below (`setup/room.rs`).
//   node tools/conveniencia/cesta.js
const fs = require('fs'), V = [], I = [];
const sub = (a, b) => a.map((v, i) => v - b[i]), cross = (a, b) => [a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]];
const dot = (a, b) => a[0]*b[0]+a[1]*b[1]+a[2]*b[2], one = a => { const l = Math.hypot(...a); return a.map(v => v/l); }, add = (a, b, k = 1) => a.map((v, i) => v+b[i]*k);
const FLOOR = -.405, RIM = -.20, OUT = .075, LIGHT = one([.35, .85, .4]);
function face(p, mid, dark, grip) {
  let n = one(cross(sub(p[1], p[0]), sub(p[2], p[0]))); const c = p.reduce((a, b) => add(a, b)).map(v => v/4);
  if (dot(n, sub(c, mid)) < 0) { p = [...p].reverse(); n = n.map(v => -v); }
  const at = V.length;
  for (const q of p) {
    const low = grip ? 1 : .55+.45*Math.min(1, Math.max(0, (q[1]-FLOOR)/(RIM-FLOOR)));
    const s = Math.min(1, Math.max(0, (.30+.35*(n[1]*.5+.5)+.45*Math.max(0, dot(n, LIGHT)))*low*dark));
    V.push([...q, ...n, (.5+15*s)/16, grip ? .75 : .25]);
  }
  I.push(at, at+1, at+2, at, at+2, at+3);
}
// a bar from a to b, `w` across `side` and `t` the other way
function bar(a, b, side, w, t, dark = 1, grip = false) {
  const d = one(sub(b, a)), s = one(add(side, d, -dot(side, d))), u = cross(d, s), mid = add(a, b).map(v => v/2);
  const k = (p, i) => add(add(p, s, (i === 0 || i === 3 ? -1 : 1)*w/2), u, (i < 2 ? -1 : 1)*t/2);
  const A = [0, 1, 2, 3].map(i => k(a, i)), B = [0, 1, 2, 3].map(i => k(b, i));
  for (let i = 0; i < 4; i++) face([A[i], A[(i+1)%4], B[(i+1)%4], B[i]], mid, dark, grip);
  face(A, mid, dark, grip); face(B, mid, dark, grip);
}
const half = y => { const f = (y-FLOOR)/(RIM-FLOOR); return [.095+.027*f, .165+.035*f]; };
const corner = (y, i) => { const [x, z] = half(y); return [[-x, -z], [x, -z], [x, z], [-x, z]].map(([a, b]) => [a+OUT, y, b])[i%4]; };
const ring = (y, h, t) => { for (let i = 0; i < 4; i++) bar(corner(y, i), corner(y, i+1), [0, 1, 0], h, t); };
ring(RIM-.008, .022, .012); ring(RIM-.032, .006, .010); ring(FLOOR+.012, .024, .005);
for (const y of [.055, .088, .121, .150]) ring(FLOOR+y, .010, .004);
// its ribs
for (let i = 0; i < 4; i++) {
  const n = i%2 ? 13 : 8, a0 = corner(FLOOR+.004, i), a1 = corner(FLOOR+.004, i+1), b0 = corner(RIM-.01, i), b1 = corner(RIM-.01, i+1);
  for (let k = 0; k <= n; k++) { const at = (p, q) => add(p, sub(q, p), k/n); bar(at(a0, a1), at(b0, b1), sub(a1, a0), k%n ? .008 : .016, .005); }
}
// its floor
{ const [x, z] = half(FLOOR); bar([OUT, FLOOR+.003, -z], [OUT, FLOOR+.003, z], [1, 0, 0], 2*x, .006, 1.25); }
// the handle: up from the ends, along the hand
for (const s of [-1, 1]) {
  const p = [[OUT, RIM-.01, s*.203], [OUT, RIM+.06, s*.196], [.026, -.055, s*.135], [.007, -.012, s*.088], [0, 0, s*.062]];
  for (let i = 0; i < 4; i++) bar(p[i], p[i+1], [1, 0, 0], .018, .010);
}
for (let k = 0; k < 8; k++) { const a = Math.PI*(k+.5)/8*2, r = .0125, w = 2*r*Math.tan(Math.PI/8), c = [Math.cos(a)*r, Math.sin(a)*r], t = [-Math.sin(a)*w/2, Math.cos(a)*w/2];
  face([[c[0]-t[0], c[1]-t[1], -.066], [c[0]+t[0], c[1]+t[1], -.066], [c[0]+t[0], c[1]+t[1], .066], [c[0]-t[0], c[1]-t[1], .066]], [0, 0, 0], 1, true); }
const out = Buffer.alloc(8+V.length*32+I.length*2); out.writeUInt32LE(V.length, 0); out.writeUInt32LE(I.length, 4);
V.flat().forEach((v, i) => out.writeFloatLE(v, 8+i*4));
// (its triangles turned as `chair.bin`'s are)
for (let i = 0; i < I.length; i += 3) [I[i], I[i+2], I[i+1]].forEach((v, k) => out.writeUInt16LE(v, 8+V.length*32+(i+k)*2));
fs.writeFileSync(__dirname+'/../../crates/setup/assets/basket.bin', out); console.log(V.length, I.length/3);
