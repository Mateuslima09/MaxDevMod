//! Dev tool: for a map already built, where each destination whose name has `<text>` is routed to, and the route
//! to it from a point. `cargo run --release -p westplay-setup --example rota_destino -- <map folder> <text> <x> <z>`
use std::path::PathBuf;

use westplay_mapdata::routing::{Graph, Plan};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let folder = PathBuf::from(&args[1]);
    let text = args[2].to_lowercase();
    let (x, z): (f32, f32) = (args[3].parse().unwrap(), args[4].parse().unwrap());
    let manifest: serde_json::Value = serde_json::from_slice(&std::fs::read(folder.join("map.json")).unwrap()).unwrap();
    let tiles = folder.join(manifest["tiles"].as_str().unwrap());
    let graph = Graph::read(&mut std::io::BufReader::new(std::fs::File::open(tiles.join(westplay_mapdata::routing::FILE)).unwrap())).unwrap();
    let places: serde_json::Value = serde_json::from_slice(&std::fs::read(tiles.join("places.json")).unwrap()).unwrap();
    let from = graph.nearest(x, z).unwrap();
    let tracks = graph.ways.iter().filter(|w| w.track).count();
    println!("grafo: {} nós, {} caminhos ({tracks} trilhas)", graph.nodes.len(), graph.ways.len());
    for place in places.as_array().into_iter().flatten() {
        let name = place["name"].as_str().unwrap_or_default();
        if !name.to_lowercase().contains(&text) {
            continue;
        }
        let node = u64::from_str_radix(place["node"].as_str().unwrap_or("0"), 16).unwrap_or(0);
        let Some(to) = graph.node(node) else {
            println!("{name} ({}): nó {node:x} fora do grafo", place["kind"]);
            continue;
        };
        let at = &graph.nodes[to as usize];
        let route = graph.route(from, to, Plan::Fastest, &Default::default());
        let tracks = route.as_ref().map_or(0, |r| r.ways.iter().filter(|&&w| graph.ways[w as usize].track).count());
        println!(
            "{name} ({}): pino em {:.0} {:.0}; rota {}",
            place["kind"],
            at.x,
            at.z,
            route.map_or("nenhuma".into(), |r| {
                // Stretches in order: R (roads) and T (tracks), km each.
                let mut stretches: Vec<String> = Vec::new();
                let (mut run, mut on_track) = (0.0f32, false);
                for &w in &r.ways {
                    let way = &graph.ways[w as usize];
                    if way.track != on_track {
                        stretches.push(format!("{}{:.1}", if on_track { "T" } else { "R" }, run / 1000.0));
                        run = 0.0;
                        on_track = way.track;
                    }
                    run += way.length;
                }
                stretches.push(format!("{}{:.1}", if on_track { "T" } else { "R" }, run / 1000.0));
                format!("{:.0} km, {tracks} trechos de trilha: {}", r.length / 1000.0, stretches.join(" "))
            })
        );
    }
}
