//! The map's speed cameras, for the cab's radar warnings (owner 2026-12-02: "Radar de 60 km/h à frente", with a
//! voice, a beep or only on the screen). The game builds a speed camera as a sign at the roadside whose model is a
//! camera: the models in its `speedcamera` folders (`/model/speedcamera/speedcamera_hw_de.pmd`,
//! `/model2/speedcamera/speed_camera_01_lu_lux.pmd`), and a few among the traffic signs named for one
//! (`/model/sign/traffic/fr/speed_radar_fr.pmd`). The signs that only warn of one ahead
//! (`speedcamera_sign_de.pmd`, `speed_camera_warning_it.pmd`) and the cameras that watch something else (a hard
//! shoulder's, a toll's) aren't. A map mod's own (`radar_60`, "lombada eletronica") go by the same words.
//!
//! Written beside the map's tiles as `radars.json`: each camera's point on the ground (the game's x and z,
//! metres), the way its sign faces (degrees, the game's heading: 0 north, turning left), and the speed limit its
//! name gives (km/h; 0 none: the cab takes the road's, as the game's navigation says it).

use serde_json::{Value, json};

use crate::geometry::{node_forward, node_point};
use crate::sector::ItemData;
use crate::world::Map;

/// Words a camera's name or model has (lower case; spaces, `_` and `-` alike).
const CAMERA_WORDS: [&str; 7] =
    ["speedcamera", "speed camera", "speed radar", "radar", "lombada eletronica", "fotossensor", "pardal"];
/// Words of the signs and cameras that aren't a speed camera themselves: a warning of one ahead, its end, a
/// camera watching a hard shoulder, a toll, the traffic (CCTV), the weather.
const NOT_CAMERA_WORDS: [&str; 15] = [
    "limits",
    "plus",
    "sign",
    "warning",
    "end",
    "placa",
    "aviso",
    "surveillance",
    "shoulder",
    "toll",
    "thermal",
    "weather",
    "measure",
    "meter",
    "board",
];

/// Whether a sign model (its `sign_name` and `model_desc`, quoted or not) is a speed camera.
pub fn is_speed_camera(name: &str, model: &str) -> bool {
    let text = format!("{} {}", words(name), words(model.rsplit('/').next().unwrap_or(model)));
    let folder = model.to_ascii_lowercase().contains("/speedcamera/");
    let named = CAMERA_WORDS.iter().any(|word| text.contains(word));
    let other = NOT_CAMERA_WORDS.iter().any(|word| text.split(' ').any(|part| part.starts_with(word)));
    (folder || named) && !other
}

/// Whether the texts a sign's fields lead to in the game's memory (a protected map's sign: live.rs) are a speed
/// camera's, and the limit they give (km/h, 0 none). A path is judged by its file's name, any other text as a
/// name. One that names a camera and none a warning of one (a warning sign's model is in the cameras' folder too).
pub fn camera_in_texts(texts: &[&str]) -> Option<u16> {
    let judge = |text: &&str| {
        let path = text.contains('/') || text.ends_with(".pmd");
        if path { is_speed_camera("", text) } else { is_speed_camera(text, "") }
    };
    let warning = |text: &&str| {
        let file = words(text.rsplit('/').next().unwrap_or(text));
        CAMERA_WORDS.iter().any(|word| file.contains(word))
            && NOT_CAMERA_WORDS.iter().any(|word| file.split(' ').any(|part| part.starts_with(word)))
    };
    if !texts.iter().any(judge) || texts.iter().any(warning) {
        return None;
    }
    Some(texts.iter().map(|text| limit_in_name(text.rsplit('/').next().unwrap_or(text))).find(|&l| l > 0).unwrap_or(0))
}

/// A name's words: lower case, separated by single spaces (`_`, `-`, `.`, `/` and quotes alike), and the "speed
/// camera" written apart (`speed_camera`) or together.
fn words(text: &str) -> String {
    let lower = text.trim_matches('"').to_ascii_lowercase();
    let spaced: String = lower.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' }).collect();
    spaced.split_whitespace().collect::<Vec<_>>().join(" ").replace("speed camera", "speedcamera")
}

/// The speed limit a camera's name gives (`speed_camera_70`, "radar 60"), km/h; 0 none. A number from 20 to 130
/// that's a multiple of ten, on its own: not a model's number (`_01`) or a year.
pub fn limit_in_name(name: &str) -> u16 {
    let text = words(name);
    text.split(' ')
        .filter_map(|part| part.strip_suffix("kmh").or(part.strip_suffix("km")).unwrap_or(part).parse::<u16>().ok())
        .find(|n| (20..=130).contains(n) && n % 10 == 0)
        .unwrap_or(0)
}

/// One speed camera on the map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radar {
    /// The game's x and z, metres.
    pub at: [f32; 2],
    /// The way its sign faces, degrees: 0 north (-z), 90 west (-x), as the game's heading turns.
    pub facing: f32,
    /// km/h, 0 when its name doesn't say.
    pub limit: u16,
}

/// Two cameras nearer than this are one (metres): a gantry's cameras over each lane, a camera and its twin
/// sign for the other side.
const SAME_CAMERA: f32 = 12.0;

