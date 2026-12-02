//! The Mapa Vivo (docs/gps/FASE2.md): a map read from the running game's memory by the plugin
//! (`crates/plugin/src/mapa_vivo_dump.rs`), for a map mod whose files can't be read (protected: ModFy opens it
//! only in the game). Turned into the [`Map`] the files would give, and the [`Definitions`] it needs added to:
//!
//! - roads keep their look by name: the game's own look of that name (its lanes), else one worked out from the
//!   name (a mod's own: "Estrada de lama 2", "nbrasc1");
//! - prefabs keep their model by its descriptor's path: the game's own (the base game's and DLCs' files are
//!   read), placed by matching its nodes to the item's; a mod's own, whose descriptor is protected, becomes
//!   short roads joining its nodes, so the roads around it meet and routes go through;
//! - cities and companies by their names and tokens.
//!
//! The file stays on the player's PC: it is the mod's map.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::files::GameFiles;
use crate::geometry::{node_forward, node_point, PrefabPlacement};
use crate::prefab::{self, Prefab};
use crate::sector::{Item, ItemData, MapFlags, Node, Relief, item_type};
use crate::token::string_to_token;
use crate::world::{City, Definitions, Map, RoadClass, RoadLook};

/// The raw part's file, beside the live map's (setup's `LIVE_RAW_FILE`).
pub const RAW_FILE: &str = "mapa-vivo-bruto.txt";

/// Map icons the live map places (area.rs `Place::of_overlay` reads them): a protected prefab's places, which its
/// descriptor would give.
pub const FUEL_ICON: &str = "gas_ico";
pub const SERVICE_ICON: &str = "service_ico";
pub const GARAGE_ICON: &str = "garage_ico";
pub const DEALER_ICON: &str = "dealer_ico";
pub const RECRUITMENT_ICON: &str = "recruit_ico";
pub const WEIGH_ICON: &str = "weigh_ico";

/// A map area's colour (map areas' numbering: 0 road, 1 light, 2 dark, 3 green): the memory's isn't read yet.
const AREA_COLOR: u32 = 1;

/// Its first line.
pub const HEADER: &str = "# MaxDevMod mapa vivo 1";

/// Reads the live map at `path`; `files` the game mounted (for the prefabs it shares with the game).
pub fn load(path: &Path, files: &GameFiles, definitions: &mut Definitions) -> std::io::Result<Map> {
    let text = std::fs::read_to_string(path)?;
    definitions.tracks_to_places = true;
    // Its raw part beside it, if there's one (`mapa-vivo-bruto.txt`): the places in a protected mod's prefabs, and
    // the prefabs' descriptors as the game held them.
    let raw = std::fs::read_to_string(path.with_file_name(RAW_FILE)).ok();
    if let Some(raw) = &raw {
        definitions.live_prefabs = descriptors(&text, raw);
    }
    let in_memory = definitions.live_prefabs.clone();
    let readable = |p: &str| match files.read(p).ok().flatten() {
        Some(data) => prefab::parse(&data).ok(),
        None => in_memory.get(p).and_then(|data| prefab::parse(data).ok()),
    };
    let mut map = parse(&text, readable, definitions).map_err(std::io::Error::other)?;
    if let Some(raw) = raw {
        add_places(&mut map, &raw);
        add_radars(&mut map, &raw, definitions);
    }
    Ok(map)
}

/// Whether a road from `start` to `end` runs against both its nodes' directions (it's the other way round).
fn points_backwards(start: &Node, end: &Node) -> bool {
    let (a, b) = (node_point(start), node_point(end));
    let along = [b[0] - a[0], b[1] - a[1]];
    let against = |node: &Node| {
        let forward = node_forward(node);
        forward[0] * along[0] + forward[1] * along[1] < 0.0
    };
    against(start) && against(end)
}

/// A token no game token can be (above 38^12, the largest), for a name: what the map knows a thing by when the
/// game's own token for it isn't in the file.
fn made_token(name: &str) -> u64 {
    let hash = name.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    0x8000_0000_0000_0000 | (hash & 0x7fff_ffff_ffff_ffff)
}

