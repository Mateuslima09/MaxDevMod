//! Mapa Vivo, fase 2, passo 1 (docs/gps/FASE2.md): the map the game loaded, written to
//! `Documents\WestPlay\mapa-vivo\ultimo.txt`, for the app to build its map from (a protected map mod's too: ModFy
//! opens it only in memory). The fields are those the probes found (docs/gps/SONDA.md); the items are told apart by
//! the game's own item type number (`+0x0A`), not by vtable.
//!
//! One record a line, tab-separated, positions in metres:
//!
//! - `N uid x y z r0 r1 r2 r3` a node (rotation as stored at `+0x10`);
//! - `L index name file strings…` a road look (template), the texts found in it after name and file;
//! - `R uid look start end` a road, its nodes' uids, start first (the node whose item ahead it is);
//! - `M index pmd ppd dlc name` a prefab model;
//! - `P uid model variant origin nodes` a prefab, its variant a token, its nodes' uids comma-separated;
//! - `C uid name localized width height node` a city;
//! - `E uid city company name nodes` a company, city and company tokens;
//! - `A uid nodes` a map area's polygon.
//!
//! In the raw file beside it (`ultimo-bruto.txt`), among others: `S uid x z r0 r1 r2 r3 texts…` a sign that may be
//! a speed camera, its node's point and turn and the texts its fields lead to (the cab's radar warnings).
//!
//! Only reads (`ReadProcessMemory`), on the probe's own thread; never under TruckersMP (the caller checks).

use std::collections::HashMap;
use std::fmt::Write as _;

use crate::job_market::{safe_read, safe_read_bytes, valid_ptr};

/// Readable text at `at` (a C string up to `max` bytes).
fn text(at: usize, max: usize) -> Option<String> {
    let mut b = vec![0u8; max];
    let got = safe_read_bytes(at, &mut b)?;
    let end = b[..got].iter().position(|&c| c == 0)?;
    (end >= 1 && b[..end].iter().all(|c| (0x20..0x7f).contains(c) || *c >= 0x80))
        .then(|| String::from_utf8_lossy(&b[..end]).into_owned())
}

/// The text a pointer at `at` leads to.
fn text_ptr(at: usize) -> String {
    safe_read::<usize>(at)
        .filter(|&p| valid_ptr(p))
        .and_then(|p| text(p, 256))
        .unwrap_or_default()
        .replace(['\t', '\n'], " ")
}

/// Texts found in the first 0x300 bytes at `p` and one pointer further in (lane names and the like).
fn texts_in(p: usize) -> Vec<String> {
    let mut found = Vec::new();
    let mut b = vec![0u8; 0x300];
    let got = safe_read_bytes(p, &mut b).unwrap_or(0);
    for at in (0..got.saturating_sub(7)).step_by(8) {
        let q = u64::from_le_bytes(b[at..at + 8].try_into().unwrap()) as usize;
        if !valid_ptr(q) {
            continue;
        }
        if let Some(t) = text(q, 256) {
            found.push(format!("+{at:x}={t}"));
            continue;
        }
        // An array (`data`, `count` after it): each element's texts.
        let count = if at + 16 <= got { u64::from_le_bytes(b[at + 8..at + 16].try_into().unwrap()) } else { 0 };
        let mut inner = vec![0u8; 0x100];
        let n = safe_read_bytes(q, &mut inner).unwrap_or(0);
        for k in (0..n.saturating_sub(7)).step_by(8) {
            let r = u64::from_le_bytes(inner[k..k + 8].try_into().unwrap()) as usize;
            if valid_ptr(r)
                && let Some(t) = text(r, 256)
            {
                found.push(format!("+{at:x}[{count}]+{k:x}={t}"));
            }
        }
    }
    found.iter_mut().for_each(|t| *t = t.replace(['\t', '\n'], " "));
    found
}

