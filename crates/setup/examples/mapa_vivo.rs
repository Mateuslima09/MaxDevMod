//! Dev tool: builds a profile's map from a Mapa Vivo file (docs/gps/FASE2.md) into a folder of its own, as the app
//! would. `cargo run --release -p westplay-setup --example mapa_vivo -- <profile name part> <live file> <out folder>`
use std::path::PathBuf;

use westplay_setup::game::{self, Kind};
use westplay_setup::{map, places, profiles};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (want, live, maps) = (&args[1], PathBuf::from(&args[2]), PathBuf::from(&args[3]));
    game::set_current(Kind::Ets2);
    let game = game::find().into_iter().find(|g| g.kind == Kind::Ets2).expect("ETS2");
    let documents = places::game_documents().expect("documents");
    let userdata = places::steam().map(|s| s.join("userdata"));
    let profile = profiles::find(&documents, userdata.as_deref(), Some(&game))
        .into_iter()
        .find(|p| p.name.to_lowercase().contains(&want.to_lowercase()))
        .expect("the profile");
    println!("perfil {} mapa {}", profile.name, profile.map);
    {
        let files = map::mount(&game, &profile).expect("mount");
        let mut d = westplay_mapdata::world::load_definitions(&files).expect("defs");
        let m = westplay_mapdata::live::load(&live, &files, &mut d).expect("live");
        let overlays = m.items.iter().filter(|i| matches!(i.data, westplay_mapdata::sector::ItemData::MapOverlay { .. })).count();
        let rests = m.items.iter().filter(|i| matches!(i.data, westplay_mapdata::sector::ItemData::RestTrigger { .. })).count();
        println!("lugares do mod: {overlays} ícones, {rests} descansos");
        use westplay_mapdata::sector::ItemData;
        let prefabs = m.items.iter().filter(|i| matches!(i.data, ItemData::Prefab { .. })).count();
        let roads = m.items.iter().filter(|i| matches!(i.data, ItemData::Road { .. })).count();
        let looks_known = d.road_look_names.len();
        println!("mapa vivo: {} nós, {roads} estradas (com ligações), {prefabs} cruzamentos encaixados no modelo; {looks_known} nomes de modelo de estrada do jogo", m.nodes.len());
    }
    let folder = map::folder(&maps, &profile);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::copy(&live, folder.join(map::LIVE_FILE)).unwrap();
    let raw = live.with_file_name(map::LIVE_RAW_FILE);
    if raw.exists() {
        std::fs::copy(&raw, folder.join(map::LIVE_RAW_FILE)).unwrap();
    }
    let started = std::time::Instant::now();
    let mut last = -1i32;
    let built = map::build(&game, &profile, None, &maps, None, &mut |p| {
        let now = (p.done * 20.0) as i32;
        if now != last {
            last = now;
            println!("  {:?} {:.0}%", p.stage, p.done * 100.0);
        }
    });
    match built {
        Ok(built) => println!(
            "feito em {:.0} s: {} itens, {} ladrilhos, {} lugares, {:?}",
            started.elapsed().as_secs_f32(),
            built.summary.items,
            built.summary.tiles,
            built.summary.places,
            built.summary.counts
        ),
        Err(e) => println!("erro: {e}"),
    }
}

#[allow(dead_code)]
fn unused() {}