/// A road look worked out from a name the game's looks don't have (a mod's own).
pub fn look_from_name(name: &str) -> RoadLook {
    let n = name.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| n.contains(w));
    let class = if has(&["rail", "tram"]) {
        RoadClass::Rail
    } else if has(&["expressway"]) {
        RoadClass::Trunk
    } else if has(&["hw", "highway", "motorway", "dupla", "duplab", "autoestrada", "freeway"]) {
        RoadClass::Motorway
    } else if has(&["dirt", "terra", "lama", "mato", "minim", "no lanes", "buraco", "forest", "gravel", "cascalho"]) {
        RoadClass::Minor
    } else {
        RoadClass::Local
    };
    let one_way = has(&["one way", "oneway", "one_way", "mao unica"]);
    // The first lone digit names the lanes (each way, or the one way's): "balt road 2", "hw 3 lanes".
    let digits: Vec<u32> = n
        .split(|c: char| !c.is_ascii_digit())
        .filter(|d| d.len() == 1)
        .filter_map(|d| d.parse().ok())
        .filter(|&d| (1..=4).contains(&d))
        .collect();
    let named = digits.first().copied();
    let per_way = named.unwrap_or(match class {
        RoadClass::Motorway | RoadClass::Trunk => 2,
        _ => 1,
    });
    let lanes = if one_way { per_way } else { per_way * 2 };
    RoadLook { class, lanes, offset: 0.0, invisible: n.contains("invis"), no_vehicles: false }
}

/// A line's fields after its kind.
fn fields(line: &str) -> Vec<&str> {
    line.split('\t').skip(1).collect()
}

fn uids(list: &str) -> Vec<u64> {
    list.split(',').filter_map(|u| u.parse().ok()).collect()
}