/// The SCS token a number is, as text (`campobelo`), or the number.
fn token_text(value: u64) -> String {
    const CHARS: &[u8] = b"\x000123456789abcdefghijklmnopqrstuvwxyz_";
    let (mut v, mut out) = (value, String::new());
    while v > 0 {
        let i = (v % 38) as usize;
        if i == 0 {
            return format!("#{value:x}");
        }
        out.push(CHARS[i] as char);
        v /= 38;
    }
    out
}

/// Writes the map: `nodes` the node table (pointers), `index` a node pointer's place in it, `items` each item
/// with the nodes leading to it. Returns the file's text and a one-line summary.
pub fn write(
    nodes: &[usize],
    index: &HashMap<usize, usize>,
    items: &HashMap<usize, Vec<usize>>,
) -> (String, String, String) {
    let mut out = String::with_capacity(nodes.len() * 120);
    let _ = writeln!(out, "# MaxDevMod mapa vivo 1");
    let uid_of: HashMap<usize, u64> =
        nodes.iter().filter_map(|&n| safe_read::<u64>(n + 0x30).map(|u| (n, u))).collect();
    let uids =
        |list: &[usize]| list.iter().filter_map(|n| uid_of.get(n)).map(u64::to_string).collect::<Vec<_>>().join(",");

    for &n in nodes {
        let (Some(p), Some(r), Some(&uid)) =
            (safe_read::<[i32; 3]>(n), safe_read::<[f32; 4]>(n + 0x10), uid_of.get(&n))
        else {
            continue;
        };
        let m = |v: i32| v as f64 / 256.0;
        let (f0, f1) = (safe_read::<u32>(n + 0x0c).unwrap_or(0), safe_read::<u32>(n + 0x38).unwrap_or(0));
        let _ = writeln!(
            out,
            "N\t{uid}\t{:.3}\t{:.3}\t{:.3}\t{}\t{}\t{}\t{}\t{f0:x}\t{f1:x}",
            m(p[0]),
            m(p[1]),
            m(p[2]),
            r[0],
            r[1],
            r[2],
            r[3]
        );
    }

    let mut sorted: Vec<usize> = items.keys().copied().collect();
    sorted.sort_unstable();
    let kind = |it: usize| safe_read::<u8>(it + 0x0a).unwrap_or(0);
    let item_uid = |it: usize| safe_read::<u64>(it + 0x40).unwrap_or(0);
    let node_at = |at: usize| safe_read::<usize>(at).filter(|p| index.contains_key(p));
    let mut counts = [0usize; 6];

    // Road looks and roads.
    let mut looks: HashMap<usize, usize> = HashMap::new();
    for &it in sorted.iter().filter(|&&it| kind(it) == 3) {
        let (Some(a), Some(b)) = (node_at(it + 0x60), node_at(it + 0x68)) else { continue };
        let Some(look) = safe_read::<usize>(it + 0x78).filter(|&p| valid_ptr(p)) else { continue };
        let next = looks.len();
        let li = *looks.entry(look).or_insert_with(|| {
            let strings = texts_in(look);
            let _ = writeln!(
                out,
                "L\t{next}\t{}\t{}\t{}",
                text_ptr(look + 0x18),
                text_ptr(look + 0x160),
                strings.join("\t")
            );
            next
        });
        // The start is the node whose item ahead (`+0x20`) the road is.
        let (start, end) = if safe_read::<usize>(b + 0x20) == Some(it) && safe_read::<usize>(a + 0x20) != Some(it) {
            (b, a)
        } else {
            (a, b)
        };
        let _ = writeln!(
            out,
            "R\t{}\t{li}\t{}\t{}",
            item_uid(it),
            uid_of.get(&start).unwrap_or(&0),
            uid_of.get(&end).unwrap_or(&0)
        );
        counts[0] += 1;
    }

    // Prefab models and prefabs: nodes inline from `+0x60`.
    let mut models: HashMap<usize, usize> = HashMap::new();
    for &it in sorted.iter().filter(|&&it| kind(it) == 4) {
        let Some(model) = safe_read::<usize>(it + 0x90).filter(|&p| valid_ptr(p)) else { continue };
        let next = models.len();
        let mi = *models.entry(model).or_insert_with(|| {
            let _ = writeln!(
                out,
                "M\t{next}\t{}\t{}\t{}\t{}",
                text_ptr(model + 0x38),
                text_ptr(model + 0xd0),
                text_ptr(model + 0x18),
                text_ptr(model + 0x148)
            );
            next
        });
        let mut prefab_nodes = Vec::new();
        for k in 0..8 {
            match node_at(it + 0x60 + k * 8) {
                Some(n) => prefab_nodes.push(n),
                None => break,
            }
        }
        let variant = safe_read::<u64>(it + 0x98).unwrap_or(0);
        let origin = safe_read::<u8>(it + 0x58).unwrap_or(0);
        let _ = writeln!(out, "P\t{}\t{mi}\t{}\t{origin}\t{}", item_uid(it), token_text(variant), uids(&prefab_nodes));
        counts[1] += 1;
    }

    // Cities: `+0x48` the city, `+0x50` width and height, `+0x58` the node.
    for &it in sorted.iter().filter(|&&it| kind(it) == 12) {
        let Some(city) = safe_read::<usize>(it + 0x48).filter(|&p| valid_ptr(p)) else { continue };
        let [w, h] = safe_read::<[f32; 2]>(it + 0x50).unwrap_or([0.0, 0.0]);
        let node = node_at(it + 0x58).and_then(|n| uid_of.get(&n)).copied().unwrap_or(0);
        let _ = writeln!(
            out,
            "C\t{}\t{}\t{}\t{w}\t{h}\t{node}",
            item_uid(it),
            text_ptr(city + 0x18),
            text_ptr(city + 0x38)
        );
        counts[2] += 1;
    }

    // Companies: `+0x48` city token, `+0xB8` company token, nodes in an array at `+0x68` (data `+0x70`, count
    // `+0x78`), the company's name through `+0x58` → `+0x68` → `+0x18`.
    for &it in sorted.iter().filter(|&&it| kind(it) == 6) {
        let city = safe_read::<u64>(it + 0x48).unwrap_or(0);
        let company = safe_read::<u64>(it + 0xb8).unwrap_or(0);
        let name = safe_read::<usize>(it + 0x58)
            .filter(|&p| valid_ptr(p))
            .and_then(|p| safe_read::<usize>(p + 0x68))
            .filter(|&p| valid_ptr(p))
            .map(|p| text_ptr(p + 0x18))
            .unwrap_or_default();
        let _ = writeln!(
            out,
            "E\t{}\t{}\t{}\t{name}\t{}",
            item_uid(it),
            token_text(city),
            token_text(company),
            uids(&array_nodes(it + 0x68, index))
        );
        counts[3] += 1;
    }

    // Map areas: their polygon in an array at `+0x48` (data `+0x50`, count `+0x58`).
    for &it in sorted.iter().filter(|&&it| kind(it) == 42) {
        let _ = writeln!(out, "A\t{}\t{}", item_uid(it), uids(&array_nodes(it + 0x48, index)));
        counts[4] += 1;
    }

    let summary = format!(
        "{} nós, {} estradas ({} modelos), {} cruzamentos ({} modelos), {} cidades, {} empresas, {} áreas",
        nodes.len(),
        counts[0],
        looks.len(),
        counts[1],
        models.len(),
        counts[2],
        counts[3],
        counts[4]
    );
    // Raw, for the fields not worked out yet (the app decodes them as they are): the items that place services,
    // garages, rest areas, icons and map areas (`X kind uid nodes hex`), and each prefab model with what it points to, two
    // pointers deep (`Y model path address hex`): the prefab's own descriptor as the game holds it (its spawn
    // points: fuel, garage, parking), for a protected mod's, whose file can't be read.
    let mut raw = String::with_capacity(16 << 20);
    let _ = writeln!(raw, "# MaxDevMod mapa vivo bruto 1");
    for &it in &sorted {
        let k = kind(it);
        let len = match k {
            // 42 a map area: its colour, not worked out yet.
            7 | 18 | 22 | 34 | 35 | 42 => 0x100,
            40 => 0x200,
            _ => continue,
        };
        let mut b = vec![0u8; len];
        let got = safe_read_bytes(it, &mut b).unwrap_or(0);
        let item_nodes: Vec<usize> = (0..got.saturating_sub(7))
            .step_by(8)
            .map(|at| u64::from_le_bytes(b[at..at + 8].try_into().unwrap()) as usize)
            .filter(|p| index.contains_key(p))
            .collect();
        let mut all = items.get(&it).cloned().unwrap_or_default();
        for n in item_nodes {
            if !all.contains(&n) {
                all.push(n);
            }
        }
        let _ = writeln!(raw, "X\t{k}\t{}\t{}\t{}", item_uid(it), uids(&all), hex(&b[..got]));
    }
    // Signs that may be a speed camera (`S uid x z r0 r1 r2 r3 texts…`, the node's point and turn, then the texts
    // its fields lead to: its model's name and file), for the cab's radar warnings (mapdata radars.rs decides which
    // are). A protected mod's signs aren't in any file the app can read. Most signs share their model: what a
    // pointer leads to is looked up once.
    let mut looked: HashMap<usize, Vec<String>> = HashMap::new();
    for &it in sorted.iter().filter(|&&it| kind(it) == 36) {
        // `items` names nodes by their place in the table.
        let Some(node) = items.get(&it).and_then(|list| list.first()).and_then(|&i| nodes.get(i)).copied() else {
            continue;
        };
        let mut b = vec![0u8; 0x100];
        let got = safe_read_bytes(it + 0x48, &mut b).unwrap_or(0);
        let mut texts: Vec<String> = Vec::new();
        for at in (0..got.saturating_sub(7)).step_by(8) {
            let q = u64::from_le_bytes(b[at..at + 8].try_into().unwrap()) as usize;
            if !valid_ptr(q) || index.contains_key(&q) {
                continue;
            }
            let found = looked.entry(q).or_insert_with(|| match text(q, 256) {
                Some(t) => vec![t.replace(['\t', '\n'], " ")],
                None => texts_in(q)
                    .into_iter()
                    .map(|t| t.split_once('=').map_or(t.clone(), |(_, v)| v.to_owned()))
                    .collect(),
            });
            for t in found.iter() {
                if !texts.contains(t) {
                    texts.push(t.clone());
                }
            }
        }
        if !texts.iter().any(|t| maybe_camera(t)) {
            continue;
        }
        let (Some(p), Some(r)) = (safe_read::<[i32; 3]>(node), safe_read::<[f32; 4]>(node + 0x10)) else { continue };
        let m = |v: i32| v as f64 / 256.0;
        let _ = writeln!(
            raw,
            "S\t{}\t{:.2}\t{:.2}\t{}\t{}\t{}\t{}\t{}",
            item_uid(it),
            m(p[0]),
            m(p[2]),
            r[0],
            r[1],
            r[2],
            r[3],
            texts.join("\t")
        );
    }
    let mut seen: std::collections::HashSet<usize> = std::collections::HashSet::new();
    let mut by_index: Vec<(usize, usize)> = models.iter().map(|(p, i)| (*i, *p)).collect();
    by_index.sort_unstable();
    // Each model's descriptor whole (`D model hex`): the model's `+0xF0` holds the .ppd file's bytes as the game read
    // them (a protected mod's too, opened), a version (22 to 25) and counts, then the tables' offsets
    // (`+0x30`..`+0x5C`), the last where the last table the app reads ends.
    for &(i, model) in &by_index {
        let Some(ppd) = safe_read::<usize>(model + 0xf0).filter(|&p| valid_ptr(p)) else { continue };
        let Some(header) = safe_read::<[u32; 24]>(ppd) else { continue };
        if !(22..=25).contains(&header[0]) {
            continue;
        }
        let len = header[12..24].iter().copied().max().unwrap_or(0) as usize;
        if !(0x60..=8 << 20).contains(&len) {
            continue;
        }
        let mut b = vec![0u8; len];
        let got = safe_read_bytes(ppd, &mut b).unwrap_or(0);
        if got == len {
            let _ = writeln!(raw, "D\t{i}\t{}", hex(&b));
        }
    }
    for (i, model) in by_index {
        tree(&mut raw, i, "m", model, 0x300, 2, &mut seen, index);
        if raw.len() > 60 << 20 {
            let _ = writeln!(raw, "# cortado em 60 MB");
            break;
        }
    }
    (out, raw, summary)
}

