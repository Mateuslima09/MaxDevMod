//! What the player adjusted on the cab's and the phone's pages, for the Launcher's settings copy (owner 2026-12-25: "um
//! arquivo de recuperação… se eu desinstalo, eu perco as minhas configurações").
//!
//! The pages keep theirs in the browser's storage, which the Launcher can't read. So the host writes what the copy may
//! hold ([`KEYS`]) into [`KEPT_FILE`] in the data folder, when it changes, and puts back what the Launcher left in
//! [`RECOVER_FILE`], once, before the pages load. No account, signature, licence or password is among them.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::webview::OffscreenWebView;

pub const KEPT_FILE: &str = "ajustes-das-telas.json";
pub const RECOVER_FILE: &str = "ajustes-para-recuperar.json";
/// Where the page notes which recovery it already took: the player's later changes aren't undone by it.
const TAKEN_KEY: &str = "maxdevmod.recovered";
/// Larger than anything these ever hold.
const MOST: usize = 256 * 1024;

/// What of the pages' storage the copy holds: their settings, nothing personal.
pub const KEYS: &[&str] = &[
    "westplay-handset-prefs",
    "westplay.cabin",
    "westplay.screenFit",
    "westplay.map.view",
    "maxdevmod.maps.view",
    "maxdevmod.radar",
    "maxdevmod.radar.limits",
    "maxdevmod.radar.learned",
    "westplay.reversing",
    "westplay.spotify.volume",
    "westplay.youtubeMusic.volume",
    "maxdev.seats",
    "maxdev.phone",
    "maxdev.backpack",
];

pub type Items = BTreeMap<String, String>;

/// Left by the Launcher: `id` tells one recovery from another.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Recovery {
    pub id: String,
    pub items: Items,
}

/// Only what's in [`KEYS`], without the few personal fields those hold (Nupay's card with the player's name, whether
/// an account is signed in, the phone's calls).
pub fn cleaned(items: Items) -> Items {
    items
        .into_iter()
        .filter(|(key, value)| KEYS.contains(&key.as_str()) && value.len() <= MOST)
        .map(|(key, value)| {
            let value = match serde_json::from_str::<Value>(&value) {
                Ok(mut json) => {
                    if let Some(prefs) = json.as_object_mut().filter(|_| key == "westplay-handset-prefs") {
                        prefs.remove("nupayCard");
                        prefs.remove("tiktokSignedIn");
                    }
                    if key == "maxdev.phone"
                        && let Some(state) = json.get_mut("state").and_then(Value::as_object_mut)
                    {
                        state.remove("recents");
                    }
                    json.to_string()
                }
                Err(_) => value,
            };
            (key, value)
        })
        .collect()
}

fn read_script() -> String {
    let keys = serde_json::to_string(KEYS).expect("strings");
    format!(
        "(()=>{{if(location.host!=='westplay.cabin')return null;const o={{}};for(const k of {keys}){{\
         const v=localStorage.getItem(k);if(v!==null)o[k]=v}}return o}})()"
    )
}

/// What's kept is joined with what's there, so the fields the copy leaves out stay as they are.
fn recover_script(recovery: &Recovery) -> String {
    let id = serde_json::to_string(&recovery.id).expect("a string");
    let items = serde_json::to_string(&recovery.items).expect("strings");
    format!(
        "(()=>{{try{{if(location.host!=='westplay.cabin'||localStorage.getItem('{TAKEN_KEY}')==={id})return;\
         const is=(v)=>v&&typeof v==='object'&&!Array.isArray(v);const read=(t)=>{{try{{return JSON.parse(t)}}catch{{return null}}}};\
         for(const [k,v] of Object.entries({items})){{const n=read(v),a=read(localStorage.getItem(k));let r=v;\
         if(is(n)&&is(a)){{const j={{...a,...n}};if(is(a.state)&&is(n.state))j.state={{...a.state,...n.state}};r=JSON.stringify(j)}}\
         localStorage.setItem(k,r)}}localStorage.setItem('{TAKEN_KEY}',{id})}}catch{{}}}})()"
    )
}

/// Before the page's first load: what the Launcher asked to recover, if anything.
pub(crate) fn recover(webview: &OffscreenWebView, data_dir: &Path) {
    let Ok(text) = std::fs::read_to_string(data_dir.join(RECOVER_FILE)) else { return };
    let Ok(mut recovery) = serde_json::from_str::<Recovery>(&text) else {
        crate::log!("settings copy: {RECOVER_FILE} isn't valid, left alone");
        return;
    };
    recovery.items = cleaned(recovery.items);
    match webview.add_startup_script(&recover_script(&recovery)) {
        Ok(()) => crate::log!("settings copy: {} of the pages' settings to put back", recovery.items.len()),
        Err(e) => crate::log!("settings copy: couldn't put the pages' settings back: {e}"),
    }
}

