//! WestPlay's own people for the Modo Personagem (owner 2026-11-05: "a character of our own", then a woman too):
//! each a model, its skeleton and its animations made in Blender and converted with SCS's tools
//! (`docs/personagem/PERSONAGEM_PROPRIO.md`), put in WestPlay's mod with a `mover_model` per animation, as the game's
//! walking passers-by are laid out (`mover.m_walk_06`: a model and an animation each).
//!
//! Not part of WestPlay: the converted files are read from a folder on this PC ([`dir`]), and the mod has a person
//! only when their files are there. Their animations are Mixamo's for now, fine to test with but not to hand out in
//! an open mod (the licence note in that document), so none of them is in WestPlay's sources or its releases.

use std::path::{Path, PathBuf};

/// One of WestPlay's own people: where their files are in the game's file system, their model and the same body
/// without the head (seen in first person, the camera where the head is: owner 2026-11-05, "see the arms, the
/// legs"), and the first part of their movers' names (`mover.<prefix>_<animation>`, and `<prefix>f_` the
/// headless body's: a unit name's parts are 12 characters at most, or the game drops the file); and both with a phone
/// in the right hand, for the phone's animations (`PHONE_ANIMATIONS`; owner 2026-11-05: "not pull the phone out of
/// nowhere").
pub struct Person {
    pub dir: &'static str,
    pub model: &'static str,
    pub body: &'static str,
    pub phone: &'static str,
    pub phone_body: &'static str,
    /// The headless body holding the pump's nozzle, for filling the tank on foot (`fuel`; owner 2026-11-12).
    pub nozzle_body: &'static str,
    pub prefix: &'static str,
}

/// WestPlay's own people, in the order the player chooses among them (`westplay_shared::CHARACTER_PEOPLE`: each
/// one's walking mover, `<prefix>_walk`).
pub const PEOPLE: [Person; 8] = [
    // The tattooed man (owner 2026-11-06, in place of the first man, `wp`).
    Person {
        dir: "model/westplay/tatuado",
        model: "wt_player.pmd",
        body: "wt_body.pmd",
        phone: "wt_phone.pmd",
        phone_body: "wt_phbody.pmd",
        nozzle_body: "wt_nzbody.pmd",
        prefix: "wt",
    },
    Person {
        dir: "model/westplay/woman",
        model: "wm_player.pmd",
        body: "wm_body.pmd",
        phone: "wm_phone.pmd",
        phone_body: "wm_phbody.pmd",
        nozzle_body: "wm_nzbody.pmd",
        prefix: "wm",
    },
    // The cowboy (owner 2026-11-06, the third: his own Mixamo rig, the tattooed man's animations).
    Person {
        dir: "model/westplay/cowboy",
        model: "wc_player.pmd",
        body: "wc_body.pmd",
        phone: "wc_phone.pmd",
        phone_body: "wc_phbody.pmd",
        nozzle_body: "wc_nzbody.pmd",
        prefix: "wc",
    },
    // The man in black with the wide hat (owner 2026-11-14, the sixth model: his own Mixamo rig, the tattooed man's
    // animations, as the cowboy).
    Person {
        dir: "model/westplay/chapeu",
        model: "wh_player.pmd",
        body: "wh_body.pmd",
        phone: "wh_phone.pmd",
        phone_body: "wh_phbody.pmd",
        nozzle_body: "wh_nzbody.pmd",
        prefix: "wh",
    },
    // The stout man with the beard and the denim jacket (owner 2026-11-14, the fifth model): made as the man in black.
    Person {
        dir: "model/westplay/gordinho",
        model: "wg_player.pmd",
        body: "wg_body.pmd",
        phone: "wg_phone.pmd",
        phone_body: "wg_phbody.pmd",
        nozzle_body: "wg_nzbody.pmd",
        prefix: "wg",
    },
    // The woman in the hard hat and safety vest (owner 2026-11-20, the seventh model: her own Mixamo rig, "2 Chain
    // Fingers" as the woman's, with the woman's animations).
    Person {
        dir: "model/westplay/obra",
        model: "wo_player.pmd",
        body: "wo_body.pmd",
        phone: "wo_phone.pmd",
        phone_body: "wo_phbody.pmd",
        nozzle_body: "wo_nzbody.pmd",
        prefix: "wo",
    },
    // The MaxDevMod branded man with orange shirt and black cap (owner 2026-11-29: his own "3 Chain Fingers" Mixamo
    // rig, with the tattooed man's animations).
    Person {
        dir: "model/westplay/maxdevmod",
        model: "wx_player.pmd",
        body: "wx_body.pmd",
        phone: "wx_phone.pmd",
        phone_body: "wx_phbody.pmd",
        nozzle_body: "wx_nzbody.pmd",
        prefix: "wx",
    },
    // The base man whose clothes will change (owner 2026-12-25, `docs/personagem/BASE.md`): a test with one outfit, on
    // the MaxDevMod man's skeleton, bone for bone, with his animations.
    Person {
        dir: "model/westplay/base",
        model: "wb_player.pmd",
        body: "wb_body.pmd",
        phone: "wb_phone.pmd",
        phone_body: "wb_phbody.pmd",
        nozzle_body: "wb_nzbody.pmd",
        prefix: "wb",
    },
];

