//! The PX radio's app on the phone (`ui/src/handset/RadioPxApp.tsx`), told to and from the plugin's radio
//! (`crates/plugin/src/radio_px`) by two files in the game's own MaxDevMod folder: the app's presses go in
//! `radio-px-app.txt`, a line each (`number action value`, the last ones kept), and the radio as it is comes from
//! `radio-px.txt`, which the plugin writes.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// The presses kept in the file: the plugin looks eight times a second.
const KEPT: usize = 40;

static PRESSES: Mutex<(u64, Vec<String>)> = Mutex::new((0, Vec::new()));

/// The games' folders (the real Documents, OneDrive's or not: the plugin's `log::game_dir`).
fn folders() -> Vec<PathBuf> {
    let documents = westplay_setup::places::documents()
        .or_else(|| std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join("Documents")));
    let Some(root) = documents.map(|d| d.join("MaxDevMod")) else { return Vec::new() };
    ["ets2", "ats"].into_iter().map(|game| root.join(game)).filter(|folder| folder.is_dir()).collect()
}

/// A press of the app's: `estado` only asks. The radio as it is, for the page (`None`: never seen by the plugin).
pub(crate) fn press(action: &str, value: Option<f64>) -> Option<String> {
    let folders = folders();
    if action != "estado" && action.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') {
        let mut presses = PRESSES.lock().unwrap_or_else(|e| e.into_inner());
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        presses.0 = now.max(presses.0 + 1);
        let line = format!("{} {action} {}", presses.0, value.filter(|v| v.is_finite()).unwrap_or(0.0));
        presses.1.push(line);
        let extra = presses.1.len().saturating_sub(KEPT);
        presses.1.drain(..extra);
        let text = presses.1.join("\n") + "\n";
        for folder in &folders {
            write_whole(&folder.join("radio-px-app.txt"), &text);
        }
    }
    // The game last played: its file the newest.
    let newest = folders
        .iter()
        .map(|folder| folder.join("radio-px.txt"))
        .filter_map(|file| Some((std::fs::metadata(&file).ok()?.modified().ok()?, file)))
        .max()?;
    message(&std::fs::read_to_string(newest.1).ok()?)
}

/// Never read half written: made beside it, then put in its place.
fn write_whole(file: &Path, text: &str) {
    let temp = file.with_extension("tmp");
    if std::fs::write(&temp, text).is_ok() {
        let _ = std::fs::rename(&temp, file);
    }
}

/// The page's message, from the plugin's file.
fn message(text: &str) -> Option<String> {
    let said: BTreeMap<&str, &str> = text.lines().filter_map(|line| line.split_once('=')).collect();
    let n = |name: &str| said.get(name).and_then(|v| v.trim().parse::<i64>().ok());
    let place: Vec<f64> = said.get("lugar")?.split(' ').filter_map(|v| v.parse().ok()).collect();
    if place.len() != 7 {
        return None;
    }
    Some(
        serde_json::json!({
            "type": "radioPx",
            "on": n("ligado")? != 0,
            "hud": n("hud")? != 0,
            "locked": n("travado")? != 0,
            "rest": n("descanso")?,
            "keyTalk": n("tecla_falar")?,
            "keyUse": n("tecla_mexer")?,
            "channel": n("canal")?,
            "khz": n("khz")?,
            "mode": n("modo")?,
            "beep": n("bipe")?,
            "volume": n("volume")?,
            "squelch": n("squelch")?,
            // Not there before the plugin had it.
            "hiss": n("chiado").unwrap_or(5),
            "bright": n("brilho")?,
            "mute": n("mudo")? != 0,
            "listening": n("ouvindo")?,
            "gameRadio": n("radio_jogo").unwrap_or(0) != 0,
            "keyGame": n("tecla_jogo").unwrap_or(0),
            "place": place,
        })
        .to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plugins_file_is_told_to_the_page() {
        let text = "ligado=1\nhud=1\ntravado=0\ndescanso=0\ntecla_falar=45\ntecla_mexer=36\ncanal=19\ncanal_antes=19\nkhz=27185\nmodo=0\nbipe=1\nvolume=6\nsquelch=4\nchiado=7\nbrilho=3\nmudo=0\nvarrendo=0\nouvindo=0\nlugar=0.36 -0.36 -0.58 -24 14 0 100\n";
        let said: serde_json::Value = serde_json::from_str(&message(text).unwrap()).unwrap();
        assert_eq!((said["on"].as_bool(), said["khz"].as_i64()), (Some(true), Some(27185)));
        assert_eq!(said["hiss"].as_i64(), Some(7));
        assert_eq!((said["gameRadio"].as_bool(), said["keyGame"].as_i64()), (Some(false), Some(0)), "an older plugin's");
        assert_eq!(said["place"][6].as_f64(), Some(100.0));
        assert_eq!(message("ligado=1\n"), None);
    }
}
