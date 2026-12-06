//! Dev tool: prints one file of one `.scs` archive. `cargo run -p westplay-mapdata --example modcat -- <archive> <path>`

use std::path::Path;

use westplay_mapdata::archive::Archive;
use westplay_mapdata::files::{GameFiles, Mount};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let files = GameFiles::new(vec![Mount::Archive(Archive::open(Path::new(&args[1])).expect("the archive"))]);
    let bytes = files.read(&args[2]).expect("readable").expect("in the archive");
    print!("{}", String::from_utf8_lossy(&bytes));
}