/// The materials' folder (the converter's, for every model).
const MATERIALS: &str = "automat";
/// The animations a person may have, by name (`anim/<name>.pma`): walking, standing, running; stopping, the phone
/// standing and walking with it, jumping on the move (none standing still: the standard, owner 2026-11-06), crouching
/// (the woman's: owner 2026-11-05); and
/// walking into standing, one piece for each eighth of the walk's cycle (`tools/personagem/transicao_parar.py`:
/// owner 2026-11-06, "no sudden change to standing").
const ANIMATIONS: [&str; 31] = [
    // The shop's clerk passing things over the scanner (`caixa/passa.py`, 2026-12-30): the woman's alone.
    "scan",
    // Lying relaxed on the hotel bed (`gerar_deitado.js`): watching TV without sleeping.
    "lie",
    // The wheel's gestures (`gestos.py`, 2026-12-24): from standing and back to it, and the gestures themselves.
    "gesture1", "gesture2",
    // Walking with them (`gestos_andando.py`, 2026-12-24): raised and lowered, walked with, set off with and stopped with.
    "gwalk1", "gwalk2", "gwalk3",
    // From standing into a gait, and the phone into the pocket (`sair_e_guardar.py`, 2026-12-22).
    "go", "putin", "putout",
    // Cranking the trailer's legs (`girar_manivela.py`, 2026-12-24): to the crank and from it, a turn up, a turn down.
    "crank", "crup", "crdown",
    // The phone out of it (`pegar_celular.py`, 2026-12-23).
    "take", "raise",
    // From one gait to another on the move (`passo_v3.py`, 2026-12-22).
    "shift",
    "walk", "idle", "run", "stop", "text", "txwalk", "jumprun", "crouch", "settle", "cwalk", "cstart", "csettle", "work",
    // Filling the tank on foot, the nozzle in the hand (`tools/personagem/abastecer.py`): seen in first person.
    "fuel",
    // And walking with it.
    "nzwalk",
];
/// The phone's animations: standing with it and walking with it.
const PHONE_ANIMATIONS: [&str; 4] = ["text", "txwalk", "putin", "raise"];

/// The folder the converted files are read from: `%LOCALAPPDATA%\WestPlay\personagem`, laid out as the game's file
/// system (`model/westplay/<person>/…`, `automat/…`), as SCS's converter leaves them (its `@cache`).
pub fn dir() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("WestPlay").join("personagem"))
}

/// The people's files for the mod: the converted ones in [`dir`], each by its path in the game's file system and where
/// it is on this PC (some 480 MB together: read one at a time, never all held; owner 2026-12-24, "using so much
/// memory"), and their movers (path, text). None if no model is there.
pub struct People {
    pub files: Vec<(String, PathBuf)>,
    pub movers: (String, Vec<u8>),
}

/// The people on this PC ([`People`]).
pub fn people() -> Option<People> {
    people_in(&dir()?)
}

/// Whether the mod in `ours` has every one of the people's files as it is now, each read and compared by itself.
pub fn current(ours: &westplay_mapdata::files::GameFiles) -> bool {
    let Some(people) = people() else { return true };
    let same = |path: &str, bytes: &[u8]| ours.read(path).ok().flatten().as_deref() == Some(bytes);
    same(&people.movers.0, &people.movers.1)
        && people.files.iter().all(|(path, file)| std::fs::read(file).is_ok_and(|bytes| same(path, &bytes)))
}

