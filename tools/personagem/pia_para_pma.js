// MaxDevMod: o .pia (texto do SCS Blender Tools) convertido no .pma do jogo, sem as SCS Conversion Tools (sumiram na
// formatação do PC, 2026-12-19). O formato foi tirado dos pares .pia/.pma que já existiam; `--conferir` refaz todos
// eles e compara.
//
//   node pia_para_pma.js <base/model/westplay/pessoa> <anim> <saida.pma> <um .pma da mesma pessoa>
//   node pia_para_pma.js --conferir <base/model/westplay> <convertido/model/westplay>
//
// O .pma (versão 5): 84 bytes de cabeçalho (versão, quadros, ossos, 8 bytes do esqueleto, centro e raio, caixa,
// duração, onde começa cada parte), o tempo de cada quadro, o número de cada osso, e por quadro e osso: a rotação da
// escala, a rotação (w x y z), o lugar e a escala, em relação ao osso de cima.
const fs = require('fs'), path = require('path')

const floats = (text) => [...text.matchAll(/&([0-9a-f]{8})/g)].map((m) => Buffer.from(m[1], 'hex').readFloatBE(0))

function skeleton(file) {
  const text = fs.readFileSync(file, 'utf8')
  return [...text.matchAll(/Name:\s+"([^"]+)"\s+Parent:\s+"([^"]*)"/g)].map((m) => ({ name: m[1], parent: m[2] }))
}

function readPia(file) {
  const text = fs.readFileSync(file, 'utf8')
  const total = Number(text.match(/TotalTime:\s*([\d.]+)/)[1])
  const channels = text.split('BoneChannel {').slice(1).map((part) => {
    const [times, matrices] = part.split('Tag: "_MATRIX"')
    const all = floats(matrices), list = []
    for (let i = 0; i < all.length; i += 16) list.push(all.slice(i, i + 16))
    return { name: part.match(/Name:\s*"([^"]+)"/)[1], times: floats(times), matrices: list }
  })
  return { total, channels }
}

// Rows of the matrix are the axes (row vectors), the last one the place.
function split(m) {
  const scale = [0, 1, 2].map((r) => Math.hypot(m[r * 4], m[r * 4 + 1], m[r * 4 + 2]))
  const a = [0, 1, 2].map((r) => [0, 1, 2].map((c) => m[r * 4 + c] / (scale[r] || 1)))
  const [xx, xy, xz, yx, yy, yz, zx, zy, zz] = a.flat()
  const t = xx + yy + zz
  let w, x, y, z
  if (t > 0) {
    const s = Math.sqrt(t + 1) * 2
    ;[w, x, y, z] = [s / 4, (yz - zy) / s, (zx - xz) / s, (xy - yx) / s]
  } else if (xx > yy && xx > zz) {
    const s = Math.sqrt(1 + xx - yy - zz) * 2
    ;[w, x, y, z] = [(yz - zy) / s, s / 4, (xy + yx) / s, (xz + zx) / s]
  } else if (yy > zz) {
    const s = Math.sqrt(1 + yy - xx - zz) * 2
    ;[w, x, y, z] = [(zx - xz) / s, (xy + yx) / s, s / 4, (yz + zy) / s]
  } else {
    const s = Math.sqrt(1 + zz - xx - yy) * 2
    ;[w, x, y, z] = [(xy - yx) / s, (xz + zx) / s, (yz + zy) / s, s / 4]
  }
  const l = Math.hypot(w, x, y, z)
  return { rotation: [w / l, x / l, y / l, z / l], place: m.slice(12, 15), scale }
}

const product = (a, b) => {
  const out = Array(16).fill(0)
  for (let r = 0; r < 4; r++) for (let c = 0; c < 4; c++) for (let k = 0; k < 4; k++) out[r * 4 + c] += a[r * 4 + k] * b[k * 4 + c]
  return out
}