/// The live map in `text`; `prefab_of` reads a prefab's descriptor by its path, if it can.
pub fn parse(text: &str, prefab_of: impl Fn(&str) -> Option<Prefab>, definitions: &mut Definitions) -> Result<Map, String> {
    let mut lines = text.lines();
    if lines.next().map(str::trim_end) != Some(HEADER) {
        return Err("não é um mapa vivo".into());
    }
    let mut nodes: HashMap<u64, Node> = HashMap::new();
    let mut looks: HashMap<usize, u64> = HashMap::new();
    let mut models: HashMap<usize, (String, String)> = HashMap::new(); // index -> (ppd, pmd)
    let mut items: Vec<Item> = Vec::new();
    let mut prefab_lines: Vec<Vec<String>> = Vec::new();
    let mut company_lines: Vec<Vec<String>> = Vec::new();
    // The game's road looks by name, and its prefabs by descriptor.
    let by_name: HashMap<String, u64> = definitions.road_look_names.iter().map(|(n, t)| (n.to_ascii_lowercase(), *t)).collect();
    let by_path: HashMap<String, u64> = definitions.prefab_paths.iter().map(|(t, p)| (p.trim_matches('"').to_owned(), *t)).collect();
    let connector = made_token("mapa vivo: ligação");
    definitions.road_looks.entry(connector).or_insert(RoadLook {
        class: RoadClass::Local,
        lanes: 2,
        offset: 0.0,
        invisible: false,
        no_vehicles: false,
    });

    for line in lines {
        let f = fields(line);
        match line.split('\t').next() {
            Some("N") if f.len() >= 8 => {
                let n = |i: usize| f[i].parse::<f32>().unwrap_or(0.0);
                let Ok(uid) = f[0].parse::<u64>() else { continue };
                // Columns 8 and 9 (`+0x0C`, `+0x38`, hex) are not known yet to be the sector files' flags (country).
                let flags = 0;
                nodes.insert(uid, Node {
                    uid,
                    position: [n(1), n(2), n(3)],
                    rotation: [n(4), n(5), n(6), n(7)],
                    backward_item: 0,
                    forward_item: 0,
                    flags,
                });
            }
            Some("L") if f.len() >= 2 => {
                let Ok(index) = f[0].parse::<usize>() else { continue };
                let name = f[1].trim();
                let token = match by_name.get(&name.to_ascii_lowercase()) {
                    Some(&token) => token,
                    None => {
                        let token = made_token(&format!("look {name}"));
                        definitions.road_looks.entry(token).or_insert_with(|| look_from_name(name));
                        token
                    }
                };
                looks.insert(index, token);
            }
            Some("R") if f.len() >= 4 => {
                let (Ok(uid), Ok(look), Ok(start), Ok(end)) =
                    (f[0].parse::<u64>(), f[1].parse::<usize>(), f[2].parse::<u64>(), f[3].parse::<u64>())
                else {
                    continue;
                };
                let Some(&look) = looks.get(&look) else { continue };
                items.push(Item {
                    uid,
                    item_type: item_type::ROAD,
                    bounds: [0.0; 4],
                    data: ItemData::Road {
                        flags: MapFlags::default(),
                        look,
                        start_node: start,
                        end_node: end,
                        relief: [Relief::default(); 2],
                        railings: [0; 6],
                    },
                });
            }
            Some("M") if f.len() >= 3 => {
                let Ok(index) = f[0].parse::<usize>() else { continue };
                models.insert(index, (f[2].to_owned(), f[1].to_owned()));
            }
            Some("P") if f.len() >= 5 => prefab_lines.push(f.iter().map(|s| (*s).to_owned()).collect()),
            Some("C") if f.len() >= 6 => {
                let Ok(uid) = f[0].parse::<u64>() else { continue };
                let (name, localized) = (f[1].trim(), f[2].trim());
                let node: u64 = f[5].parse().unwrap_or(0);
                let token = city_token(name, localized);
                definitions.cities.entry(token).or_insert_with(|| City {
                    name: name.to_owned(),
                    population: 0,
                    localized: (localized.starts_with("@@") && !localized.contains(' ')).then(|| localized.to_owned()),
                });
                let (width, height) = (f[3].parse().unwrap_or(0.0), f[4].parse().unwrap_or(0.0));
                items.push(Item {
                    uid,
                    item_type: item_type::CITY,
                    bounds: [0.0; 4],
                    data: ItemData::City { hidden: false, city: token, width, height, node },
                });
            }
            Some("E") if f.len() >= 5 => company_lines.push(f.iter().map(|s| (*s).to_owned()).collect()),
            // A map area (a filling station's or a depot's yard the mod's author drew over the prefab, which draws
            // none: the Posto Formigão in Minas Gerais). Its colour isn't read from memory yet: paved (1), as the
            // yards these are.
            Some("A") if f.len() >= 2 => {
                let Ok(uid) = f[0].parse::<u64>() else { continue };
                let ring = uids(f[1]);
                if ring.len() < 3 {
                    continue;
                }
                items.push(Item {
                    uid,
                    item_type: item_type::MAP_AREA,
                    bounds: [0.0; 4],
                    data: ItemData::MapArea { flags: MapFlags::default(), draw_over: false, nodes: ring, color: AREA_COLOR },
                });
            }
            _ => {}
        }
    }

    // Prefabs: the game's own placed by their nodes; a protected one as roads joining its nodes.
    let mut descriptors: HashMap<String, Option<Prefab>> = HashMap::new();
    let mut prefab_centres: Vec<(u64, [f32; 2])> = Vec::new();
    for f in &prefab_lines {
        let (Ok(uid), Ok(model)) = (f[0].parse::<u64>(), f[1].parse::<usize>()) else { continue };
        let listed: Vec<u64> = uids(&f[4]).into_iter().filter(|u| nodes.contains_key(u)).collect();
        if listed.is_empty() {
            continue;
        }
        let points: Vec<[f32; 2]> = listed.iter().map(|u| node_point(&nodes[u])).collect();
        let centre = mean(&points);
        prefab_centres.push((uid, centre));
        let (ppd, pmd) = models.get(&model).cloned().unwrap_or_default();
        let descriptor = descriptors.entry(ppd.clone()).or_insert_with(|| if ppd.is_empty() { None } else { prefab_of(&ppd) });
        let placed = descriptor.as_ref().and_then(|own| match_nodes(own, &listed, &nodes));
        match placed {
            Some((origin, ordered)) => {
                let token = match by_path.get(&ppd) {
                    Some(&token) => token,
                    None => {
                        let token = made_token(&format!("prefab {ppd}"));
                        definitions.prefab_paths.entry(token).or_insert_with(|| ppd.clone());
                        if !pmd.is_empty() {
                            definitions.prefab_models.entry(token).or_insert_with(|| pmd.clone());
                        }
                        token
                    }
                };
                let variant = string_to_token(&f[2]).unwrap_or(0);
                // Its bounds: its nodes, and its map points placed as its origin node sits on the first.
                let mut corners = points.clone();
                if let (Some(own), Some(first)) = (descriptor.as_ref(), ordered.first().and_then(|u| nodes.get(u)))
                    && let Some(o) = own.nodes.get(origin as usize)
                {
                    let placement = PrefabPlacement::new(o, first);
                    corners.extend(own.map_points.iter().map(|m| placement.place(m.position)));
                }
                items.push(Item {
                    uid,
                    item_type: item_type::PREFAB,
                    bounds: bounds_of(&corners, 15.0),
                    data: ItemData::Prefab { flags: MapFlags::default(), model: token, variant, nodes: ordered, origin },
                });
            }
            None => {
                // Short roads from one node to each other, each the way the start node points (not looping).
                let first = listed[0];
                for (k, &other) in listed.iter().enumerate().skip(1) {
                    let (a, b) = (&nodes[&first], &nodes[&other]);
                    let towards = [b.position[0] - a.position[0], b.position[2] - a.position[2]];
                    let forward = node_forward(a);
                    let (start, end) = if forward[0] * towards[0] + forward[1] * towards[1] >= 0.0 { (first, other) } else { (other, first) };
                    items.push(Item {
                        uid: uid ^ ((k as u64) << 56) ^ 0x00ff_0000_0000_0000,
                        item_type: item_type::ROAD,
                        bounds: [0.0; 4],
                        data: ItemData::Road {
                            flags: MapFlags::default(),
                            look: connector,
                            start_node: start,
                            end_node: end,
                            relief: [Relief::default(); 2],
                            railings: [0; 6],
                        },
                    });
                }
            }
        }
    }

    // Companies: at their first node, in the prefab nearest it.
    for f in &company_lines {
        let Ok(uid) = f[0].parse::<u64>() else { continue };
        let Some(company) = string_to_token(&f[2]) else { continue };
        let Some(node) = uids(f.get(4).map_or("", String::as_str)).into_iter().find(|u| nodes.contains_key(u)) else { continue };
        let at = node_point(&nodes[&node]);
        let prefab = prefab_centres
            .iter()
            .map(|(uid, c)| (*uid, (c[0] - at[0]).powi(2) + (c[1] - at[1]).powi(2)))
            .filter(|(_, d)| *d < 300.0 * 300.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(0, |(uid, _)| uid);
        let name = f[3].trim();
        if !name.is_empty() {
            definitions.companies.entry(company).or_insert_with(|| name.to_owned());
        }
        items.push(Item {
            uid,
            item_type: item_type::COMPANY,
            bounds: [0.0; 4],
            data: ItemData::Company { dlc_guard: 0, company, prefab, node },
        });
    }

    // Each road the way its nodes point (owner 2026-12-02, Minas Gerais: the gray roads crossed the route around
    // Posto Xavante): the file's start is read from the nodes' item ahead, which reads the other way round for
    // some maps, and a road drawn from its end leaves and arrives against its nodes' directions, bulging to the
    // wrong side of every curve. Turned only where both its nodes point back along it.
    for item in &mut items {
        if let ItemData::Road { start_node, end_node, .. } = &mut item.data
            && let (Some(a), Some(b)) = (nodes.get(start_node), nodes.get(end_node))
            && points_backwards(a, b)
        {
            std::mem::swap(start_node, end_node);
        }
    }

    // Each node's items ahead and behind, as the sector files give them: a road ahead of its start node and
    // behind its end node; a prefab in whichever is left.
    for item in &items {
        if let ItemData::Road { start_node, end_node, .. } = item.data {
            if let Some(n) = nodes.get_mut(&start_node) {
                n.forward_item = item.uid;
            }
            if let Some(n) = nodes.get_mut(&end_node) {
                n.backward_item = item.uid;
            }
        }
    }
    for item in &items {
        if let ItemData::Prefab { nodes: list, .. } = &item.data {
            for uid in list {
                if let Some(n) = nodes.get_mut(uid) {
                    if n.forward_item == 0 {
                        n.forward_item = item.uid;
                    } else if n.backward_item == 0 {
                        n.backward_item = item.uid;
                    }
                }
            }
        }
    }

    // Bounds: a road's nodes and a margin for its curve; a prefab's model placed; a city's box from its node.
    for item in &mut items {
        let point = |uid: &u64| nodes.get(uid).map(node_point);
        item.bounds = match &item.data {
            ItemData::Road { start_node, end_node, .. } => {
                let (Some(a), Some(b)) = (point(start_node), point(end_node)) else { continue };
                let margin = ((a[0] - b[0]).hypot(a[1] - b[1]) * 0.3).max(10.0);
                [a[0].min(b[0]) - margin, a[1].min(b[1]) - margin, a[0].max(b[0]) + margin, a[1].max(b[1]) + margin]
            }
            ItemData::City { node, width, height, .. } => {
                let Some(at) = point(node) else { continue };
                [at[0], at[1], at[0] + width, at[1] + height]
            }
            ItemData::Company { node, .. } => {
                let Some(at) = point(node) else { continue };
                [at[0], at[1], at[0], at[1]]
            }
            ItemData::MapArea { nodes: ring, .. } => {
                let corners: Vec<[f32; 2]> = ring.iter().filter_map(point).collect();
                if corners.is_empty() {
                    continue;
                }
                bounds_of(&corners, 0.0)
            }
            _ => continue,
        };
    }

    Ok(Map { items, nodes, road_terrain: HashMap::new(), models: Vec::new(), walls: Vec::new() })
}

/// The prefab descriptors in the raw part (`D model hex`), by their path (the live map's `M` lines).
pub fn descriptors(text: &str, raw: &str) -> HashMap<String, Vec<u8>> {
    let paths: HashMap<&str, &str> = text
        .lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            (f.first() == Some(&"M") && f.len() >= 4 && !f[3].is_empty()).then(|| (f[1], f[3]))
        })
        .collect();
    raw.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            if f.first() != Some(&"D") || f.len() < 3 {
                return None;
            }
            Some((paths.get(f[1])?.to_string(), bytes_of(f[2])))
        })
        .collect()
}