/// Every file in [`dir`] by its size and when it was changed: a person re-exported (new animations, a model fixed)
/// is seen by it without reading the files (owner 2026-11-06: the phone fixed in her hand, and the mod not made
/// again until the app was restarted).
pub fn stamp() -> Vec<(PathBuf, u64, Option<std::time::SystemTime>)> {
    fn walk(at: &Path, out: &mut Vec<(PathBuf, u64, Option<std::time::SystemTime>)>) {
        let Ok(entries) = std::fs::read_dir(at) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if let Ok(metadata) = entry.metadata() {
                out.push((path, metadata.len(), metadata.modified().ok()));
            }
        }
    }
    let mut out = Vec::new();
    if let Some(dir) = dir() {
        walk(&dir, &mut out);
    }
    out.sort();
    out
}

/// [`people`], from `dir`.
fn people_in(dir: &Path) -> Option<People> {
    let present: Vec<&Person> =
        PEOPLE.iter().filter(|person| dir.join(person.dir).join(person.model).is_file()).collect();
    if present.is_empty() {
        return None;
    }
    let mut files = Vec::new();
    for person in &present {
        gather(dir, &dir.join(person.dir), &mut files);
    }
    gather(dir, &dir.join(MATERIALS), &mut files);
    files.sort();
    let mut text = String::from("SiiNunit\n{\n");
    for person in present {
        for name in ANIMATIONS
            .into_iter()
            .filter(|name| {
                let file = dir.join(person.dir).join("anim").join(format!("{name}.pma"));
                file.is_file() && plays(person, name, &file)
            })
        {
            // The phone's animations with the phone in the hand, if that model is there.
            let there = |model: &str| dir.join(person.dir).join(model).is_file();
            let phone = PHONE_ANIMATIONS.contains(&name);
            let nozzle = format!("{}_nozzle.pmd", person.prefix);
            let (model, body) = match phone {
                true => (
                    if there(person.phone) { person.phone } else { person.model },
                    if there(person.phone_body) { person.phone_body } else { person.body },
                ),
                // The nozzle in the hand: in the model where that was made (`wb`, owner 2026-12-26); the others' hand is
                // where the plugin puts the one on its own (`hose_end`, owner 2026-12-27), their old models not used.
                false if ["fuel", "nzwalk"].contains(&name) && there(&nozzle) && there(person.nozzle_body) => {
                    (nozzle.as_str(), person.nozzle_body)
                }
                false => (person.model, person.body),
            };
            text += &mover(person.dir, model, person.prefix, name, name);
            // And in first person, the headless body, if it's there.
            if there(body) {
                text += &mover(person.dir, body, &format!("{}f", person.prefix), name, name);
            }
            // The shop's basket is carried by the nozzle's hand, without the nozzle: where it's in the model, two more.
            if model == nozzle {
                let basket = if name == "fuel" { "bsk" } else { "bskwalk" };
                text += &mover(person.dir, person.model, person.prefix, basket, name);
                if there(person.body) {
                    text += &mover(person.dir, person.body, &format!("{}f", person.prefix), basket, name);
                }
            }
        }
    }
    // The game reads the `mover.*.sii` of `/def/world/` (the flashlight's is `mover.westplay.sii`).
    Some(People { files, movers: ("def/world/mover.westplay_player.sii".into(), (text + "}\n").into_bytes()) })
}

/// The frames the plugin counts on in the animations in pieces, seeking into each (`character/animation.rs`:
/// `MAN_SETTLE`, `Shift`, `CROUCH_WALKING`); the tattooed man has his own crouch (`WT_CROUCH_WALKING`, its way in too).
fn pieces(prefix: &str, name: &str) -> Option<u32> {
    let tattooed = prefix == "wt";
    match name {
        "settle" => Some(32 * 44),
        "shift" => Some(if tattooed { 64 * 28 } else { 32 * 28 }),
        "csettle" => Some(if tattooed { 8 * 40 } else { 8 * 10 }),
        "go" => Some(64 * 43),
        "putin" => Some(40 * 28),
        "putout" => Some(40 * 25),
        "take" => Some(48 * 28),
        "raise" => Some(48 * 25),
        "crank" => Some(32 * 42 + 16 * 32),
        "crup" | "crdown" => Some(61),
        "gesture1" => Some(4108),
        "gesture2" => Some(2870),
        "gwalk1" => Some(4880),
        "gwalk2" => Some(1024),
        "gwalk3" => Some(14_510),
        "cstart" => Some(if tattooed { 12 } else { 10 }),
        _ => None,
    }
}

/// Whether the plugin can play this animation: an older file of the pieces' has fewer frames, and the plugin seeking
/// past its end showed any pose at all, a teleport at each stop (owner 2026-12-21: the files from before 2026-12-11
/// had come back with the PC's formatting). Such a file gets no mover: the person stops without it.
fn plays(person: &Person, name: &str, file: &Path) -> bool {
    let Some(frames) = pieces(person.prefix, name) else { return true };
    // A `.pma`: its version, then its frames (u32 each).
    let mut start = [0u8; 8];
    let read = std::fs::File::open(file).and_then(|mut file| std::io::Read::read_exact(&mut file, &mut start));
    read.is_ok() && start[4..] == frames.to_le_bytes()
}

