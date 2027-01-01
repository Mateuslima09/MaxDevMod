// Generates a natural, relaxed lying-down-on-bed animation (`anim/lie.pma`) for every MaxDevMod character
// directly from each character's own `.pmg` skeleton and `anim/idle.pma` standing rest frame.
//
// Pose: reclined comfortably on the mattress (+y up, -z facing the TV, +z headboard), upper back & head
// propped on the pillow looking toward the TV, arms relaxed at sides, knees softly bent, heels/boots
// resting cleanly above the mattress surface (y >= 0), with a smooth 4-second (120-frame) breathing loop
// and zero standing sway.
//
// Usage: node tools/personagem/gerar_deitado.js

const fs = require('fs')
const path = require('path')

const BASE_DIR = path.join(process.env.LOCALAPPDATA, 'WestPlay', 'personagem', 'model', 'westplay')
const PEOPLE = [
  ['tatuado', 'wt'],
  ['woman', 'wm'],
  ['cowboy', 'wc'],
  ['chapeu', 'wh'],
  ['gordinho', 'wg'],
  ['obra', 'wo'],
  ['maxdevmod', 'wx'],
  ['base', 'wb'],
]

const FRAMES = 120
const FPS = 30
const ALPH = '\x00' + '0123456789abcdefghijklmnopqrstuvwxyz_'

function decodeToken(v) {
  let s = ''
  let n = v
  while (n > 0n) {
    s += ALPH[Number(n % 38n)] || '?'
    n /= 38n
  }
  return s
}

function ident4() {
  return new Float64Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1])
}

function mul4(a, b) {
  const o = new Float64Array(16)
  for (let r = 0; r < 4; r++) {
    for (let c = 0; c < 4; c++) {
      let s = 0
      for (let k = 0; k < 4; k++) s += a[r * 4 + k] * b[k * 4 + c]
      o[r * 4 + c] = s
    }
  }
  return o
}

function invRigid4(m) {
  // General affine inverse (supports non-uniform scale just in case)
  const a00 = m[0], a01 = m[1], a02 = m[2], tx = m[3]
  const a10 = m[4], a11 = m[5], a12 = m[6], ty = m[7]
  const a20 = m[8], a21 = m[9], a22 = m[10], tz = m[11]
  const c00 = a11 * a22 - a12 * a21
  const c01 = a12 * a20 - a10 * a22
  const c02 = a10 * a21 - a11 * a20
  const det = a00 * c00 + a01 * c01 + a02 * c02
  const invDet = 1 / (det || 1)
  const r00 = c00 * invDet
  const r01 = (a02 * a21 - a01 * a22) * invDet
  const r02 = (a01 * a12 - a02 * a11) * invDet
  const r10 = c01 * invDet
  const r11 = (a00 * a22 - a02 * a20) * invDet
  const r12 = (a02 * a10 - a00 * a12) * invDet
  const r20 = c02 * invDet
  const r21 = (a01 * a20 - a00 * a21) * invDet
  const r22 = (a00 * a11 - a01 * a10) * invDet
  return new Float64Array([
    r00, r01, r02, -(r00 * tx + r01 * ty + r02 * tz),
    r10, r11, r12, -(r10 * tx + r11 * ty + r12 * tz),
    r20, r21, r22, -(r20 * tx + r21 * ty + r22 * tz),
    0, 0, 0, 1,
  ])
}

function rotAxis3(ax, ay, az, deg) {
  const rad = (deg * Math.PI) / 180
  const len = Math.hypot(ax, ay, az) || 1
  const x = ax / len, y = ay / len, z = az / len
  const c = Math.cos(rad), s = Math.sin(rad), t = 1 - c
  return [
    t * x * x + c, t * x * y - s * z, t * x * z + s * y,
    t * x * y + s * z, t * y * y + c, t * y * z - s * x,
    t * x * z - s * y, t * y * z + s * x, t * z * z + c,
  ]
}

function rotAboutPoint4(R, px, py, pz) {
  const rx = R[0] * px + R[1] * py + R[2] * pz
  const ry = R[3] * px + R[4] * py + R[5] * pz
  const rz = R[6] * px + R[7] * py + R[8] * pz
  return new Float64Array([
    R[0], R[1], R[2], px - rx,
    R[3], R[4], R[5], py - ry,
    R[6], R[7], R[8], pz - rz,
    0, 0, 0, 1,
  ])
}

