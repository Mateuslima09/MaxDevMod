//! Mapa Vivo, fase 1: a sonda (docs/gps/ESTUDO.md, owner 2026-11-30: "pode ler a memória"). Finds, in the running
//! game, where it keeps the map it loaded (the protected map mods' too: ModFy opens them only in memory) and writes
//! what it found to `Documents\WestPlay\logs\mapa-vivo-sonda.txt`, for the map to be built from it later:
//!
//! 1. the game's classes, by their RTTI (each object's vtable leads to its class's name: `road_item_t`,
//!    `prefab_item_t`…), those of the map listed;
//! 2. the game's core object (the navigator's owner, found as `navigation` finds it) and the arrays in it, and in
//!    the objects it points to, sorted by what they hold: the map's node table (nodes as the route's are laid
//!    out: a rotation quaternion at `+0x10`, an id at `+0x30`) and arrays of map items, by class;
//! 3. the node table checked against the route's own nodes (the waypoints and the next node ahead);
//! 4. nodes and items written out, each 8 bytes with what they are (a pointer to a node of the table, to an
//!    object of a class, to text; a token; the numbers), for the fields to be worked out from.
//!
//! Only reads, with `ReadProcessMemory` (a page gone meanwhile fails, it doesn't crash), on a thread of its own,
//! once per game session, and calls nothing of the game's; never under TruckersMP. The map's read and written
//! (fase 2, `mapa_vivo_dump`) every session: it's what the app's Mapa Vivo is built from. Only the report of what was
//! found (`logs\mapa-vivo-sonda-5.txt`, steps 5 to 7) is the probe, behind its switch on the Launcher's admin screen
//! (off by default, owner 2026-12-09; before, all of it ran only with the file `Documents\WestPlay\mapa_vivo_sonda.txt`).

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use windows::Win32::System::LibraryLoader::GetModuleHandleW;

use crate::job_market::{safe_read, safe_read_bytes, valid_ptr};
use crate::log;
use crate::navigation::Image;

/// Frames after which a try is made (about 30 s, 90 s, 3, 6 and 12 min of play at 60 fps): the map must be loaded. They
/// count from the game's start, its menu and loading too, so the first may come too soon: it's then made again.
const TRIES_AT: [u64; 5] = [1_800, 5_400, 10_800, 21_600, 43_200];
/// The fewest nodes a node table has (a DLC-less ETS2 has hundreds of thousands).
const MIN_NODES: u64 = 5_000;
const MAX_COUNT: u64 = 50_000_000;
/// How far into the core object, and into each object it points to, arrays are looked for.
const CORE_SPAN: usize = 0x4000;
const CHILD_SPAN: usize = 0x800;
/// Elements of an array looked at to say what it holds.
const SAMPLE: usize = 48;

static FRAMES: AtomicU64 = AtomicU64::new(0);
/// 0: not yet; 1: running; 2: done (found or gave up).
static STATE: AtomicU32 = AtomicU32::new(0);

/// Called at the end of every frame (on the game's main thread): starts the probe when its time comes.
pub fn on_frame_end() {
    let state = STATE.load(Ordering::Relaxed);
    if state != 0 {
        return;
    }
    let frame = FRAMES.fetch_add(1, Ordering::Relaxed) + 1;
    if !TRIES_AT.contains(&frame) {
        return;
    }
    if crate::truckersmp::loaded() {
        STATE.store(2, Ordering::Relaxed);
        return;
    }
    STATE.store(1, Ordering::Relaxed);
    let last = frame == TRIES_AT[TRIES_AT.len() - 1];
    let _ = std::thread::Builder::new().name("westplay-mapa-vivo".into()).spawn(move || {
        let started = std::time::Instant::now();
        // SAFETY: in the game's process; only reads, each through ReadProcessMemory.
        let (report, found) = unsafe { probe() };
        let report = format!("{report}\n(sonda em {:.1} s, quadro {frame})\n", started.elapsed().as_secs_f32());
        // A try that found no node table (still in the menu, map loading) leaves the next try to come.
        if found || last {
            if crate::probes::on(crate::probes::Probe::MapaVivo) {
                let path = crate::log::log_dir().join("mapa-vivo-sonda-5.txt");
                let _ = std::fs::write(&path, report);
                log!("mapa vivo: sonda escrita em {} (tabela de nós {})", path.display(), if found { "achada" } else { "não achada" });
            } else if !found {
                log!("mapa vivo: tabela de nós não achada nesta sessão");
            }
            STATE.store(2, Ordering::Relaxed);
        } else {
            STATE.store(0, Ordering::Relaxed);
        }
    });
}