/// Bytes of a raw record's hex.
fn bytes_of(hex: &str) -> Vec<u8> {
    (0..hex.len() / 2).filter_map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()).collect()
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4).map_or(0, |v| u32::from_le_bytes(v.try_into().unwrap()))
}

fn u64_at(b: &[u8], at: usize) -> u64 {
    b.get(at..at + 8).map_or(0, |v| u64::from_le_bytes(v.try_into().unwrap()))
}

fn f32_at(b: &[u8], at: usize) -> f32 {
    f32::from_bits(u32_at(b, at))
}

/// An item's box as the game holds it (min x, y, z at `+0x0C`, max at `+0x20`): its middle on the ground.
fn middle(b: &[u8]) -> [f32; 2] {
    [(f32_at(b, 0x0c) + f32_at(b, 0x20)) / 2.0, (f32_at(b, 0x14) + f32_at(b, 0x28)) / 2.0]
}

/// The speed cameras among a protected map's signs (the raw part's `S uid x z r0 r1 r2 r3 texts…` lines: the texts
/// their fields lead to, radars.rs deciding), added as the files' signs would be: a sign at a node of its own, its
/// model one made from its texts, whose limit `definitions.speed_cameras` keeps (the export's radars.json).
pub fn add_radars(map: &mut Map, raw: &str, definitions: &mut Definitions) {
    for line in raw.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        if f.first() != Some(&"S") || f.len() < 8 {
            continue;
        }
        // The sign's own texts: its name, folder and model file, up to that file. The pointers after its model's
        // lead to other things' texts (a lamp beside it, a bus stop), which once made a lamp or a bin a camera.
        let texts = &f[8..];
        let own = &texts[..texts.iter().position(|t| t.ends_with(".pmd")).map_or(texts.len(), |i| i + 1)];
        let Some(limit) = crate::radars::camera_in_texts(own) else { continue };
        let number = |i: usize| f[i].parse::<f32>().ok().filter(|v| v.is_finite());
        let (Some(x), Some(z)) = (number(2), number(3)) else { continue };
        let rotation =
            [number(4).unwrap_or(1.0), number(5).unwrap_or(0.0), number(6).unwrap_or(0.0), number(7).unwrap_or(0.0)];
        let key = format!("radar {}", f[1]);
        let node = made_token(&key);
        map.nodes.insert(
            node,
            Node { uid: node, position: [x, 0.0, z], rotation, backward_item: 0, forward_item: 0, flags: 0 },
        );
        let model = made_token(&own.join(" "));
        definitions.speed_cameras.insert(model, limit);
        map.items.push(Item {
            uid: made_token(&format!("item {key}")),
            item_type: item_type::ROAD_SIDE,
            bounds: [x, z, x, z],
            data: ItemData::Sign { model, node },
        });
    }
}