/// Now and then: what the pages keep, written for the Launcher when it changed.
pub(crate) fn keep(webview: &OffscreenWebView, data_dir: &Path) {
    let file = data_dir.join(KEPT_FILE);
    let _ = webview.run_script(&read_script(), move |json| {
        let Ok(Some(items)) = serde_json::from_str::<Option<Items>>(&json) else { return };
        let text = serde_json::to_string(&cleaned(items)).expect("strings");
        if std::fs::read_to_string(&file).is_ok_and(|before| before == text) {
            return;
        }
        let partial = file.with_extension("json.partial");
        let _ = std::fs::write(&partial, text).and_then(|()| std::fs::rename(&partial, &file));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holds_settings_and_nothing_personal() {
        let items = Items::from([
            ("westplay-handset-prefs".into(), r#"{"look":"dark","nupayCard":{"name":"A"},"tiktokSignedIn":true}"#.into()),
            ("maxdev.phone".into(), r#"{"state":{"volume":"alto","recents":[{"at":1}]},"version":1}"#.into()),
            ("maxdev.cnh".into(), "{}".into()),
            ("westplay-handset-signature".into(), "x".into()),
            ("westplay.map.view".into(), "3d".into()),
        ]);
        let kept = cleaned(items);
        assert_eq!(kept["westplay-handset-prefs"], r#"{"look":"dark"}"#);
        assert_eq!(kept["maxdev.phone"], r#"{"state":{"volume":"alto"},"version":1}"#);
        assert_eq!(kept["westplay.map.view"], "3d");
        assert_eq!(kept.len(), 3);
    }

    #[test]
    fn scripts_quote_what_they_carry() {
        let recovery =
            Recovery { id: "a'b".into(), items: Items::from([("westplay.map.view".into(), "\"</script>'".into())]) };
        let script = recover_script(&recovery);
        assert!(script.contains(r#""a'b""#) && script.contains(r#""\"</script>'""#), "{script}");
    }

    /// Written by one browser profile, put back in a new one, once: a later change by the player stays.
    #[test]
    #[ignore = "runs WebView2"]
    fn goes_from_one_profile_to_another() {
        use crate::webview::Stage;
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
        // SAFETY: COM on this test's own thread, once, before anything uses it.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap() };
        let root = std::env::temp_dir().join(format!("maxdev-kept-page-{}", std::process::id()));
        let site = root.join("site");
        std::fs::create_dir_all(&site).unwrap();
        std::fs::write(site.join("index.html"), "<!doctype html><title>kept</title>").unwrap();
        let stage = Stage::new(320, 200).unwrap();
        let pump = |seconds: f64| {
            let until = std::time::Instant::now() + std::time::Duration::from_secs_f64(seconds);
            while std::time::Instant::now() < until {
                crate::pump_messages();
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        };
        let open = |data: &Path| {
            std::fs::create_dir_all(data).unwrap();
            let view = OffscreenWebView::new(&stage, 320, 200, &data.join("profile")).unwrap();
            view.map_folder("westplay.cabin", &site).unwrap();
            recover(&view, data);
            view.navigate("https://westplay.cabin/index.html").unwrap();
            pump(2.0);
            view
        };
        let before = root.join("before");
        let view = open(&before);
        view.evaluate(
            "localStorage.setItem('westplay-handset-prefs', JSON.stringify({look:'dark',nupayCard:{name:'A'}}));\
             localStorage.setItem('westplay.map.view','2d');localStorage.setItem('maxdev.cnh','x')",
        )
        .unwrap();
        keep(&view, &before);
        pump(1.0);
        let items: Items = serde_json::from_str(&std::fs::read_to_string(before.join(KEPT_FILE)).unwrap()).unwrap();
        assert_eq!(items.len(), 2, "{items:?}");

        let after = root.join("after");
        std::fs::create_dir_all(&after).unwrap();
        let recovery = Recovery { id: "1".into(), items };
        std::fs::write(after.join(RECOVER_FILE), serde_json::to_string(&recovery).unwrap()).unwrap();
        let view = open(&after);
        assert_eq!(view.evaluate("localStorage.getItem('westplay.map.view')").unwrap(), "\"2d\"");
        assert_eq!(view.evaluate("JSON.parse(localStorage.getItem('westplay-handset-prefs')).look").unwrap(), "\"dark\"");
        view.evaluate("localStorage.setItem('westplay.map.view','3d')").unwrap();
        view.navigate("https://westplay.cabin/index.html").unwrap();
        pump(1.5);
        assert_eq!(view.evaluate("localStorage.getItem('westplay.map.view')").unwrap(), "\"3d\"");
    }
}
