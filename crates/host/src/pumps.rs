//! Where the game's fuel pumps are (owner 2026-11-11: "the green icon, I can only refuel standing on it"): each
//! pump's own point from the played map (`pumps.json` beside its tiles, written as the map is built:
//! `westplay_mapdata::export`), and whether the truck stands at one, told to the plugin
//! (`HostBlock::at_pump`) for refuelling by hand.

use std::path::Path;

/// How near a pump's point the truck (its own point, by the cab) is taken to stand at it, metres along the
/// ground: about as far as the game's green icon lets the tank be filled.
const REACH: f32 = 7.0;
/// Generous yard radius (metres) around gas stations, garages, and workshops where 1st-person WAP washing is allowed.
const WASH_SITE_REACH: f64 = 38.0;
/// Must match `westplay_mapdata::area::METRES_PER_DEGREE`.
const METRES_PER_DEGREE: f64 = 111_319.490_793_273_57;

/// The pumps of the map in `folder` (in WestPlay's `maps`), each as the game's x and z (metres); `None`: a map
/// built before pumps were kept, or none to read.
pub fn load(maps: &Path, folder: &str) -> Option<Vec<[f32; 2]>> {
    let map = maps.join(folder);
    let manifest: serde_json::Value = serde_json::from_slice(&std::fs::read(map.join("map.json")).ok()?).ok()?;
    let file = map.join(manifest["pumps"].as_str()?);
    serde_json::from_slice(&std::fs::read(file).ok()?).ok()
}

/// Loads all valid truck-washing locations (`fuel` stations, `garage`s, and `service` workshops) from the map's
/// `places.json` and `pumps.json`, returned in game ground metres `[x, z]`.
pub fn load_wash_sites(maps: &Path, folder: &str) -> Vec<[f32; 2]> {
    let mut sites = load(maps, folder).unwrap_or_default();
    let map = maps.join(folder);
    let Ok(manifest_bytes) = std::fs::read(map.join("map.json")) else { return sites };
    let Ok(manifest) = serde_json::from_slice::<serde_json::Value>(&manifest_bytes) else { return sites };
    let Some(places_rel) = manifest["places"].as_str() else { return sites };
    let Ok(places_bytes) = std::fs::read(map.join(places_rel)) else { return sites };
    let Ok(places) = serde_json::from_slice::<Vec<serde_json::Value>>(&places_bytes) else { return sites };
    for entry in places {
        let kind = entry["kind"].as_str().unwrap_or("");
        if matches!(kind, "fuel" | "garage" | "service")
            && let Some(at) = entry["at"].as_array()
            && at.len() >= 2
            && let (Some(lng), Some(lat)) = (at[0].as_f64(), at[1].as_f64())
        {
            sites.push([(lng * METRES_PER_DEGREE) as f32, (-lat * METRES_PER_DEGREE) as f32]);
        }
    }
    sites
}

/// How near a company's place (metres along the ground) the truck is at the company, for the PRF's inspection: a
/// scale there is the company's, not the road's weigh station (owner 2026-12-20: "a distance from the company's icon
/// to the scale's; very near, the officer is ignored"). Measured on the maps played: the scales of the Minas Gerais
/// map's companies (silos, farms, CSN) 60 to 160 m from their company, its road weigh stations 1.5 km and more, the
/// base game's 1.3 km and more.
const COMPANY_REACH: f64 = 300.0;

/// The companies of the map in `folder` (its `places.json`), each as the game's x and z (metres).
pub fn load_companies(maps: &Path, folder: &str) -> Vec<[f32; 2]> {
    let map = maps.join(folder);
    let read = || -> Option<Vec<serde_json::Value>> {
        let manifest: serde_json::Value = serde_json::from_slice(&std::fs::read(map.join("map.json")).ok()?).ok()?;
        serde_json::from_slice(&std::fs::read(map.join(manifest["places"].as_str()?)).ok()?).ok()
    };
    read()
        .unwrap_or_default()
        .iter()
        .filter(|entry| entry["kind"].as_str() == Some("company"))
        .filter_map(|entry| {
            let at = entry["at"].as_array()?;
            let (lng, lat) = (at.first()?.as_f64()?, at.get(1)?.as_f64()?);
            Some([(lng * METRES_PER_DEGREE) as f32, (-lat * METRES_PER_DEGREE) as f32])
        })
        .collect()
}