/// The places of the prefabs whose descriptor couldn't be read (a protected mod's), from the raw part
/// (docs/gps/FASE2.md): the game's service points (item type 7: `+0x34` its kind, `+0x50` its prefab's uid),
/// garages (type 22) and rest areas (triggers, type 34, big, `+0x34` 0xD or 0xC), each as a map icon or a rest trigger at a node
/// of its own. A prefab placed from the game's own descriptor has its places already.
pub fn add_places(map: &mut Map, raw: &str) {
    let placed: HashSet<u64> = map.items.iter().filter(|i| matches!(i.data, ItemData::Prefab { .. })).map(|i| i.uid).collect();
    let placed_at: Vec<[f32; 2]> = map.items.iter().filter(|i| matches!(i.data, ItemData::Prefab { .. })).map(|i| {
        let b = i.bounds;
        [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]
    }).collect();
    // (prefab, icon) → its points, for one icon a place.
    let mut points: HashMap<(u64, &'static str), Vec<[f32; 2]>> = HashMap::new();
    let mut rests: Vec<[f32; 2]> = Vec::new();
    for line in raw.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        if f.first() != Some(&"X") || f.len() < 5 {
            continue;
        }
        let b = bytes_of(f[4]);
        let first_node = f[3].split(',').next().and_then(|u| u.parse::<u64>().ok()).and_then(|u| map.nodes.get(&u)).map(node_point);
        match f[1] {
            "7" => {
                let prefab = u64_at(&b, 0x50);
                if placed.contains(&prefab) {
                    continue;
                }
                let icon = match u32_at(&b, 0x34) & 0xffff {
                    0 | 0x4000 => FUEL_ICON,
                    1 => SERVICE_ICON,
                    2 | 0x102 => DEALER_ICON,
                    0x105 | 5 => RECRUITMENT_ICON,
                    7 => WEIGH_ICON,
                    _ => continue,
                };
                let at = first_node.unwrap_or_else(|| middle(&b));
                points.entry((prefab, icon)).or_default().push(at);
            }
            "22" => {
                let at = first_node.unwrap_or_else(|| middle(&b));
                if placed_at.iter().any(|p| (p[0] - at[0]).hypot(p[1] - at[1]) < 40.0) {
                    continue;
                }
                points.entry((u64_at(&b, 0x40), GARAGE_ICON)).or_default().push(at);
            }
            // A rest area: its flags 0xD (Eldorado) or 0xC (Minas Gerais), 0x8 set and 0x2 not (0xF and 0x5 are a
            // toll gate's, an icon's), and big, 20 m or more (theirs 7 to 16).
            "34" if u32_at(&b, 0x34) & 0xa == 0x8 && {
                let size = (f32_at(&b, 0x20) - f32_at(&b, 0x0c)).max(f32_at(&b, 0x28) - f32_at(&b, 0x14));
                size >= 20.0
            } => {
                let at = middle(&b);
                if !rests.iter().any(|r| (r[0] - at[0]).hypot(r[1] - at[1]) < 80.0) {
                    rests.push(at);
                }
            }
            _ => {}
        }
    }
    let add_node = |map: &mut Map, key: &str, at: [f32; 2]| {
        let uid = made_token(key);
        map.nodes.insert(uid, Node { uid, position: [at[0], 0.0, at[1]], rotation: [1.0, 0.0, 0.0, 0.0], backward_item: 0, forward_item: 0, flags: 0 });
        uid
    };
    let mut keys: Vec<_> = points.keys().copied().collect();
    keys.sort_unstable();
    for (prefab, icon) in keys {
        let list = &points[&(prefab, icon)];
        let at = mean(list);
        let key = format!("lugar {prefab} {icon}");
        let node = add_node(map, &key, at);
        let Some(token) = string_to_token(icon) else { continue };
        map.items.push(Item {
            uid: made_token(&format!("item {key}")),
            item_type: item_type::MAP_OVERLAY,
            bounds: [at[0], at[1], at[0], at[1]],
            data: ItemData::MapOverlay { flags: MapFlags::default(), kind: 0, icon: token, node },
        });
    }
    for (k, at) in rests.into_iter().enumerate() {
        let key = format!("descanso {k} {} {}", at[0] as i64, at[1] as i64);
        let node = add_node(map, &key, at);
        map.items.push(Item {
            uid: made_token(&format!("item {key}")),
            item_type: item_type::TRIGGER,
            bounds: [at[0], at[1], at[0], at[1]],
            data: ItemData::RestTrigger { nodes: vec![node] },
        });
    }
}

