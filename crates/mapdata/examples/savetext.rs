//! Writes a save decrypted (dev tool): `savetext <game.sii> <out>`.
fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(path), Some(out)) = (args.next(), args.next()) else { return };
    let data = std::fs::read(path).unwrap();
    std::fs::write(out, westplay_mapdata::save::plain(&data).unwrap()).unwrap();
}