function pmaLocalMat(buf, off) {
  const w = buf.readFloatLE(off + 16), x = buf.readFloatLE(off + 20), y = buf.readFloatLE(off + 24), z = buf.readFloatLE(off + 28)
  const px = buf.readFloatLE(off + 32), py = buf.readFloatLE(off + 36), pz = buf.readFloatLE(off + 40)
  const sx = buf.readFloatLE(off + 44), sy = buf.readFloatLE(off + 48), sz = buf.readFloatLE(off + 52)
  const m = new Float64Array(16)
  m[0] = (1 - 2 * (y * y + z * z)) * sx; m[1] = 2 * (x * y - w * z) * sy;     m[2] = 2 * (x * z + w * y) * sz;     m[3] = px
  m[4] = 2 * (x * y + w * z) * sx;       m[5] = (1 - 2 * (x * x + z * z)) * sy; m[6] = 2 * (y * z - w * x) * sz;     m[7] = py
  m[8] = 2 * (x * z - w * y) * sx;       m[9] = 2 * (y * z + w * x) * sy;     m[10] = (1 - 2 * (x * x + y * y)) * sz; m[11] = pz
  m[12] = 0; m[13] = 0; m[14] = 0; m[15] = 1
  return m
}

// Decompose column-vector 4x4 L into (quat[w,x,y,z], pos[3], scale[3]) matching outros.py's `quat(L[:3,:3].T)`
function matToPma(L) {
  // Column scales
  const sx = Math.hypot(L[0], L[4], L[8]) || 1
  const sy = Math.hypot(L[1], L[5], L[9]) || 1
  const sz = Math.hypot(L[2], L[6], L[10]) || 1
  // Normalized rotation columns -> transpose rows (matching `outros.py` `quat(L[:3,:3].T)`)
  const xx = L[0] / sx, xy = L[4] / sx, xz = L[8] / sx
  const yx = L[1] / sy, yy = L[5] / sy, yz = L[9] / sy
  const zx = L[2] / sz, zy = L[6] / sz, zz = L[10] / sz
  const t = xx + yy + zz
  let w, x, y, z
  if (t > 0) {
    const k = Math.sqrt(t + 1) * 2
    w = k / 4; x = (yz - zy) / k; y = (zx - xz) / k; z = (xy - yx) / k
  } else if (xx > yy && xx > zz) {
    const k = Math.sqrt(1 + xx - yy - zz) * 2
    w = (yz - zy) / k; x = k / 4; y = (xy + yx) / k; z = (xz + zx) / k
  } else if (yy > zz) {
    const k = Math.sqrt(1 + yy - xx - zz) * 2
    w = (zx - xz) / k; x = (xy + yx) / k; y = k / 4; z = (yz + zy) / k
  } else {
    const k = Math.sqrt(1 + zz - xx - yy) * 2
    w = (xy - yx) / k; x = (xz + zx) / k; y = (yz + zy) / k; z = k / 4
  }
  const len = Math.hypot(w, x, y, z) || 1
  return {
    q: [w / len, x / len, y / len, z / len],
    p: [L[3], L[7], L[11]],
    s: [sx, sy, sz],
  }
}

