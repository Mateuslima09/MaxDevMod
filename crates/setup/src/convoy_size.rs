//! How many players a Convoy the game lists may have (`uset g_max_convoy_size` in the game's `config.cfg`, in
//! Documents beside its profiles; owner 2026-12-20: big servers, such as RBR's, only show in the game's list with
//! 128, the game's own is 8). The Launcher's Multijogador screen reads and sets it, with the game closed (the game
//! writes its options back as it closes: one changed while it runs would be lost). Only that line changes.

use std::path::{Path, PathBuf};

use crate::game::Kind;

/// The game's option, as it writes it.
const OPTION: &str = "g_max_convoy_size";
/// The sizes offered: the game's own, and the most it takes.
pub const SIZES: [u32; 2] = [8, 128];

/// The size set for ETS2 (the first `config.cfg` found in the folders that may be Documents), if it says one.
pub fn read() -> Option<u32> {
    crate::places::documents_folders()
        .into_iter()
        .map(|documents| documents.join(Kind::Ets2.name()).join("config.cfg"))
        .find_map(|file| std::fs::read_to_string(file).ok())
        .and_then(|text| size_in(&text))
}

/// Sets `size` in each game's options found, the games closed; the files changed.
pub fn set(size: u32) -> Result<Vec<PathBuf>, &'static str> {
    if !SIZES.contains(&size) {
        return Err("tamanhoInvalido");
    }
    if crate::game::running() {
        return Err("jogoAberto");
    }
    let mut changed = Vec::new();
    for documents in crate::places::documents_folders() {
        for game in Kind::ALL {
            let file = documents.join(game.name()).join("config.cfg");
            if let Ok(true) = set_in(&file, size) {
                changed.push(file);
            }
        }
    }
    if changed.is_empty() && read() != Some(size) {
        return Err("semConfig");
    }
    Ok(changed)
}

/// Sets it in one `config.cfg` (if there is one); whether it changed.
fn set_in(file: &Path, size: u32) -> std::io::Result<bool> {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e),
    };
    let Some(new) = with_size(&text, size) else { return Ok(false) };
    std::fs::write(file, new)?;
    Ok(true)
}

/// The size an options file says.
fn size_in(text: &str) -> Option<u32> {
    text.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        (words.next() == Some("uset") && words.next() == Some(OPTION))
            .then(|| words.next()?.trim_matches('"').parse().ok())
            .flatten()
    })
}

/// The options with the size set: its line changed, or added at the end; `None` if it already says it.
fn with_size(text: &str, size: u32) -> Option<String> {
    if size_in(text) == Some(size) {
        return None;
    }
    let wanted = format!("uset {OPTION} \"{size}\"");
    let mut found = false;
    let mut out: String = text
        .split_inclusive('\n')
        .map(|line| {
            let content = line.trim_end_matches(['\r', '\n']);
            let mut words = content.split_whitespace();
            if words.next() == Some("uset") && words.next() == Some(OPTION) {
                found = true;
                return format!("{wanted}{}", &line[content.len()..]);
            }
            line.to_owned()
        })
        .collect();
    if !found {
        let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
        if !out.is_empty() && !out.ends_with('\n') {
            out.push_str(newline);
        }
        out.push_str(&wanted);
        out.push_str(newline);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_size_is_read_changed_or_added_and_nothing_else_moves() {
        let text = "uset g_lang \"pt_br\"\r\nuset g_max_convoy_size \"8\"\r\nuset g_fov \"65\"\r\n";
        assert_eq!(size_in(text), Some(8));
        let new = with_size(text, 128).unwrap();
        assert_eq!(new, "uset g_lang \"pt_br\"\r\nuset g_max_convoy_size \"128\"\r\nuset g_fov \"65\"\r\n");
        assert_eq!(with_size(&new, 128), None, "already set");
        let added = with_size("uset g_lang \"pt_br\"\n", 128).unwrap();
        assert_eq!(added, "uset g_lang \"pt_br\"\nuset g_max_convoy_size \"128\"\n");
        assert_eq!(size_in(&added), Some(128));
    }

    #[test]
    fn only_the_sizes_offered() {
        assert_eq!(set(50), Err("tamanhoInvalido"));
    }
}
