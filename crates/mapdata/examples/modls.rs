//! Dev tool: lists one `.scs` archive's files under a directory, recursively, whose path has a word.
//! `cargo run -p westplay-mapdata --example modls -- <archive> <dir> [word]`

use std::path::Path;

use westplay_mapdata::archive::Archive;
use westplay_mapdata::files::{GameFiles, Mount};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let files = GameFiles::new(vec![Mount::Archive(Archive::open(Path::new(&args[1])).expect("the archive"))]);
    let word = args.get(3).cloned().unwrap_or_default();
    let mut stack = vec![args[2].trim_end_matches('/').to_owned()];
    while let Some(dir) = stack.pop() {
        for d in files.dirs(&dir).unwrap_or_default() {
            stack.push(format!("{dir}/{d}"));
        }
        for f in files.list(&dir).unwrap_or_default() {
            let p = format!("{dir}/{f}");
            if p.contains(&word) {
                println!("{p}");
            }
        }
    }
}