/// Whether a sign's text may be a speed camera's (mapdata radars.rs decides): broad, the base game's words and a
/// Brazilian map mod's.
fn maybe_camera(text: &str) -> bool {
    let t = text.to_ascii_lowercase();
    ["camera", "radar", "speedcam", "lombada", "fiscaliza", "pardal", "fotossensor", "velocidade"]
        .iter()
        .any(|w| t.contains(w))
}

fn hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(s, "{b:02x}");
    }
    s
}

/// `len` bytes at `p` as hex, and, `depth` levels further, each heap object it points to (an array, a pointer
/// followed by a count: its elements, up to 0x800 bytes). An object already written is named, not written again.
#[allow(clippy::too_many_arguments)]
fn tree(
    raw: &mut String,
    model: usize,
    path: &str,
    p: usize,
    len: usize,
    depth: u32,
    seen: &mut std::collections::HashSet<usize>,
    nodes: &HashMap<usize, usize>,
) {
    if !seen.insert(p) {
        let _ = writeln!(raw, "Y\t{model}\t{path}\t{p:x}\t=");
        return;
    }
    let mut b = vec![0u8; len];
    let got = safe_read_bytes(p, &mut b).unwrap_or(0);
    let _ = writeln!(raw, "Y\t{model}\t{path}\t{p:x}\t{}", hex(&b[..got]));
    if depth == 0 {
        return;
    }
    let mut followed = 0;
    for at in (0..got.saturating_sub(7)).step_by(8) {
        let q = u64::from_le_bytes(b[at..at + 8].try_into().unwrap()) as usize;
        // Heap only (the executable's own addresses are 0x7ff…), not a node, not text.
        if !valid_ptr(q) || q >= 0x7ff0_0000_0000 || nodes.contains_key(&q) || text(q, 64).is_some() || followed >= 24 {
            continue;
        }
        followed += 1;
        let count = if at + 16 <= got { u64::from_le_bytes(b[at + 8..at + 16].try_into().unwrap()) } else { 0 };
        let next = if (1..=4096).contains(&count) { (count as usize * 0x40).clamp(0x100, 0x800) } else { 0x100 };
        tree(raw, model, &format!("{path}+{at:x}"), q, next, depth - 1, seen, nodes);
    }
}

/// The nodes of an `array_t` at `at` (data `+0x08`, count `+0x10`) of node pointers.
fn array_nodes(at: usize, index: &HashMap<usize, usize>) -> Vec<usize> {
    let data = safe_read::<usize>(at + 8).unwrap_or(0);
    let count = safe_read::<u64>(at + 16).unwrap_or(0);
    if !valid_ptr(data) || !(1..=4096).contains(&count) {
        return Vec::new();
    }
    let mut raw = vec![0u8; count as usize * 8];
    let got = safe_read_bytes(data, &mut raw).unwrap_or(0);
    raw[..got - got % 8]
        .chunks_exact(8)
        .map(|c| usize::from_le_bytes(c.try_into().unwrap()))
        .filter(|p| index.contains_key(p))
        .collect()
}