/// Every file under `at`, by its path from `root` (with `/`).
fn gather(root: &Path, at: &Path, files: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = std::fs::read_dir(at) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            gather(root, &path, files);
        } else if let Ok(relative) = path.strip_prefix(root) {
            let name = relative.components().map(|part| part.as_os_str().to_string_lossy()).collect::<Vec<_>>();
            files.push((name.join("/"), path.clone()));
        }
    }
}

/// A mover for one animation: a person's model (in `dir`), played with it, named `<prefix>_<name>`.
fn mover(dir: &str, model: &str, prefix: &str, name: &str, animation: &str) -> String {
    format!(
        "mover_model : mover.{prefix}_{name}\n{{\n\tmover_name: \"westplay {prefix} {name}\"\n\tmodel_desc: \"/{dir}/{model}\"\n\tmodel_anim: \"/{dir}/anim/{animation}.pma\"\n}}\n\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The people's files in `dir`, read, their movers last.
    fn files_in(dir: &Path) -> Vec<(String, Vec<u8>)> {
        people_in(dir).map_or_else(Vec::new, |people| {
            let read = people.files.into_iter().map(|(path, file)| (path, std::fs::read(file).unwrap()));
            read.chain([people.movers]).collect()
        })
    }

    #[test]
    fn the_people_the_player_walks_as_are_ours_walking() {
        let people = westplay_shared::CHARACTER_PEOPLE;
        assert_eq!(people.len(), PEOPLE.len());
        for (name, person) in people.iter().zip(&PEOPLE) {
            assert_eq!(*name, format!("{}_walk", person.prefix));
        }
    }

    /// The game drops a whole `.sii` with a unit name it can't read ("is in wrong format"): each part 1 to 12 of
    /// `a-z`, `0-9`, `_` (ETS2 1.61 dropped `mover.wp_player_walk` and the flashlight's `mover.wp_flashlight`).
    #[test]
    fn every_unit_name_of_ours_is_one_the_game_reads() {
        let readable = |unit: &str| {
            unit.split('.').all(|part| {
                (1..=12).contains(&part.len())
                    && part.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            })
        };
        let mut units: Vec<String> = PEOPLE
            .iter()
            .flat_map(|person| {
                ANIMATIONS.iter().flat_map(move |name| {
                    [format!("mover.{}_{name}", person.prefix), format!("mover.{}f_{name}", person.prefix)]
                })
            })
            .collect();
        units.extend([crate::flashlight::MOVER.to_owned(), crate::flashlight::LIGHT.to_owned(), crate::nozzle::MOVER.to_owned()]);
        units.push(crate::chair::MOVER.to_owned());
        units.extend(westplay_shared::shop_room::MOVERS.map(str::to_owned));
        units.extend(westplay_shared::hotel_room::MOVERS.map(str::to_owned));
        units.extend((0..westplay_shared::shop_room::STATIONS * 4).map(westplay_shared::shop_room::outside));
        units.extend((0..=10).flat_map(|count| (0..11).map(move |item| westplay_shared::shop_room::run(item, count))));
        units.push(westplay_shared::shop_room::BASKET.to_owned());
        units.extend(westplay_shared::CHARACTER_PEOPLE.iter().map(|name| format!("mover.{name}")));
        for unit in &units {
            assert!(readable(unit), "{unit}");
        }
        assert!(!readable("mover.wp_player_walk"));
    }

    #[test]
    fn no_model_no_person() {
        let dir = std::env::temp_dir().join("westplay_own_character_none");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(files_in(&dir).is_empty());
    }

    #[test]
    fn each_persons_converted_files_and_a_mover_per_animation() {
        let dir = std::env::temp_dir().join("westplay_own_character_some");
        let _ = std::fs::remove_dir_all(&dir);
        let [man, woman, _cowboy, _hat, _stout, _builder, _maxdevmod, _base] = &PEOPLE;
        for person in [man, woman] {
            std::fs::create_dir_all(dir.join(person.dir).join("anim")).unwrap();
            std::fs::write(dir.join(person.dir).join(person.model), b"pmd").unwrap();
            std::fs::write(dir.join(person.dir).join("anim/walk.pma"), b"pma").unwrap();
        }
        std::fs::write(dir.join(woman.dir).join("anim/text.pma"), b"pma").unwrap();
        std::fs::write(dir.join(man.dir).join(man.body), b"pmd").unwrap();
        std::fs::create_dir_all(dir.join("automat/e0")).unwrap();
        std::fs::write(dir.join("automat/e0/a.mat"), b"mat").unwrap();
        let files = files_in(&dir);
        let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(
            names,
            [
                "automat/e0/a.mat",
                "model/westplay/tatuado/anim/walk.pma",
                "model/westplay/tatuado/wt_body.pmd",
                "model/westplay/tatuado/wt_player.pmd",
                "model/westplay/woman/anim/text.pma",
                "model/westplay/woman/anim/walk.pma",
                "model/westplay/woman/wm_player.pmd",
                "def/world/mover.westplay_player.sii"
            ]
        );
        let movers = String::from_utf8(files.last().unwrap().1.clone()).unwrap();
        assert!(movers.contains("mover_model : mover.wt_walk\n"));
        assert!(movers.contains("mover_model : mover.wm_walk\n") && movers.contains("mover_model : mover.wm_text\n"));
        assert!(movers.contains("model_anim: \"/model/westplay/woman/anim/text.pma\""));
        assert!(!movers.contains("wt_idle") && !movers.contains("wt_text"));
        // The man's headless body walks in first person; the woman has none here.
        assert!(
            movers.contains(
                "mover_model : mover.wtf_walk
"
            ) && movers.contains("model_desc: \"/model/westplay/tatuado/wt_body.pmd\"")
        );
        assert!(!movers.contains("mover.wmf_"));
    }

    #[test]
    fn an_old_file_of_the_pieces_is_not_played() {
        let dir = std::env::temp_dir().join("westplay_own_character_old");
        let _ = std::fs::remove_dir_all(&dir);
        let man = &PEOPLE[0];
        std::fs::create_dir_all(dir.join(man.dir).join("anim")).unwrap();
        std::fs::write(dir.join(man.dir).join(man.model), b"pmd").unwrap();
        let movers = |frames: u32| {
            let bytes = [5u32.to_le_bytes(), frames.to_le_bytes()].concat();
            std::fs::write(dir.join(man.dir).join("anim/settle.pma"), bytes).unwrap();
            String::from_utf8(files_in(&dir).last().unwrap().1.clone()).unwrap()
        };
        assert!(!movers(80).contains("wt_settle"));
        assert!(movers(1408).contains("wt_settle"));
    }

    #[test]
    fn the_phone_animations_have_the_phone_in_the_hand() {
        let dir = std::env::temp_dir().join("westplay_own_character_phone");
        let _ = std::fs::remove_dir_all(&dir);
        let woman = &PEOPLE[1];
        std::fs::create_dir_all(dir.join(woman.dir).join("anim")).unwrap();
        for model in [woman.model, woman.body, woman.phone, woman.phone_body] {
            std::fs::write(dir.join(woman.dir).join(model), b"pmd").unwrap();
        }
        for anim in ["walk", "text"] {
            std::fs::write(dir.join(woman.dir).join(format!("anim/{anim}.pma")), b"pma").unwrap();
        }
        let movers = String::from_utf8(files_in(&dir).last().unwrap().1.clone()).unwrap();
        let model_of = |unit: &str| {
            let at = movers
                .find(&format!(
                    "mover.{unit}
"
                ))
                .unwrap();
            movers[at..].lines().find_map(|line| line.trim().strip_prefix("model_desc: ")).unwrap().to_owned()
        };
        assert!(model_of("wm_text").ends_with("wm_phone.pmd\""));
        assert!(model_of("wmf_text").ends_with("wm_phbody.pmd\""));
        assert!(model_of("wm_walk").ends_with("wm_player.pmd\""));
    }

    #[test]
    fn only_the_people_whose_model_is_there() {
        let dir = std::env::temp_dir().join("westplay_own_character_woman");
        let _ = std::fs::remove_dir_all(&dir);
        let woman = &PEOPLE[1];
        std::fs::create_dir_all(dir.join(woman.dir).join("anim")).unwrap();
        std::fs::write(dir.join(woman.dir).join(woman.model), b"pmd").unwrap();
        std::fs::write(dir.join(woman.dir).join("anim/walk.pma"), b"pma").unwrap();
        let movers = String::from_utf8(files_in(&dir).last().unwrap().1.clone()).unwrap();
        assert!(movers.contains("mover.wm_walk") && !movers.contains("mover.wt_"));
    }
}