/// The speed cameras among `map`'s signs (the export keeps only those: world.rs), `limit_of` giving each model's
/// limit (km/h, 0 none).
pub fn radars(map: &Map, limit_of: impl Fn(u64) -> u16) -> Vec<Radar> {
    let mut found: Vec<Radar> = Vec::new();
    for item in &map.items {
        let ItemData::Sign { model, node } = item.data else { continue };
        let Some(node) = map.nodes.get(&node) else { continue };
        let at = node_point(node);
        let forward = node_forward(node);
        let facing = (-forward[0]).atan2(-forward[1]).to_degrees().rem_euclid(360.0);
        let limit = limit_of(model);
        let radar = Radar { at, facing, limit };
        if found.iter().any(|other| (other.at[0] - at[0]).hypot(other.at[1] - at[1]) < SAME_CAMERA) {
            continue;
        }
        found.push(radar);
    }
    found
}

/// The cameras as `radars.json` has them: `[x, z, facing, limit]`, a tenth of a metre and a degree.
pub fn to_json(radars: &[Radar]) -> Value {
    let round = |v: f32| (f64::from(v) * 10.0).round() / 10.0;
    Value::Array(
        radars.iter().map(|r| json!([round(r.at[0]), round(r.at[1]), f64::from(r.facing).round(), r.limit])).collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cameras_from_the_games_own_models() {
        // Real models of ETS2 1.62's def/world/sign*.sii.
        let cameras = [
            ("Speedcamera hw de", "/model/speedcamera/speedcamera_hw_de.pmd"),
            ("speed camera 01 lu", "/model2/speedcamera/speed_camera_01_lu_lux.pmd"),
            ("speedcamera_3way_hw_01_it", "/model2/speedcamera/speedcamera_3way_hw_01_it.pmd"),
            ("speed radar fr", "/model/sign/traffic/fr/speed_radar_fr.pmd"),
            ("balt r1 speedcamera var1 ru", "/model2/speedcamera/r1_speedcamera_var1_ru.pmd"),
            ("speed and traffic camera at", "/model/speedcamera/speed_and_traffic_camera_at.pmd"),
            ("\"rs speed camera hw\"", "\"/model/sign/traffic/blkw/rs/rs_speed_camera_hw.pmd\""),
        ];
        for (name, model) in cameras {
            assert!(is_speed_camera(name, model), "{name}");
        }
        let not = [
            ("speedcamera sign - de", "/model/sign/speedcamera/speedcamera_sign_de.pmd"),
            ("speedcamera sign - cz end", "/model/sign/speedcamera/speedcamera_sign_cz_end.pmd"),
            ("speed_camera_warning_it", "/model/sign/traffic/it/speed_camera_warning_it.pmd"),
            ("shoulder_free_check_camera_hw_tr", "/model/speedcamera/speedcamera_hw_tr.pmd"),
            ("camera surveillance ru white", "/model/sign/navigation/ru/camera_surveillance_ru_white.pmd"),
            ("thermal camera ch fr", "/model/sign/traffic/ch/thermal_camera_ch_fr.pmd"),
            ("toll accesories camera 01 ibe", "/model2/props/street/toll_accesories_camera_01_ibe.pmd"),
            ("speed limit 80", "/model/sign/traffic/de/speed_limit_80.pmd"),
            ("gent weather radar 01 lux", "/model2/landmark/be/gent_weather_radar_01_lux.pmd"),
        ];
        for (name, model) in not {
            assert!(!is_speed_camera(name, model), "{name}");
        }
    }

    #[test]
    fn a_mods_own_by_its_words() {
        assert!(is_speed_camera("radar 60 br", "/model/mapa_br/radar_60.pmd"));
        assert!(is_speed_camera("Lombada Eletronica 40", "/mapa/lombada_eletronica.pmd"));
        assert!(!is_speed_camera("placa radar", "/mapa/placa_radar.pmd"));
        assert!(!is_speed_camera(
            "radar plus speed limits tr",
            "/model/sign/traffic/tr/radar_plus_speed_limits_tr.pmd"
        ));
    }

    #[test]
    fn a_protected_maps_signs_by_their_texts() {
        assert_eq!(camera_in_texts(&["Speedcamera hw de", "/model/speedcamera/speedcamera_hw_de.pmd"]), Some(0));
        assert_eq!(camera_in_texts(&["radar fixo 60", "/mapa/br/radar_fixo.pmd"]), Some(60));
        assert_eq!(
            camera_in_texts(&["speedcamera sign - de", "/model/sign/speedcamera/speedcamera_sign_de.pmd"]),
            None
        );
        assert_eq!(camera_in_texts(&["speed limit 80", "/model/sign/traffic/de/speed_limit_80.pmd"]), None);
        assert_eq!(camera_in_texts(&[]), None);
    }

    #[test]
    fn the_file_rounds_to_a_tenth() {
        let radar = Radar { at: [2871.4, -13.06], facing: 59.6, limit: 60 };
        assert_eq!(to_json(&[radar]).to_string(), "[[2871.4,-13.1,60.0,60]]");
    }

    #[test]
    fn limits_from_names() {
        assert_eq!(limit_in_name("radar 60 br"), 60);
        assert_eq!(limit_in_name("speed_camera_70"), 70);
        assert_eq!(limit_in_name("radar_80km"), 80);
        assert_eq!(limit_in_name("speed camera 01 lu"), 0);
        assert_eq!(limit_in_name("Speedcamera hw de"), 0);
        assert_eq!(limit_in_name("radar 2024"), 0);
    }
}