function convert(folder, anim, hash) {
  const pia = readPia(path.join(folder, 'anim', anim + '.pia'))
  const pis = fs.readdirSync(folder).find((f) => f.endsWith('_player.pis'))
  const bones = skeleton(path.join(folder, pis))
  const index = new Map(bones.map((b, i) => [b.name, i]))
  const channels = [...pia.channels].sort((a, b) => index.get(a.name) - index.get(b.name))
  const n = channels[0].matrices.length, k = channels.length
  const at = { times: 84, bones: 84 + n * 4, frames: 84 + n * 4 + k }
  const end = at.frames + n * k * 56
  const out = Buffer.alloc(end)
  ;[5, n, k].forEach((v, i) => out.writeUInt32LE(v, i * 4))
  hash.copy(out, 12)
  const least = [Infinity, Infinity, Infinity], most = [-Infinity, -Infinity, -Infinity]
  channels.forEach((c, i) => out.writeUInt8(index.get(c.name), at.bones + i))
  for (let f = 0; f < n; f++) {
    out.writeFloatLE(channels[0].times[f], at.times + f * 4)
    const world = new Map()
    channels.forEach((c, i) => {
      const { rotation, place, scale } = split(c.matrices[f])
      ;[1, 0, 0, 0, ...rotation, ...place, ...scale].forEach((v, j) => out.writeFloatLE(v, at.frames + (f * k + i) * 56 + j * 4))
      const above = world.get(bones[index.get(c.name)].parent)
      const m = above ? product(c.matrices[f], above) : c.matrices[f]
      world.set(c.name, m)
      for (let a = 0; a < 3; a++) (least[a] = Math.min(least[a], m[12 + a])), (most[a] = Math.max(most[a], m[12 + a]))
    })
  }
  const centre = least.map((v, a) => (v + most[a]) / 2)
  const radius = Math.hypot(...least.map((v, a) => (most[a] - v) / 2))
  ;[...centre, radius, ...least, ...most, pia.total].forEach((v, i) => out.writeFloatLE(v, 20 + i * 4))
  ;[at.times, at.bones, at.frames, end, end + n * 12].forEach((v, i) => out.writeInt32LE(v, 64 + i * 4))
  return out
}

/** How far two files are: header fields, the bones' list, and the worst place (m) and turn (degrees). */
function compare(a, b) {
  if (a.length !== b.length) return { same: false, why: `size ${a.length} / ${b.length}` }
  const n = a.readUInt32LE(4), k = a.readUInt32LE(8), start = a.readInt32LE(72)
  const head = [0, 4, 8, 12, 16, 64, 68, 72, 76, 80].every((o) => a.readUInt32LE(o) === b.readUInt32LE(o))
  const list = a.subarray(84 + n * 4, start).equals(b.subarray(84 + n * 4, start))
  let place = 0, turn = 0, box = 0, scale = 0, stretch = 0
  for (let i = 0; i < 11; i++) box = Math.max(box, Math.abs(a.readFloatLE(20 + i * 4) - b.readFloatLE(20 + i * 4)))
  for (let o = start; o < a.length; o += 56) {
    const q = (x, at) => [0, 1, 2, 3].map((i) => x.readFloatLE(o + at + i * 4))
    const p = q(a, 16), r = q(b, 16)
    const chord = Math.min(Math.hypot(...p.map((v, i) => v - r[i])), Math.hypot(...p.map((v, i) => v + r[i])))
    turn = Math.max(turn, (4 * Math.asin(Math.min(1, chord / 2)) * 180) / Math.PI)
    for (let i = 0; i < 3; i++) {
      place = Math.max(place, Math.abs(a.readFloatLE(o + 32 + i * 4) - b.readFloatLE(o + 32 + i * 4)))
      scale = Math.max(scale, Math.abs(a.readFloatLE(o + 44 + i * 4) - b.readFloatLE(o + 44 + i * 4)))
    }
    q(b, 0).forEach((v, i) => (stretch = Math.max(stretch, Math.abs(Math.abs(v) - (i ? 0 : 1)))))
  }
  return { same: head && list && place < 1e-5 && turn < 0.02 && scale < 1e-4, head, list, place, turn, scale, box, stretch }
}

module.exports = { convert, compare, readPia, skeleton }
if (require.main === module) {
  const [first, ...rest] = process.argv.slice(2)
  if (first === '--conferir') {
    const [base, made] = rest
    let good = 0, bad = 0
    for (const person of fs.readdirSync(base)) {
      const from = path.join(base, person, 'anim'), to = path.join(made, person, 'anim')
      if (!fs.existsSync(from) || !fs.existsSync(to)) continue
      for (const file of fs.readdirSync(from).filter((f) => f.endsWith('.pia'))) {
        const theirs = path.join(to, file.replace('.pia', '.pma'))
        if (!fs.existsSync(theirs)) continue
        const real = fs.readFileSync(theirs)
        const r = compare(convert(path.join(base, person), file.slice(0, -4), real.subarray(12, 20)), real)
        r.same ? good++ : (bad++, console.log(person, file, JSON.stringify(r)))
      }
    }
    console.log(`iguais: ${good}, diferentes: ${bad}`)
  } else {
    const [anim, out, like] = rest
    fs.writeFileSync(out, convert(first, anim, fs.readFileSync(like).subarray(12, 20)))
    console.log('feito', out)
  }
}
