//! The phone's Câmera and Fotos apps (owner 2026-12-06: "a camera app on the phone itself, and a gallery, so I can
//! use a photo I already have").
//!
//! The plugin takes the game's view (`photo_camera.rs`) as a BMP in the gallery's folder
//! (`Documents\MaxDevMod\fotos\galeria\`); here it's made a JPG named by when it was taken ([`develop`]). The
//! gallery lists those and the game's own screenshots (its photo key, in `Documents\<game>\screenshot\`), deletes
//! the phone's own, and gives one to a truck or trailer of the fleet: copied, smaller, as its photo
//! (`fotos\<country>_<PLATE>.jpg`, [`westplay_shared::fleet_photo_file`]), which the garage app shows.

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde_json::{Value, json};
use windows::Win32::System::SystemInformation::GetLocalTime;

use crate::fleet;

/// Where the cabin pages find the game's own screenshots ([`captures_folder`]).
pub const CAPTURES_HOST: &str = "westplay.capturas";
/// The widest a truck's or trailer's photo is kept (the garage's card is ~400 px wide, the photo opened larger).
const VEHICLE_WIDTH: u32 = 1280;
/// A JPG's quality, 1..=100.
const QUALITY: u8 = 88;
/// The most photos of each kind listed.
const MOST_LISTED: usize = 300;

/// The phone's own photos (its Câmera's).
pub fn gallery_folder() -> Option<PathBuf> {
    Some(fleet::photos_folder()?.join(westplay_shared::GALLERY_FOLDER))
}

/// The game's own screenshots (its screenshot key).
pub fn captures_folder() -> Option<PathBuf> {
    Some(westplay_setup::places::game_documents()?.join("screenshot"))
}

/// The plugin's new photos (`novo-N.bmp`) made JPGs named by now (`2026-12-06_15-58-03.jpg`); the last one's file
/// name, if any was.
pub fn develop() -> Option<String> {
    let dir = gallery_folder()?;
    let mut fresh: Vec<PathBuf> = std::fs::read_dir(&dir)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            name.starts_with("novo-") && name.ends_with(".bmp")
        })
        .collect();
    fresh.sort();
    let mut last = None;
    for bmp in fresh {
        // SAFETY: a plain query of the time.
        let now = unsafe { GetLocalTime() };
        let stem = westplay_shared::gallery_photo_name(
            u32::from(now.wYear),
            u32::from(now.wMonth),
            u32::from(now.wDay),
            u32::from(now.wHour),
            u32::from(now.wMinute),
            u32::from(now.wSecond),
        );
        let name = free_name(&dir, &stem);
        match image::open(&bmp).map_err(|e| e.to_string()).and_then(|img| write_jpg(&img, &dir.join(&name))) {
            Ok(()) => {
                let _ = std::fs::remove_file(&bmp);
                crate::log!("[gallery] {name} developed");
                last = Some(name);
            }
            Err(e) => crate::log!("[gallery] {} not developed: {e}", bmp.display()),
        }
    }
    last
}

/// `stem.jpg`, or `stem-2.jpg`… when it's taken (two photos in one second).
fn free_name(dir: &Path, stem: &str) -> String {
    let mut name = format!("{stem}.jpg");
    let mut n = 2;
    while dir.join(&name).exists() {
        name = format!("{stem}-{n}.jpg");
        n += 1;
    }
    name
}

fn write_jpg(img: &image::DynamicImage, to: &Path) -> Result<(), String> {
    let part = to.with_extension("part");
    let file = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut writer = std::io::BufWriter::new(file);
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut writer, QUALITY);
    img.to_rgb8().write_with_encoder(encoder).map_err(|e| e.to_string())?;
    drop(writer);
    std::fs::rename(&part, to).map_err(|e| e.to_string())
}

/// A photo's id for the page: `galeria/<file>` (the phone's own) or `capturas/<file>` (the game's).
fn listed(folder: Option<PathBuf>, kind: &str, host: &str, sub: &str, extensions: &[&str]) -> Vec<Value> {
    let Some(dir) = folder else { return Vec::new() };
    let Ok(entries) = std::fs::read_dir(&dir) else { return Vec::new() };
    let mut photos: Vec<(u64, String)> = entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_str()?.to_owned();
            let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
            if !extensions.contains(&ext.as_str()) || name.starts_with("novo-") {
                return None;
            }
            let at = e.metadata().ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs();
            Some((at, name))
        })
        .collect();
    photos.sort_by(|a, b| b.cmp(a));
    photos.truncate(MOST_LISTED);
    photos
        .into_iter()
        .map(|(at, name)| {
            let url = format!("https://{host}/{sub}{}?v={at}", encode(&name));
            json!({ "id": format!("{kind}/{name}"), "url": url, "at": at })
        })
        .collect()
}