function generateFor(dir, pfx) {
  const personDir = path.join(BASE_DIR, dir)
  const pmgPath = path.join(personDir, `${pfx}_player.pmg`)
  const idlePath = path.join(personDir, 'anim', 'idle.pma')
  if (!fs.existsSync(pmgPath) || !fs.existsSync(idlePath)) {
    console.log(`skip ${pfx}: missing files`)
    return
  }

  const pmg = fs.readFileSync(pmgPath)
  const numBones = pmg.readUInt32LE(12)
  const bonesOff = pmg.readUInt32LE(72)
  const bones = []
  const byName = new Map()
  for (let i = 0; i < numBones; i++) {
    const o = bonesOff + i * 200
    const name = decodeToken(pmg.readBigUInt64LE(o))
    const parent = pmg.readInt8(o + 196)
    bones.push({ i, name, parent, desc: [] })
    byName.set(name, i)
  }
  for (let i = 0; i < numBones; i++) {
    let cur = i
    while (cur >= 0) {
      bones[cur].desc.push(i)
      cur = bones[cur].parent
    }
  }

  const idle = fs.readFileSync(idlePath)
  const k = idle.readUInt32LE(8)
  const hash = idle.subarray(12, 20)
  const bOff = idle.readInt32LE(68)
  const fOff = idle.readInt32LE(72)
  const boneList = Array.from(idle.subarray(bOff, bOff + k))
  const chMap = new Map()
  boneList.forEach((bi, ci) => chMap.set(bi, ci))

  // Base standing pose from idle.pma frame 0
  const baseL = new Array(numBones)
  const baseW = new Array(numBones)
  for (let i = 0; i < numBones; i++) {
    baseL[i] = chMap.has(i) ? pmaLocalMat(idle, fOff + chMap.get(i) * 56) : ident4()
    const p = bones[i].parent
    baseW[i] = p >= 0 ? mul4(baseW[p], baseL[i]) : new Float64Array(baseL[i])
  }

  // Normalize standing pose horizontally so hips start centered at x=0, z=0
  const hipsIdx = byName.get('hips')
  const hips0 = [baseW[hipsIdx][3], baseW[hipsIdx][7], baseW[hipsIdx][11]]

  function buildPose(breath) {
    // Deep copy base world matrices
    const W = baseW.map((m) => new Float64Array(m))
    const rotate = (name, ax, ay, az, deg, pivotName) => {
      const idx = byName.get(name)
      if (idx === undefined) return
      const pidx = pivotName !== undefined ? byName.get(pivotName) : idx
      const pm = W[pidx]
      const T = rotAboutPoint4(rotAxis3(ax, ay, az, deg), pm[3], pm[7], pm[11])
      for (const d of bones[idx].desc) {
        W[d] = mul4(T, W[d])
      }
    }

    // 1. Recline entire body onto the mattress: +84 deg around +X puts head toward +Z (headboard) and feet toward -Z (TV).
    rotate('hips', 1, 0, 0, 84)

    // 2. Prop upper back, neck, and head comfortably up on the pillow so he looks naturally at the TV.
    // Along +Z (head side), R_x(-deg) lifts +Z UP toward +Y!
    rotate('spine', 1, 0, 0, -4 - 0.3 * breath)
    rotate('spine1', 1, 0, 0, -7 - 0.7 * breath)
    rotate('spine2', 1, 0, 0, -10 - 0.8 * breath)
    rotate('neck', 1, 0, 0, -13 + 0.6 * breath)
    rotate('head', 1, 0, 0, -14 + 0.5 * breath)

    // 3. Relax legs gently on top of the mattress: along -Z (feet side), R_x(+deg) lifts -Z UP (+Y), R_x(-deg) bends DOWN (-Y).
    rotate('l_upleg', 1, 0, 0, 12)
    rotate('r_upleg', 1, 0, 0, 9)
    // Gentle outward spread & relaxed turnout (l is -x, r is +x; around +Y, +deg swings -Z toward -X!)
    rotate('l_upleg', 0, 1, 0, 6)
    rotate('r_upleg', 0, 1, 0, -7)
    rotate('l_upleg', 0, 0, 1, 6)
    rotate('r_upleg', 0, 0, 1, -7)
    // Soft knee bend downward so calves/heels rest naturally on the mattress
    rotate('l_leg', 1, 0, 0, -16)
    rotate('r_leg', 1, 0, 0, -12)
    // Relaxed ankles/boots (pointing comfortably forward/upward with soft outward roll, not rigid 90 deg standing)
    rotate('l_foot', 1, 0, 0, -24)
    rotate('r_foot', 1, 0, 0, -28)
    rotate('l_foot', 0, 0, 1, 10)
    rotate('r_foot', 0, 0, 1, -12)

    // 4. Relax arms naturally on the mattress: after torso recline, arms point roughly along -Z (towards feet).
    // Around +Y: R_y(-deg) * (0,0,-1) = (+sin,0,-cos) -> pushes toward +X (right)! R_y(+deg) pushes toward -X (left)!
    rotate('l_shoulder', 0, 1, 0, 4)
    rotate('r_shoulder', 0, 1, 0, -4)
    rotate('l_arm', 0, 1, 0, 14)
    rotate('r_arm', 0, 1, 0, -15)
    // Slightly angle arms forward (+X lifts -Z up) so elbows rest gently ON the mattress (not sinking below back)
    rotate('l_arm', 1, 0, 0, 6 + 0.3 * breath)
    rotate('r_arm', 1, 0, 0, 9 + 0.4 * breath)
    // Gentle relaxed elbow bend (left resting on mattress beside thigh, right resting relaxed slightly toward waist)
    rotate('l_forearm', 1, 0, 0, 12)
    rotate('l_forearm', 0, 1, 0, -10)
    rotate('r_forearm', 1, 0, 0, 22)
    rotate('r_forearm', 0, 1, 0, 22)
    // Soft wrist settle
    rotate('l_hand', 1, 0, 0, -6)
    rotate('r_hand', 1, 0, 0, -8)

    return W
  }

  // Measure reference pose (breath = 0) to position body cleanly ON TOP of y=0 (mattress top) and centered in X/Z
  const Wref = buildPose(0)
  const checkBones = ['hips', 'spine', 'spine1', 'spine2', 'l_arm', 'r_arm', 'l_forearm', 'r_forearm', 'l_hand', 'r_hand', 'l_upleg', 'r_upleg', 'l_leg', 'r_leg', 'l_foot', 'r_foot', 'l_toe', 'r_toe']
  let minY = Infinity
  for (const nm of checkBones) {
    const idx = byName.get(nm)
    if (idx !== undefined) minY = Math.min(minY, Wref[idx][7])
  }
  const refHips = Wref[hipsIdx]
  // Shift so lowest bone (back/hips/heels/elbows) sits 0.13m above y=0 (mattress surface) — guaranteeing boots, calves & back never clip!
  const shiftX = -refHips[3]
  const shiftY = 0.13 - minY
  const shiftZ = -refHips[11]

  // Generate all 120 frames with exact seamless loop & quaternion sign continuity
  const atTimes = 84
  const atBones = atTimes + FRAMES * 4
  const atFrames = atBones + k
  const totalBytes = atFrames + FRAMES * k * 56
  const out = Buffer.alloc(totalBytes)
  out.writeUInt32LE(5, 0)
  out.writeUInt32LE(FRAMES, 4)
  out.writeUInt32LE(k, 8)
  hash.copy(out, 12)
  boneList.forEach((bi, ci) => out.writeUInt8(bi, atBones + ci))

  const prevQ = new Array(k).fill(null)
  const least = [Infinity, Infinity, Infinity]
  const most = [-Infinity, -Infinity, -Infinity]
  let maxErr = 0

  for (let f = 0; f < FRAMES; f++) {
    out.writeFloatLE(1 / FPS, atTimes + f * 4)
    const breath = Math.sin((2 * Math.PI * f) / FRAMES)
    const W = buildPose(breath)
    for (let i = 0; i < numBones; i++) {
      W[i][3] += shiftX
      W[i][7] += shiftY
      W[i][11] += shiftZ
    }
    for (let ci = 0; ci < k; ci++) {
      const bi = boneList[ci]
      const p = bones[bi].parent
      const L = p >= 0 ? mul4(invRigid4(W[p]), W[bi]) : W[bi]
      const { q, p: pos, s } = matToPma(L)
      if (prevQ[ci]) {
        const dot = q[0] * prevQ[ci][0] + q[1] * prevQ[ci][1] + q[2] * prevQ[ci][2] + q[3] * prevQ[ci][3]
        if (dot < 0) {
          q[0] = -q[0]; q[1] = -q[1]; q[2] = -q[2]; q[3] = -q[3]
        }
      }
      prevQ[ci] = q
      const o = atFrames + (f * k + ci) * 56
      const vals = [1, 0, 0, 0, q[0], q[1], q[2], q[3], pos[0], pos[1], pos[2], s[0], s[1], s[2]]
      for (let j = 0; j < 14; j++) out.writeFloatLE(vals[j], o + j * 4)
    }
    // Verify roundtrip FK on frame 0 and track bounding box
    const Y = new Array(numBones)
    for (let i = 0; i < numBones; i++) {
      const L = chMap.has(i) ? pmaLocalMat(out, atFrames + (f * k + chMap.get(i)) * 56) : baseL[i]
      const p = bones[i].parent
      Y[i] = p >= 0 ? mul4(Y[p], L) : L
      for (let a = 0; a < 3; a++) {
        const v = Y[i][a * 4 + 3]
        least[a] = Math.min(least[a], v)
        most[a] = Math.max(most[a], v)
      }
      if (f === 0) {
        const err = Math.hypot(Y[i][3] - W[i][3], Y[i][7] - W[i][7], Y[i][11] - W[i][11])
        if (err > maxErr) maxErr = err
      }
    }
  }

  const centre = [0, 1, 2].map((a) => (least[a] + most[a]) / 2)
  const radius = Math.hypot(most[0] - centre[0], most[1] - centre[1], most[2] - centre[2])
  const headerFloats = [...centre, radius, ...least, ...most, FRAMES / FPS]
  headerFloats.forEach((v, i) => out.writeFloatLE(v, 20 + i * 4))
  ;[atTimes, atBones, atFrames, totalBytes, totalBytes + FRAMES * 12].forEach((v, i) => out.writeInt32LE(v, 64 + i * 4))

  const outPath = path.join(personDir, 'anim', 'lie.pma')
  fs.writeFileSync(outPath, out)

  // Print key bone coordinates on frame 0 for bed placement math!
  const W0 = buildPose(0)
  for (let i = 0; i < numBones; i++) { W0[i][3] += shiftX; W0[i][7] += shiftY; W0[i][11] += shiftZ }
  const pt = (nm) => {
    const m = W0[byName.get(nm)]
    return `(${m[3].toFixed(2)},${m[7].toFixed(2)},${m[11].toFixed(2)})`
  }
  console.log(
    `${pfx}: wrote lie.pma (${totalBytes} B, err=${(maxErr * 1000).toFixed(2)}mm) | ` +
    `head=${pt('head')} spine2=${pt('spine2')} hips=${pt('hips')} l_foot=${pt('l_foot')} l_toe=${pt('l_toe')} minY=${least[1].toFixed(2)}`
  )
}

for (const [dir, pfx] of PEOPLE) {
  generateFor(dir, pfx)
}