fn mean(points: &[[f32; 2]]) -> [f32; 2] {
    let n = points.len().max(1) as f32;
    let s = points.iter().fold([0.0, 0.0], |s, p| [s[0] + p[0], s[1] + p[1]]);
    [s[0] / n, s[1] / n]
}

fn bounds_of(points: &[[f32; 2]], margin: f32) -> [f32; 4] {
    let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for p in points {
        b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])];
    }
    [b[0] - margin, b[1] - margin, b[2] + margin, b[3] + margin]
}

/// Which of the prefab's own nodes the item's nodes are (the memory lists them in an order of its own): each
/// own node tried as the first listed node's, the prefab placed so, the rest matched to the nearest; the best
/// fit kept, if it fits (within 3 m). Gives the origin and the nodes listed from it, as the sector files list
/// them (geometry::prefab_world_node).
pub fn match_nodes(own: &Prefab, listed: &[u64], nodes: &HashMap<u64, Node>) -> Option<(u8, Vec<u64>)> {
    let count = own.nodes.len();
    if count == 0 || count != listed.len() {
        return None;
    }
    let first = nodes.get(&listed[0])?;
    let mut best: Option<(f32, usize, Vec<u64>)> = None;
    for candidate in 0..count {
        let placement = PrefabPlacement::new(&own.nodes[candidate], first);
        let mut taken: HashSet<u64> = HashSet::new();
        let mut by_own = vec![0u64; count];
        let mut error = 0.0f32;
        for (k, node) in own.nodes.iter().enumerate() {
            let at = placement.place(node.position);
            let nearest = listed
                .iter()
                .filter(|u| !taken.contains(u))
                .filter_map(|u| nodes.get(u).map(|n| (*u, node_point(n))))
                .map(|(u, p)| (u, (p[0] - at[0]).hypot(p[1] - at[1])))
                .min_by(|a, b| a.1.total_cmp(&b.1))?;
            taken.insert(nearest.0);
            by_own[k] = nearest.0;
            error = error.max(nearest.1);
        }
        if best.as_ref().is_none_or(|(e, _, _)| error < *e) {
            best = Some((error, candidate, by_own));
        }
    }
    let (error, _, by_own) = best?;
    if error > 3.0 {
        return None;
    }
    // Listed from the origin on: world node i is own node (i + origin) % count, the origin own node 0's match.
    let origin = 0usize;
    let ordered: Vec<u64> = (0..count).map(|i| by_own[(i + origin) % count]).collect();
    Some((origin as u8, ordered))
}