/// Whether a map written by `mapa_vivo_dump` has any road (`R` lines).
fn has_roads(text: &str) -> bool {
    text.lines().any(|line| line.starts_with("R\t"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_map_read_before_its_loaded_has_no_roads() {
        assert!(!super::has_roads("# MaxDevMod mapa vivo 1\n"));
        assert!(!super::has_roads("# MaxDevMod mapa vivo 1\nN\t1\t0\t0\t0\n"));
        assert!(super::has_roads("# MaxDevMod mapa vivo 1\nN\t1\t0\t0\t0\nR\t9\t0\t1\t2\n"));
    }
}

/// Classes by their vtable (only classes of interest kept for naming; all counted).
struct Classes {
    by_vtable: HashMap<usize, String>,
}

impl Classes {
    fn of(&self, object: usize) -> Option<&str> {
        let vtable = safe_read::<usize>(object)?;
        self.by_vtable.get(&vtable).map(String::as_str)
    }
}

/// Every class with RTTI in the game's executable, by its vtable: in `.rdata`, a vtable is preceded by a pointer to
/// its CompleteObjectLocator (signature 1 on x64, its own RVA at `+0x14`), which names the TypeDescriptor
/// (`+0x0C`, an RVA), whose name (`.?AVroad_item_t@prism@@`) is at `+0x10`.
fn classes(image: &Image) -> Classes {
    let (start, len) = image.constants_range();
    let base = image.base();
    let mut by_vtable = HashMap::new();
    let mut names: HashMap<u32, String> = HashMap::new();
    let mut at = start;
    while at + 16 <= start + len {
        let Some(col) = safe_read::<usize>(at) else { break };
        if image.in_constants(col)
            && safe_read::<u32>(col) == Some(1)
            && safe_read::<u32>(col + 0x14).is_some_and(|own| base + own as usize == col)
            && let Some(td) = safe_read::<u32>(col + 0x0c)
        {
            let name = names.entry(td).or_insert_with(|| {
                let mut buf = [0u8; 96];
                let got = safe_read_bytes(base + td as usize + 0x10, &mut buf).unwrap_or(0);
                let end = buf[..got].iter().position(|&b| b == 0).unwrap_or(got);
                String::from_utf8_lossy(&buf[..end]).into_owned()
            });
            if name.starts_with(".?A") {
                by_vtable.insert(at + 8, clean(name));
            }
        }
        at += 8;
    }
    Classes { by_vtable }
}

/// `.?AVroad_item_t@prism@@` → `prism::road_item_t`.
fn clean(name: &str) -> String {
    let inner = name.trim_start_matches(".?AV").trim_start_matches(".?AU").trim_end_matches("@@");
    let mut parts: Vec<&str> = inner.split('@').filter(|p| !p.is_empty()).collect();
    parts.reverse();
    parts.join("::")
}

/// Whether a class is of the map (worth listing).
fn of_the_map(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    ["item", "node", "road", "prefab", "sector", "city", "company", "ferry", "map", "navig", "overlay", "curve"]
        .iter()
        .any(|w| n.contains(w))
}

/// A map node as the route's are laid out: its rotation a unit quaternion at `+0x10`, its id at `+0x30`.
fn looks_like_node(object: usize) -> bool {
    let mut b = [0u8; 0x38];
    if safe_read_bytes(object, &mut b) != Some(b.len()) {
        return false;
    }
    let f = |i: usize| f32::from_le_bytes(b[i..i + 4].try_into().unwrap());
    let q = [f(0x10), f(0x14), f(0x18), f(0x1c)];
    let norm = q.iter().map(|v| v * v).sum::<f32>();
    let uid = u64::from_le_bytes(b[0x30..0x38].try_into().unwrap());
    q.iter().all(|v| v.is_finite()) && (norm - 1.0).abs() < 0.02 && uid != 0
}

/// An array (`array_t`: data at `+0x08`, count at `+0x10`) found, and what it holds.
struct Found {
    at: String,
    data: usize,
    count: u64,
    nodes: usize,
    classes: BTreeMap<String, usize>,
}

fn look_at_array(at: String, object: usize, classes: &Classes) -> Option<Found> {
    let data = safe_read::<usize>(object + 8)?;
    let count = safe_read::<u64>(object + 16)?;
    if !valid_ptr(data) || !(100..=MAX_COUNT).contains(&count) {
        return None;
    }
    let n = (count as usize).min(SAMPLE);
    let mut raw = vec![0u8; n * 8];
    if safe_read_bytes(data, &mut raw) != Some(raw.len()) {
        return None;
    }
    let elements: Vec<usize> = raw.chunks_exact(8).map(|c| usize::from_le_bytes(c.try_into().unwrap())).collect();
    if !elements.iter().all(|&e| valid_ptr(e)) {
        return None;
    }
    let nodes = elements.iter().filter(|&&e| looks_like_node(e)).count();
    let mut by_class = BTreeMap::new();
    for &e in &elements {
        if let Some(name) = classes.of(e) {
            *by_class.entry(name.to_owned()).or_insert(0) += 1;
        }
    }
    (nodes > 0 || !by_class.is_empty()).then_some(Found { at, data, count, nodes, classes: by_class })
}

/// The SCS token (`token_t`) a number may be: up to 12 characters of `0-9 a-z _`, 38 to the power of each place.
fn token(value: u64) -> Option<String> {
    const CHARS: &[u8] = b"\x000123456789abcdefghijklmnopqrstuvwxyz_";
    if value == 0 {
        return None;
    }
    let (mut v, mut out) = (value, String::new());
    while v > 0 {
        let i = (v % 38) as usize;
        if i == 0 {
            return None;
        }
        out.push(CHARS[i] as char);
        v /= 38;
    }
    (2..=12).contains(&out.len()).then_some(out)
}

/// Readable text at `at` (a C string), if it is.
fn text_at(at: usize) -> Option<String> {
    let mut b = [0u8; 48];
    let got = safe_read_bytes(at, &mut b)?;
    let end = b[..got].iter().position(|&c| c == 0)?;
    (end >= 3 && b[..end].iter().all(|c| (0x20..0x7f).contains(c))).then(|| String::from_utf8_lossy(&b[..end]).into_owned())
}

/// `len` bytes at `object`, 8 at a time, with what each could be.
fn dump(out: &mut String, object: usize, len: usize, classes: &Classes, nodes: &HashMap<usize, usize>) {
    let mut b = vec![0u8; len];
    let got = safe_read_bytes(object, &mut b).unwrap_or(0);
    for at in (0..got.saturating_sub(7)).step_by(8) {
        let q = u64::from_le_bytes(b[at..at + 8].try_into().unwrap());
        let lo = u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
        let hi = u32::from_le_bytes(b[at + 4..at + 8].try_into().unwrap());
        let (flo, fhi) = (f32::from_bits(lo), f32::from_bits(hi));
        let mut what = String::new();
        let p = q as usize;
        if let Some(i) = nodes.get(&p) {
            let _ = write!(what, "-> nó #{i}");
        } else if valid_ptr(p) {
            if let Some(c) = classes.of(p) {
                let _ = write!(what, "-> objeto {c}");
            } else if let Some(t) = text_at(p) {
                let _ = write!(what, "-> texto \"{t}\"");
            } else if safe_read::<u8>(p).is_some() {
                what.push_str("-> ponteiro");
            }
        }
        if what.is_empty() {
            if let Some(t) = token(q) {
                let _ = write!(what, "token \"{t}\"  ");
            }
            let _ = write!(what, "i32 {} {}  ", lo as i32, hi as i32);
            let pos = |v: u32| v as i32 as f64 / 256.0;
            let _ = write!(what, "/256 {:.2} {:.2}  ", pos(lo), pos(hi));
            if flo.is_finite() && fhi.is_finite() && (flo.abs() < 1e7 && fhi.abs() < 1e7) {
                let _ = write!(what, "f32 {flo:.4} {fhi:.4}");
            }
        }
        let _ = writeln!(out, "    +{at:#05x}  {q:016x}  {what}");
    }
}

/// The route's map nodes the navigator points to (its waypoints and the next node ahead), for checking the node
/// table: 1.62's fields, else 1.61's (crates/host/src/route.rs).
fn route_nodes(navigator: usize) -> Vec<usize> {
    let mut out = Vec::new();
    for (waypoints, next, node_size) in [(0x258usize, 0x1a8usize, 0x38usize), (0x248, 0x198, 0x30)] {
        let data = safe_read::<usize>(navigator + waypoints + 8).unwrap_or(0);
        let count = safe_read::<u64>(navigator + waypoints + 16).unwrap_or(0);
        if valid_ptr(data) && (1..=10).contains(&count) {
            for i in 0..count as usize {
                if let Some(node) = safe_read::<usize>(data + i * 0x18 + 8).filter(|&n| valid_ptr(n)) {
                    out.push(node);
                }
            }
        }
        if let Some(route_node) = safe_read::<usize>(navigator + next).filter(|&n| valid_ptr(n))
            && safe_read::<u32>(route_node) == Some(0)
            && let Some(node) = safe_read::<usize>(route_node + 8).filter(|&n| valid_ptr(n))
        {
            out.push(node);
        }
        let _ = node_size;
        if !out.is_empty() {
            break;
        }
    }
    out
}

/// The probe: the report, and whether a node table was found.
///
/// # Safety
/// In the game's process.
unsafe fn probe() -> (String, bool) {
    let mut out = String::new();
    let _ = writeln!(out, "MaxDevMod — Mapa Vivo, sonda 5 (docs/gps/ESTUDO.md)");
    // SAFETY: no name: the game's own executable, mapped for the process's life.
    let Some(base) = (unsafe { GetModuleHandleW(None) }).ok().map(|h| h.0 as usize) else {
        return ("sem o executável do jogo".into(), false);
    };
    // SAFETY: the game's executable, as mapped.
    let Some(image) = (unsafe { Image::of(base) }) else { return ("executável ilegível".into(), false) };

    // 1. Classes.
    let classes = classes(&image);
    let mut map_classes: Vec<(&String, &usize)> = classes.by_vtable.iter().filter(|(_, n)| of_the_map(n)).map(|(v, n)| (n, v)).collect();
    map_classes.sort();
    let _ = writeln!(out, "\n[1] classes com RTTI: {} vtables; do mapa: {}", classes.by_vtable.len(), map_classes.len());
    for (name, vtable) in &map_classes {
        let _ = writeln!(out, "    {name}  (vtable +{:#x})", **vtable - base);
    }

    // 2. The core object and its arrays.
    let Some((global, navigator_offset)) = image.navigator() else {
        let _ = writeln!(out, "\n[2] objeto central não achado (código do navegador diferente)");
        return (out, false);
    };
    let core = safe_read::<usize>(global).unwrap_or(0);
    let _ = writeln!(out, "\n[2] objeto central: global +{:#x} -> {core:#x}, navegador +{navigator_offset:#x}", global - base);
    if !valid_ptr(core) {
        let _ = writeln!(out, "    vazio (jogo no menu?)");
        return (out, false);
    }
    if let Some(c) = classes.of(core) {
        let _ = writeln!(out, "    classe: {c}");
    }
    let mut found = Vec::new();
    for off in (0..CORE_SPAN).step_by(8) {
        if let Some(f) = look_at_array(format!("central+{off:#x}"), core + off, &classes) {
            found.push(f);
        }
        if let Some(child) = safe_read::<usize>(core + off).filter(|&p| valid_ptr(p)) {
            for c_off in (0..CHILD_SPAN).step_by(8) {
                let name = classes.of(child).unwrap_or("?");
                if let Some(f) = look_at_array(format!("central+{off:#x} -> [{name}]+{c_off:#x}"), child + c_off, &classes) {
                    found.push(f);
                }
            }
        }
    }
    found.sort_by(|a, b| b.count.cmp(&a.count));
    found.dedup_by(|a, b| a.data == b.data);
    let _ = writeln!(out, "    arrays achados: {}", found.len());
    for f in &found {
        let _ = writeln!(out, "    {}  dados {:#x}  {} itens  parecem nós {}/{}  {:?}", f.at, f.data, f.count, f.nodes, SAMPLE.min(f.count as usize), f.classes);
    }

    // 3. The node table: the biggest array of node-like elements.
    let table = found.iter().filter(|f| f.count >= MIN_NODES && f.nodes * 4 >= SAMPLE.min(f.count as usize) * 3).max_by_key(|f| f.count);
    let Some(table) = table else {
        let _ = writeln!(out, "\n[3] tabela de nós: não achada");
        return (out, false);
    };
    let count = table.count as usize;
    let mut raw = vec![0u8; count * 8];
    let got = safe_read_bytes(table.data, &mut raw).unwrap_or(0);
    let nodes: Vec<usize> = raw[..got - got % 8].chunks_exact(8).map(|c| usize::from_le_bytes(c.try_into().unwrap())).collect();
    let index: HashMap<usize, usize> = nodes.iter().enumerate().map(|(i, &p)| (p, i)).collect();
    let _ = writeln!(out, "\n[3] tabela de nós: {} ({} nós)", table.at, nodes.len());
    let (mut min, mut max) = ([f64::MAX; 3], [f64::MIN; 3]);
    for &n in nodes.iter().step_by((nodes.len() / 20_000).max(1)) {
        if let Some(p) = safe_read::<[i32; 3]>(n) {
            for k in 0..3 {
                let v = p[k] as f64 / 256.0;
                min[k] = min[k].min(v);
                max[k] = max[k].max(v);
            }
        }
    }
    let _ = writeln!(out, "    posições (amostra, /256 m): x {:.0}..{:.0}  y {:.0}..{:.0}  z {:.0}..{:.0}", min[0], max[0], min[1], max[1], min[2], max[2]);
    let route = route_nodes(core + navigator_offset);
    let inside = route.iter().filter(|n| index.contains_key(n)).count();
    let _ = writeln!(out, "    conferência com a rota: {inside} de {} nós da rota estão na tabela{}", route.len(), if route.is_empty() { " (sem rota no momento)" } else { "" });


    // 4. The items the nodes lead to (a node's item ahead at `+0x20`, behind at `+0x28`, as sonda 1 showed), by
    //    the game's item type number (sonda 3: the byte at `+0x0A`, as in the sector files, mapdata's
    //    `item_type`): how many, their vtable, how many nodes each joins.
    let mut items: HashMap<usize, Vec<usize>> = HashMap::new(); // item -> the nodes leading to it
    for (i, &n) in nodes.iter().enumerate() {
        let ahead = safe_read::<usize>(n + 0x20).filter(|&p| valid_ptr(p) && !index.contains_key(&p));
        let behind = safe_read::<usize>(n + 0x28).filter(|&p| valid_ptr(p) && !index.contains_key(&p));
        for item in [ahead, behind].into_iter().flatten() {
            items.entry(item).or_default().push(i);
        }
    }
    // Fase 2, passo 1: the map written out for the app (docs/gps/FASE2.md).
    {
        let started = std::time::Instant::now();
        let (text, raw, summary) = crate::mapa_vivo_dump::write(&nodes, &index, &items);
        // Read while the game was still loading, its nodes were there and empty: a map of nothing took the good one's
        // place (owner 2026-12-25). Not written, and tried again later.
        if !has_roads(&text) {
            log!("mapa vivo: lido sem estradas ({summary}), o jogo ainda carregando? não gravado");
            let _ = writeln!(out, "\n[fase 2] sem estradas ({summary}): não gravado");
            return (out, false);
        }
        let dir = crate::log::westplay_dir().join("mapa-vivo");
        let saved = std::fs::create_dir_all(&dir)
            .and_then(|()| std::fs::write(dir.join("ultimo.tmp"), &text))
            .and_then(|()| std::fs::write(dir.join("ultimo-bruto.txt"), &raw))
            .and_then(|()| std::fs::rename(dir.join("ultimo.tmp"), dir.join("ultimo.txt")));
        let line = format!("mapa vivo: mapa gravado em {} ({summary}; {:.1} s, {} KB + {} KB bruto){}", dir.join("ultimo.txt").display(), started.elapsed().as_secs_f32(), text.len() / 1024, raw.len() / 1024, saved.err().map(|e| format!(" ERRO {e}")).unwrap_or_default());
        log!("{line}");
        let _ = writeln!(out, "
[fase 2] {line}");
    }
    // What follows only describes the map's items, for the report: the probe's (its switch off: the map's written).
    if !crate::probes::on(crate::probes::Probe::MapaVivo) {
        return (out, true);
    }
    let mut by_kind: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
    for &item in items.keys() {
        if let Some(k) = safe_read::<u8>(item + 0x0a) {
            by_kind.entry(k).or_default().push(item);
        }
    }
    for list in by_kind.values_mut() {
        list.sort_unstable();
    }
    let _ = writeln!(out, "\n[4] itens ligados aos nós: {} itens, por tipo do jogo (+0x0A):", items.len());
    for (k, list) in &by_kind {
        let mut vtables: BTreeMap<usize, usize> = BTreeMap::new();
        let mut joins: BTreeMap<usize, usize> = BTreeMap::new();
        for &it in list {
            *vtables.entry(safe_read::<usize>(it).unwrap_or(0).wrapping_sub(base)).or_insert(0) += 1;
            *joins.entry(items[&it].len()).or_insert(0) += 1;
        }
        let vt: Vec<String> = vtables.iter().map(|(v, n)| format!("+{v:#x} ({n})")).collect();
        let _ = writeln!(out, "    tipo {k:>2} {:<16} {:>6} itens  vtable {}  nós por item {joins:?}", kind_name(*k), list.len(), vt.join(" "));
    }
    let empty = Vec::new();
    let of_kind = |k: u8| by_kind.get(&k).unwrap_or(&empty);

    // 5. Roads (type 3): every look (`+0x78`), with its name (`+0x18`) and model (`+0x160`), and how many use it.
    let roads = of_kind(3);
    let mut looks: HashMap<usize, usize> = HashMap::new();
    for &it in roads {
        if let Some(p) = safe_read::<usize>(it + 0x78).filter(|&p| valid_ptr(p)) {
            *looks.entry(p).or_insert(0) += 1;
        }
    }
    let mut looks: Vec<(usize, usize)> = looks.into_iter().collect();
    looks.sort_by(|a, b| b.1.cmp(&a.1));
    let _ = writeln!(out, "\n[5] estradas: {} itens, {} modelos (+0x78): usadas | nome (+0x18) | arquivo (+0x160) | +0x08", roads.len(), looks.len());
    for (look, n) in &looks {
        let name = text_ptr(look + 0x18).unwrap_or_default();
        let file = text_ptr(look + 0x160).unwrap_or_default();
        let id = safe_read::<u64>(look + 0x08).unwrap_or(0);
        let _ = writeln!(out, "    {n:>6} | {name} | {file} | {id:016x}");
    }
    if let Some((look, _)) = looks.first() {
        let _ = writeln!(out, "  o modelo mais usado, por inteiro (faixas, largura?):");
        dump_deep(&mut out, *look, 0x300, &classes, &index, &image);
    }
    // Two roads written out, to see what else a road says (one-way, flags, railings).
    for &it in roads.iter().step_by((roads.len() / 2).max(1)).take(2) {
        let _ = writeln!(out, "  estrada em {it:#x}:");
        dump(&mut out, it, 0x150, &classes, &index);
    }

    // 6. Prefabs (type 4): which fields point to something shared (a model, a look), how many different
    //    targets each such field has, and those targets written out with the texts they lead to.
    let prefabs = of_kind(4);
    let _ = writeln!(out, "\n[6] cruzamentos (prefabs, tipo 4): {} itens", prefabs.len());
    describe_shared(&mut out, prefabs, 0x180, &classes, &index, &image);
    for &it in prefabs.iter().step_by((prefabs.len() / 3).max(1)).take(3) {
        let ligados: Vec<String> = items[&it].iter().map(|i| format!("#{i}")).collect();
        let _ = writeln!(out, "  prefab em {it:#x}, ligado aos nós {}", ligados.join(" "));
        dump_deep(&mut out, it, 0x180, &classes, &index, &image);
    }

    // 7. Cities (12), companies (6), map areas (42), map overlays (18): a few each, one level deep.
    for (k, label, len, take) in [(12u8, "cidades", 0x100usize, 4usize), (6, "empresas", 0x100, 2), (42, "áreas do mapa", 0x80, 3), (18, "ícones do mapa", 0x100, 3)] {
        let list = of_kind(k);
        let _ = writeln!(out, "\n[7] {label} (tipo {k}): {} itens", list.len());
        describe_shared(&mut out, list, len, &classes, &index, &image);
        for &it in list.iter().step_by((list.len() / take).max(1)).take(take) {
            let _ = writeln!(out, "  item em {it:#x} (nós {}):", items[&it].len());
            dump_deep(&mut out, it, len, &classes, &index, &image);
        }
    }
    // Companies: where the prefab they stand in is named.
    let prefab_set: std::collections::HashSet<usize> = prefabs.iter().copied().collect();
    let mut at_prefab: BTreeMap<usize, usize> = BTreeMap::new();
    for &it in of_kind(6) {
        let mut b = vec![0u8; 0x100];
        let got = safe_read_bytes(it, &mut b).unwrap_or(0);
        for at in (0..got.saturating_sub(7)).step_by(8) {
            if prefab_set.contains(&(u64::from_le_bytes(b[at..at + 8].try_into().unwrap()) as usize)) {
                *at_prefab.entry(at).or_insert(0) += 1;
            }
        }
    }
    let _ = writeln!(out, "  empresas: campos que apontam para um prefab: {at_prefab:?}");

    (out, true)
}

/// The item type numbers' names (mapdata's `sector::item_type`).
fn kind_name(k: u8) -> &'static str {
    match k {
        1 => "terreno",
        2 => "building",
        3 => "estrada",
        4 => "prefab",
        5 => "modelo",
        6 => "empresa",
        7 => "serviço",
        8 => "cut plane",
        9 => "mover",
        11 => "ambiente",
        12 => "cidade",
        13 => "hinge",
        15 => "modelo animado",
        18 => "ícone (overlay)",
        19 => "balsa",
        21 => "som",
        22 => "garagem",
        23 => "câmera",
        28 => "pedestre",
        34 => "gatilho",
        35 => "bomba de comb.",
        36 => "road side",
        37 => "ponto de ônibus",
        38 => "regra trânsito",
        39 => "bezier",
        40 => "compound",
        41 => "trajetória",
        42 => "área do mapa",
        43 => "modelo distante",
        44 => "curva",
        45 => "caminho câmera",
        46 => "cutscene",
        47 => "hookup",
        48 => "visibilidade",
        49 => "portão",
        _ => "?",
    }
}

/// The text a pointer at `at` leads to.
fn text_ptr(at: usize) -> Option<String> {
    safe_read::<usize>(at).filter(|&p| valid_ptr(p)).and_then(text_at)
}

/// For items of one kind: each field holding a heap pointer, how many different targets it has (a field shared by
/// many items is a model, a look, a definition), and for the fields with few targets, the most used ones written
/// out with the texts found up to two pointers inside.
fn describe_shared(out: &mut String, list: &[usize], len: usize, classes: &Classes, nodes: &HashMap<usize, usize>, image: &Image) {
    if list.is_empty() {
        return;
    }
    let mut fields: BTreeMap<usize, HashMap<usize, usize>> = BTreeMap::new();
    for &it in list {
        let mut b = vec![0u8; len];
        let got = safe_read_bytes(it, &mut b).unwrap_or(0);
        for at in (8..got.saturating_sub(7)).step_by(8) {
            let p = u64::from_le_bytes(b[at..at + 8].try_into().unwrap()) as usize;
            if valid_ptr(p) && !nodes.contains_key(&p) && !image.contains(p) {
                *fields.entry(at).or_default().entry(p).or_insert(0) += 1;
            }
        }
    }
    let _ = writeln!(out, "  campos com ponteiro: campo -> itens com ponteiro ali, alvos diferentes");
    for (at, targets) in &fields {
        let with: usize = targets.values().sum();
        if with * 4 < list.len() {
            continue;
        }
        let _ = writeln!(out, "    +{at:#05x}: {with} itens, {} alvos", targets.len());
    }
    for (at, targets) in &fields {
        let with: usize = targets.values().sum();
        if with * 4 < list.len() || targets.len() * 2 > with || targets.len() < 2 && list.len() > 4 {
            continue;
        }
        let mut t: Vec<(usize, usize)> = targets.iter().map(|(p, n)| (*p, *n)).collect();
        t.sort_by(|a, b| b.1.cmp(&a.1));
        let _ = writeln!(out, "  campo +{at:#05x} (compartilhado: {} alvos): os mais usados e os textos neles", t.len());
        for (p, n) in t.iter().take(40) {
            let texts = texts_within(*p, 2);
            let _ = writeln!(out, "    {n:>5}x {p:#x}  {}", texts.join(" | "));
        }
        if let Some((p, _)) = t.first() {
            let _ = writeln!(out, "    o mais usado, por inteiro:");
            dump_deep(out, *p, 0x200, classes, nodes, image);
        }
    }
}

/// Texts found in the first 0x200 bytes at `p` and, `depth` pointers further in (at most 12).
fn texts_within(p: usize, depth: u32) -> Vec<String> {
    let mut found = Vec::new();
    let mut seen = std::collections::HashSet::new();
    walk_texts(p, depth, &mut found, &mut seen);
    found
}

fn walk_texts(p: usize, depth: u32, found: &mut Vec<String>, seen: &mut std::collections::HashSet<usize>) {
    if !seen.insert(p) || found.len() >= 12 {
        return;
    }
    let mut b = vec![0u8; 0x200];
    let got = safe_read_bytes(p, &mut b).unwrap_or(0);
    for at in (0..got.saturating_sub(7)).step_by(8) {
        let q = u64::from_le_bytes(b[at..at + 8].try_into().unwrap()) as usize;
        if !valid_ptr(q) {
            continue;
        }
        if let Some(t) = text_at(q) {
            if !found.iter().any(|f| f.ends_with(&format!("\"{t}\""))) {
                found.push(format!("+{at:#x}\"{t}\""));
            }
        } else if depth > 0 {
            walk_texts(q, depth - 1, found, seen);
        }
        if found.len() >= 12 {
            return;
        }
    }
}

/// `len` bytes at `target` written out, and the first bytes of each heap pointer inside (12 at most).
fn dump_deep(out: &mut String, target: usize, len: usize, classes: &Classes, nodes: &HashMap<usize, usize>, image: &Image) {
    dump(out, target, len, classes, nodes);
    let mut b = vec![0u8; len];
    let got = safe_read_bytes(target, &mut b).unwrap_or(0);
    let mut followed = 0;
    for at in (0..got.saturating_sub(15)).step_by(8) {
        let p = u64::from_le_bytes(b[at..at + 8].try_into().unwrap()) as usize;
        if !valid_ptr(p) || nodes.contains_key(&p) || image.contains(p) || text_at(p).is_some() || followed >= 12 {
            continue;
        }
        followed += 1;
        let count = u64::from_le_bytes(b[at + 8..at + 16].try_into().unwrap());
        if (1..=100_000).contains(&count) && at >= 8 {
            let _ = writeln!(out, "    -> +{at:#05x}: array de {count}? primeiros bytes:");
        } else {
            let _ = writeln!(out, "    -> +{at:#05x}:");
        }
        dump(out, p, 0x80, classes, nodes);
    }
}
