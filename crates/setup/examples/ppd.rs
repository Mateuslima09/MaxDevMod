//! Dev tool: a prefab descriptor's nodes, map points and spawn points, read from the game a profile mounts.
//! `cargo run --release -p westplay-setup --example ppd -- <profile name part> <ppd path>`
use westplay_setup::game::{self, Kind};
use westplay_setup::{map, places, profiles};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    game::set_current(Kind::Ets2);
    let game = game::find().into_iter().find(|g| g.kind == Kind::Ets2).expect("ETS2");
    let documents = places::game_documents().expect("documents");
    let userdata = places::steam().map(|s| s.join("userdata"));
    let profile = profiles::find(&documents, userdata.as_deref(), Some(&game))
        .into_iter()
        .find(|p| p.name.to_lowercase().contains(&args[1].to_lowercase()))
        .expect("the profile");
    let files = map::mount(&game, &profile).expect("mount");
    for path in &args[2..] {
        let data = files.read(path).ok().flatten().expect("the file");
        println!("tamanho do arquivo {}", data.len());
        // As the plugin keeps it: up to the last table offset in the header.
        let end = (12..24).map(|i| u32::from_le_bytes(data[i * 4..i * 4 + 4].try_into().unwrap()) as usize).max().unwrap();
        let cut = westplay_mapdata::prefab::parse(&data[..end]).map(|p| (p.nodes.len(), p.map_points.len(), p.spawn_points.len(), p.curves.len()));
        println!("cortado em {end}: {cut:?}");
        let p = westplay_mapdata::prefab::parse(&data).expect("a prefab");
        println!("== {path}: {} nós, {} pontos de mapa, {} spawn, {} curvas", p.nodes.len(), p.map_points.len(), p.spawn_points.len(), p.curves.len());
        for n in &p.nodes {
            println!("N {:?} h {} dir {:?} faixas {}", n.position, n.height, n.direction, n.lanes);
        }
        for m in &p.map_points {
            println!("M {:?} {:?} off {}", m.position, m.kind, m.lane_offset);
        }
        for s in &p.spawn_points {
            println!("S {:?}", s);
        }
        for c in p.curves.iter().take(4) {
            println!("C {:?} -> {:?} len {}", c.start, c.end, c.length);
        }
    }
}