/// Whether `truck` (`[x, z]` in game metres) is at one of `companies`.
pub fn near_company(companies: &[[f32; 2]], truck: [f64; 2]) -> bool {
    companies.iter().any(|p| (f64::from(p[0]) - truck[0]).hypot(f64::from(p[1]) - truck[1]) <= COMPANY_REACH)
}

/// Whether `truck` (`[x, z]` in game metres) is parked at a gas station, garage, or workshop.
pub fn at_wash_site(sites: &[[f32; 2]], truck: [f64; 2]) -> bool {
    sites
        .iter()
        .any(|p| (f64::from(p[0]) - truck[0]).hypot(f64::from(p[1]) - truck[1]) <= WASH_SITE_REACH)
}

/// Whether `truck` (the game's x and z) stands at one of `pumps`.
pub fn at(pumps: &[[f32; 2]], truck: [f64; 2]) -> bool {
    pumps.iter().any(|pump| (f64::from(pump[0]) - truck[0]).hypot(f64::from(pump[1]) - truck[1]) <= f64::from(REACH))
}

/// What the plugin is told (`HostBlock::at_pump`): 0 the pumps aren't known, 1 at one, 2 at none.
pub fn told(pumps: Option<&[[f32; 2]]>, truck: [f64; 2]) -> u32 {
    match pumps {
        None => 0,
        Some(pumps) if at(pumps, truck) => 1,
        Some(_) => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_truck_is_at_a_pump_within_its_reach() {
        let pumps = [[100.0, 200.0], [-5000.0, 30.0]];
        assert!(at(&pumps, [103.0, 204.0]));
        assert!(at(&pumps, [-5000.0, 36.5]));
        assert!(!at(&pumps, [110.0, 200.0]));
        assert_eq!(told(Some(&pumps), [100.0, 200.0]), 1);
        assert_eq!(told(Some(&pumps), [0.0, 0.0]), 2);
        assert_eq!(told(None, [100.0, 200.0]), 0);
    }

    #[test]
    fn reads_a_maps_pumps_from_beside_its_tiles() {
        let maps = std::env::temp_dir().join(format!("westplay-pumps-{}", std::process::id()));
        let tiles = maps.join("europe-1").join("tiles-9");
        std::fs::create_dir_all(&tiles).unwrap();
        std::fs::write(maps.join("europe-1").join("map.json"), r#"{"pumps":"tiles-9/pumps.json"}"#).unwrap();
        std::fs::write(tiles.join("pumps.json"), "[[1.5,-2.0],[3.0,4.0]]").unwrap();
        assert_eq!(load(&maps, "europe-1"), Some(vec![[1.5, -2.0], [3.0, 4.0]]));
        // A map built before pumps were kept.
        std::fs::write(maps.join("europe-1").join("map.json"), "{}").unwrap();
        assert_eq!(load(&maps, "europe-1"), None);
        assert_eq!(load(&maps, "none"), None);
        let _ = std::fs::remove_dir_all(&maps);
    }

    #[test]
    fn a_company_and_its_scale_are_near_a_road_weigh_station_isnt() {
        let maps = std::env::temp_dir().join(format!("westplay-companies-{}", std::process::id()));
        let tiles = maps.join("mg").join("tiles-1");
        std::fs::create_dir_all(&tiles).unwrap();
        std::fs::write(maps.join("mg").join("map.json"), r#"{"places":"tiles-1/places.json"}"#).unwrap();
        // A company at (1113.2, -2226.4) m, and a fuel station that isn't one.
        std::fs::write(
            tiles.join("places.json"),
            r#"[{"at":[0.01,0.02],"kind":"company"},{"at":[0.5,0.5],"kind":"fuel"},{"at":[0.01,"x"],"kind":"company"}]"#,
        )
        .unwrap();
        let companies = load_companies(&maps, "mg");
        assert_eq!(companies.len(), 1);
        // Its scale, 120 m off: at the company. A road weigh station 1.5 km off: not.
        assert!(near_company(&companies, [1113.2 + 120.0, -2226.4]));
        assert!(!near_company(&companies, [1113.2 + 1500.0, -2226.4]));
        assert!(load_companies(&maps, "none").is_empty());
        let _ = std::fs::remove_dir_all(&maps);
    }
}