/// A file name in an address (spaces and the like).
fn encode(name: &str) -> String {
    name.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// `{"type":"gallery","photos":[…],"captures":[…]}`: the phone's own photos and the game's screenshots, newest
/// first (`id`, `url`, `at` in seconds).
pub fn list_message() -> String {
    let photos = listed(
        gallery_folder(),
        "galeria",
        fleet::PHOTOS_HOST,
        &format!("{}/", westplay_shared::GALLERY_FOLDER),
        &["jpg"],
    );
    let captures = listed(captures_folder(), "capturas", CAPTURES_HOST, "", &["png", "jpg", "jpeg", "bmp"]);
    json!({ "type": "gallery", "photos": photos, "captures": captures }).to_string()
}

/// The file a page's photo id names: only a plain file name in one of the two folders.
fn file_of(id: &str) -> Option<PathBuf> {
    let (kind, name) = id.split_once('/')?;
    if name.is_empty() || name.contains(['/', '\\']) || name.contains("..") {
        return None;
    }
    let dir = match kind {
        "galeria" => gallery_folder()?,
        "capturas" => captures_folder()?,
        _ => return None,
    };
    Some(dir.join(name))
}

/// Deletes one of the phone's own photos (never the game's screenshots).
pub fn delete(id: &str) -> bool {
    if !id.starts_with("galeria/") {
        return false;
    }
    file_of(id).is_some_and(|file| std::fs::remove_file(file).is_ok())
}

/// The photo `id` as the truck's or trailer's with that plate: copied, at most [`VEHICLE_WIDTH`] wide.
pub fn use_for_vehicle(id: &str, country: &str, plate: &str) -> Result<(), String> {
    let source = file_of(id).ok_or("no such photo")?;
    let name = westplay_shared::fleet_photo_file(country, plate).ok_or("no plate")?;
    let folder = fleet::photos_folder().ok_or("no Documents")?;
    let img = image::open(&source).map_err(|e| e.to_string())?;
    let img = if img.width() > VEHICLE_WIDTH {
        let height = (u64::from(img.height()) * u64::from(VEHICLE_WIDTH) / u64::from(img.width())).max(1) as u32;
        img.resize_exact(VEHICLE_WIDTH, height, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    write_jpg(&img, &folder.join(&name))?;
    // The old automatic photo (a BMP by the same plate), gone.
    let _ = std::fs::remove_file(folder.join(&name).with_extension("bmp"));
    crate::log!("[gallery] {id} is now {name}");
    Ok(())
}

/// Takes a vehicle's photo away (back to its brand's picture).
pub fn forget_vehicle(country: &str, plate: &str) {
    if let (Some(folder), Some(name)) = (fleet::photos_folder(), westplay_shared::fleet_photo_file(country, plate)) {
        let _ = std::fs::remove_file(folder.join(name));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_cannot_name_a_file_outside_the_folders() {
        assert!(file_of("galeria/../../x.jpg").is_none());
        assert!(file_of("galeria/a\\b.jpg").is_none());
        assert!(file_of("outra/x.jpg").is_none());
        assert!(file_of("galeria/").is_none());
        assert!(!delete("capturas/x.png"));
    }

    #[test]
    fn names_go_into_addresses_safely() {
        assert_eq!(encode("ets2_20261206_155803_00.png"), "ets2_20261206_155803_00.png");
        assert_eq!(encode("a b#.jpg"), "a%20b%23.jpg");
    }

    #[test]
    fn a_second_photo_in_the_same_second_gets_its_own_name() {
        let dir = std::env::temp_dir().join(format!("maxdev-gallery-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("x.jpg"), b"1").unwrap();
        assert_eq!(free_name(&dir, "x"), "x-2.jpg");
        assert_eq!(free_name(&dir, "y"), "y.jpg");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