/// A city's token: its id as its localized name gives it (`@@sao_paulo@@`), else its name made one
/// (`campo_belo`), else one made up.
fn city_token(name: &str, localized: &str) -> u64 {
    let from_key = localized.strip_prefix("@@").and_then(|k| k.strip_suffix("@@")).map(str::to_ascii_lowercase);
    let from_name: String = name
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    [from_key, Some(from_name)]
        .into_iter()
        .flatten()
        .filter(|k| !k.is_empty() && k.len() <= 12 && k.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'))
        .find_map(|k| string_to_token(&k))
        .unwrap_or_else(|| made_token(&format!("city {name}")))
}

#[cfg(test)]
mod tests {
    #[test]
    fn speed_cameras_from_the_raw_parts_signs() {
        let raw = "# MaxDevMod mapa vivo bruto 1\n\
            S\t7\t100.50\t-20.25\t1\t0\t0\t0\tradar fixo 60\t/mapa/br/radar_fixo.pmd\n\
            S\t8\t300\t40\t1\t0\t0\t0\tplaca radar\t/mapa/br/placa_radar.pmd\n\
            S\t9\tx\t40\t1\t0\t0\t0\tradar\n\
            S\t10\t5\t5\t1\t0\t0\t0\tlamp 06 scan\t/model2/lamp/lamp_06_sc.pmd\tSpeedcamera hw pl\t/model/speedcamera/speedcamera_hw_pl.pmd\n";
        let mut map = Map {
            items: Vec::new(),
            nodes: HashMap::new(),
            road_terrain: HashMap::new(),
            models: Vec::new(),
            walls: Vec::new(),
        };
        let mut definitions = Definitions::default();
        add_radars(&mut map, raw, &mut definitions);
        assert_eq!(map.items.len(), 1);
        let ItemData::Sign { model, node } = map.items[0].data else { panic!("a sign") };
        assert_eq!(definitions.speed_cameras.get(&model), Some(&60));
        assert_eq!(map.nodes[&node].position, [100.5, 0.0, -20.25]);
        let radars = crate::radars::radars(&map, |m| definitions.speed_cameras.get(&m).copied().unwrap_or(0));
        assert_eq!(radars.len(), 1);
        assert_eq!(radars[0].limit, 60);
    }
    use super::*;

    use super::*;

    #[test]
    fn works_out_a_mod_look_from_its_name() {
        let l = look_from_name("balt hw 2 lanes one way tmpl");
        assert_eq!((l.class, l.lanes), (RoadClass::Motorway, 2));
        let l = look_from_name("balt road 1 tmpl");
        assert_eq!((l.class, l.lanes), (RoadClass::Local, 2));
        let l = look_from_name("Estrada de lama 2");
        assert_eq!((l.class, l.lanes), (RoadClass::Minor, 4));
        let l = look_from_name("nbrasc1");
        assert_eq!((l.class, l.lanes), (RoadClass::Local, 2));
    }

    #[test]
    fn a_city_keeps_its_games_id() {
        assert_eq!(city_token("Sao Paulo", "@@sao_paulo@@"), string_to_token("sao_paulo").unwrap());
        assert_eq!(city_token("Campo Belo", "@@CAMPO BELO@@"), string_to_token("campo_belo").unwrap());
        assert!(city_token("Almirante Tamandare do Sul", "") >= 0x8000_0000_0000_0000);
    }

    #[test]
    fn reads_roads_cities_and_a_protected_prefab_as_roads() {
        let text = "# MaxDevMod mapa vivo 1\n\
            N\t1\t0\t0\t0\t1\t0\t0\t0\n\
            N\t2\t0\t0\t-100\t1\t0\t0\t0\n\
            N\t3\t0\t0\t-130\t1\t0\t0\t0\n\
            N\t4\t30\t0\t-140\t1\t0\t0\t0\n\
            L\t0\tnbrasc1\t/road_template/nbrasc1/nbrasc1.pmd\n\
            R\t10\t0\t1\t2\n\
            M\t0\t/prefab/x.pmd\t/prefab/x.ppd\tmod\tx\n\
            P\t20\t0\tdefault\t1\t2,3,4\n\
            C\t30\tItauna\t@@ITAUNA@@\t200\t100\t1\n\
            E\t40\titauna\tposto\tPosto\t3\n";
        let mut d = Definitions::default();
        let map = parse(text, |_| None, &mut d).unwrap();
        let roads = map.items.iter().filter(|i| matches!(i.data, ItemData::Road { .. })).count();
        // The road, and two joining the protected prefab's three nodes.
        assert_eq!(roads, 3);
        assert_eq!(map.nodes[&1].forward_item, 10);
        assert_eq!(map.nodes[&2].backward_item, 10);
        assert!(map.items.iter().any(|i| matches!(i.data, ItemData::City { width, .. } if width == 200.0)));
        let company = map.items.iter().find_map(|i| match i.data { ItemData::Company { prefab, .. } => Some(prefab), _ => None });
        assert_eq!(company, Some(20));
        assert_eq!(d.companies[&string_to_token("posto").unwrap()], "Posto");
    }

    #[test]
    fn reads_a_map_area_as_a_paved_area() {
        let text = "# MaxDevMod mapa vivo 1\n\
            N\t1\t3232.5\t0\t3121.7\t1\t0\t0\t0\n\
            N\t2\t3134.9\t0\t3149.8\t1\t0\t0\t0\n\
            N\t3\t3177.4\t0\t3309.1\t1\t0\t0\t0\n\
            N\t4\t3275.3\t0\t3282.7\t1\t0\t0\t0\n\
            A\t50\t1,2,3,4\n\
            A\t51\t1,2\n";
        let mut d = Definitions::default();
        let map = parse(text, |_| None, &mut d).unwrap();
        let areas: Vec<&Item> = map.items.iter().filter(|i| matches!(i.data, ItemData::MapArea { .. })).collect();
        // The yard; the one of two corners is no polygon.
        assert_eq!(areas.len(), 1);
        let ItemData::MapArea { nodes, color, draw_over, flags } = &areas[0].data else { unreachable!() };
        assert_eq!((nodes.as_slice(), *color, *draw_over, flags.hidden), (&[1, 2, 3, 4][..], 1, false, false));
        assert_eq!(areas[0].bounds, [3134.9, 3121.7, 3275.3, 3309.1]);
    }

    #[test]
    fn a_road_listed_end_first_runs_the_way_its_nodes_point() {
        // Posto Xavante (Minas Gerais), as the file has it: the road from node 1 to node 2 runs north (z down) while
        // both its nodes point south; and one from 3 to 4 the right way round.
        let text = "# MaxDevMod mapa vivo 1\n\
            N\t1\t16975.285\t-16.199\t-11763.680\t0.03522431\t-0.00010382061\t0.99937516\t0.0029239939\n\
            N\t2\t17004.570\t-16.199\t-11857.996\t0.16787782\t-0.0000014460254\t0.9858079\t0.000003913426\n\
            N\t3\t0\t0\t0\t1\t0\t0\t0\n\
            N\t4\t0\t0\t-100\t1\t0\t0\t0\n\
            L\t0\tmmg road balt acost\t/road_template/mapamg/mmg_road_balt_a.pmd\n\
            R\t10\t0\t1\t2\n\
            R\t11\t0\t3\t4\n";
        let map = parse(text, |_| None, &mut Definitions::default()).unwrap();
        let ends = |uid: u64| {
            map.items.iter().find(|i| i.uid == uid).and_then(|i| match i.data {
                ItemData::Road { start_node, end_node, .. } => Some((start_node, end_node)),
                _ => None,
            })
        };
        assert_eq!(ends(10), Some((2, 1)));
        assert_eq!(ends(11), Some((3, 4)));
        assert_eq!((map.nodes[&2].forward_item, map.nodes[&1].backward_item), (10, 10));
    }
}
