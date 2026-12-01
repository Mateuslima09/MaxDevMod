//! Custom truck headlights mod (`westplay_farois.scs`), generated on the player's PC from their own game & truck
//! mods (`def/vehicle/truck/*/head_light/*.sii`) and auto-mounted by WestPlay's plugin (`mod_mount.rs`) with no
//! Mod Manager setup required.
//!
//! Customizes:
//! - Low-beam & high-beam color (Kelvin presets: 2700K Fog Yellow, 3200K Warm Halogen, 4300K Neutral OEM,
//!   6000K Super White LED, 8000K Blue Xenon, 10000K Ice Blue, Custom Purple, or Original)
//! - Beam intensity / brightness multiplier (`75%..210%`)
//! - Projection range multiplier (`80%..175%`)
//! - Beam spread angle multiplier (`85%..120%`)
//! - Beam pitch / aim height offset (`-2°`, `0°`, `+2°`)

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use westplay_mapdata::archive::Archive;
use westplay_mapdata::files::{GameFiles, Mount};

/// The archive's name, beside WestPlay's mod (the plugin mounts both).
pub const FILE_NAME: &str = westplay_shared::names::HEADLIGHTS_FILE;
/// Stamp file beside it recording which config + game version built it.
const MADE_FOR: &str = "maxdevmod_farois.txt";

/// Headlight color preset (normalized linear RGB tint ratios, preserving each truck's physical luminance).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ColorPreset {
    #[default]
    Original,
    Fog2700k,
    Halogen3200k,
    Neutral4300k,
    Led6000k,
    Xenon8000k,
    Ice10000k,
    Purple,
}

impl ColorPreset {
    /// Target normalized RGB ratios (mean luminance ≈ 1.0) for the preset, or `None` for `Original`.
    pub fn rgb(self) -> Option<[f32; 3]> {
        match self {
            Self::Original => None,
            // Warm golden fog-light yellow (2700K)
            Self::Fog2700k => Some([1.36, 0.96, 0.22]),
            // Classic warm tungsten halogen (3200K)
            Self::Halogen3200k => Some([1.22, 0.99, 0.66]),
            // OEM crisp warm-white Xenon (4300K)
            Self::Neutral4300k => Some([1.06, 1.01, 0.90]),
            // Pure modern white Super LED (6000K)
            Self::Led6000k => Some([0.94, 1.00, 1.12]),
            // Sporty blue-white Xenon (8000K)
            Self::Xenon8000k => Some([0.68, 0.95, 1.48]),
            // Deep Ice Blue LED (10000K)
            Self::Ice10000k => Some([0.46, 0.88, 1.68]),
            // Custom tuning violet/purple
            Self::Purple => Some([1.18, 0.52, 1.72]),
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Original => "original",
            Self::Fog2700k => "fog2700k",
            Self::Halogen3200k => "halogen3200k",
            Self::Neutral4300k => "neutral4300k",
            Self::Led6000k => "led6000k",
            Self::Xenon8000k => "xenon8000k",
            Self::Ice10000k => "ice10000k",
            Self::Purple => "purple",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Original => 0,
            Self::Fog2700k => 1,
            Self::Halogen3200k => 2,
            Self::Neutral4300k => 3,
            Self::Led6000k => 4,
            Self::Xenon8000k => 5,
            Self::Ice10000k => 6,
            Self::Purple => 7,
        }
    }
}

/// High-beam color choice: match the low beam, or use an independent preset.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HighBeamColor {
    #[default]
    SameAsLow,
    Original,
    Fog2700k,
    Halogen3200k,
    Neutral4300k,
    Led6000k,
    Xenon8000k,
    Ice10000k,
    Purple,
}

impl HighBeamColor {
    pub fn resolve(self, low: ColorPreset) -> ColorPreset {
        match self {
            Self::SameAsLow => low,
            Self::Original => ColorPreset::Original,
            Self::Fog2700k => ColorPreset::Fog2700k,
            Self::Halogen3200k => ColorPreset::Halogen3200k,
            Self::Neutral4300k => ColorPreset::Neutral4300k,
            Self::Led6000k => ColorPreset::Led6000k,
            Self::Xenon8000k => ColorPreset::Xenon8000k,
            Self::Ice10000k => ColorPreset::Ice10000k,
            Self::Purple => ColorPreset::Purple,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::SameAsLow => "same",
            Self::Original => "original",
            Self::Fog2700k => "fog2700k",
            Self::Halogen3200k => "halogen3200k",
            Self::Neutral4300k => "neutral4300k",
            Self::Led6000k => "led6000k",
            Self::Xenon8000k => "xenon8000k",
            Self::Ice10000k => "ice10000k",
            Self::Purple => "purple",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::SameAsLow => 0,
            Self::Original => 1,
            Self::Fog2700k => 2,
            Self::Halogen3200k => 3,
            Self::Neutral4300k => 4,
            Self::Led6000k => 5,
            Self::Xenon8000k => 6,
            Self::Ice10000k => 7,
            Self::Purple => 8,
        }
    }
}

/// Full native headlight beam configuration with completely independent Low Beam and High Beam controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    pub low_color: ColorPreset,
    pub high_color: HighBeamColor,
    /// Low-beam intensity / brightness percentage (`50`, `75`, `100`, `125`, `150`).
    pub intensity: u16,
    /// Low-beam projection range percentage (`80`, `100`, `130`, `165`).
    pub range: u16,
    /// Low-beam spread width percentage (`85`, `100`, `120`).
    pub angle: u16,
    /// Low-beam aim height pitch offset in degrees (`-2`, `0`, `+2`).
    pub pitch: i8,
    /// High-beam intensity / brightness percentage (`50`, `75`, `100`, `125`, `150`, `180`).
    pub high_intensity: u16,
    /// High-beam projection range percentage (`80`, `100`, `130`, `165`).
    pub high_range: u16,
    /// High-beam spread width percentage (`85`, `100`, `120`).
    pub high_angle: u16,
    /// High-beam aim height pitch offset in degrees (`-2`, `0`, `+2`).
    pub high_pitch: i8,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            low_color: ColorPreset::Original,
            high_color: HighBeamColor::SameAsLow,
            intensity: 100,
            range: 100,
            angle: 100,
            pitch: 0,
            high_intensity: 100,
            high_range: 100,
            high_angle: 100,
            high_pitch: 0,
        }
    }
}

impl Config {
    pub fn sanitized(mut self) -> Self {
        self.intensity = self.intensity.clamp(40, 220);
        self.range = self.range.clamp(60, 220);
        self.angle = self.angle.clamp(70, 140);
        self.pitch = self.pitch.clamp(-3, 3);
        self.high_intensity = self.high_intensity.clamp(40, 220);
        self.high_range = self.high_range.clamp(60, 220);
        self.high_angle = self.high_angle.clamp(70, 140);
        self.high_pitch = self.high_pitch.clamp(-3, 3);
        self
    }

    pub fn is_stock(self) -> bool {
        let s = self.sanitized();
        s.low_color == ColorPreset::Original
            && s.high_color.resolve(s.low_color) == ColorPreset::Original
            && s.intensity == 100
            && s.range == 100
            && s.angle == 100
            && s.pitch == 0
            && s.high_intensity == 100
            && s.high_range == 100
            && s.high_angle == 100
            && s.high_pitch == 0
    }

    fn stamp(self, game_version: &str) -> String {
        let s = self.sanitized();
        format!(
            "v2 {} {} li{} lr{} la{} lp{} hi{} hr{} ha{} hp{} {game_version}",
            s.low_color.id(),
            s.high_color.id(),
            s.intensity,
            s.range,
            s.angle,
            s.pitch,
            s.high_intensity,
            s.high_range,
            s.high_angle,
            s.high_pitch
        )
    }
}

static ACTIVE: Mutex<Config> = Mutex::new(Config {
    low_color: ColorPreset::Original,
    high_color: HighBeamColor::SameAsLow,
    intensity: 100,
    range: 100,
    angle: 100,
    pitch: 0,
    high_intensity: 100,
    high_range: 100,
    high_angle: 100,
    high_pitch: 0,
});

pub fn set_config(cfg: Config) {
    *ACTIVE.lock().unwrap_or_else(|e| e.into_inner()) = cfg.sanitized();
}

pub fn config() -> Config {
    *ACTIVE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether `westplay_farois.scs` in `dir` already matches the active config and game version.
pub fn current(dir: &Path, game_version: &str) -> bool {
    let want = config().stamp(game_version);
    std::fs::read_to_string(dir.join(MADE_FOR)).is_ok_and(|text| text.trim() == want)
}

/// Rebuilds `westplay_farois.scs` from base/DLC `files` plus any readable truck mods in `mod_files`.
/// Returns the number of patched `head_light/*.sii` files written into the archive.
pub fn make(files: &GameFiles, mod_files: &[PathBuf], dir: &Path, game_version: &str) -> std::io::Result<usize> {
    let cfg = config().sanitized();
    let entries = if cfg.is_stock() {
        Vec::new()
    } else {
        collect_patched_headlights(files, mod_files, cfg)
    };
    let count = entries.iter().filter(|(p, _)| p.ends_with(".sii")).count();
    install(&crate::game_mod::zip(&entries), dir)?;
    std::fs::write(dir.join(MADE_FOR), cfg.stamp(game_version))?;
    Ok(count)
}

fn collect_patched_headlights(files: &GameFiles, mod_files: &[PathBuf], cfg: Config) -> Vec<(String, Vec<u8>)> {
    // Map by VFS path so installed truck mods cleanly override stock trucks if both define the same file.
    let mut map: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    patch_from_game_files(files, cfg, &mut map);
    for mod_path in mod_files {
        let mount = if mod_path.is_dir() {
            Some(Mount::Folder(mod_path.clone()))
        } else {
            Archive::open(mod_path).ok().map(Mount::Archive)
        };
        if let Some(mount) = mount {
            let mf = GameFiles::new(vec![mount]);
            patch_from_game_files(&mf, cfg, &mut map);
        }
    }
    map.into_iter().collect()
}

fn patch_from_game_files(files: &GameFiles, cfg: Config, out: &mut BTreeMap<String, Vec<u8>>) {
    for truck in files.dirs("def/vehicle/truck").unwrap_or_default() {
        let dir = format!("def/vehicle/truck/{truck}/head_light");
        let names = files.list(&dir).unwrap_or_default();
        if names.is_empty() {
            continue;
        }
        let mut patched_any = false;
        let mut beside = Vec::new();
        for name in names {
            let path = format!("{dir}/{name}");
            let Ok(Some(bytes)) = files.read(&path) else { continue };
            if name.ends_with(".sii") {
                if let Some(changed) = patch_headlight_sii(&String::from_utf8_lossy(&bytes), cfg) {
                    out.insert(path, changed.into_bytes());
                    patched_any = true;
                }
            } else if name.ends_with(".sui") {
                beside.push((path, bytes));
            }
        }
        if patched_any {
            for (p, b) in beside {
                out.insert(p, b);
            }
        }
    }
}

fn parse_rgb_tuple(raw: &str) -> Option<[f32; 3]> {
    let body = raw.split('#').next()?.trim();
    let inner = body.strip_prefix('(')?.strip_suffix(')')?;
    let mut parts = inner.split(',').map(|s| s.trim().parse::<f32>().ok());
    let r = parts.next()??;
    let g = parts.next()??;
    let b = parts.next()??;
    (r.is_finite() && g.is_finite() && b.is_finite()).then_some([r, g, b])
}

fn tint_rgb(orig: [f32; 3], preset: ColorPreset, intensity_scale: f32, subtle: bool) -> [f32; 3] {
    let mult = intensity_scale.clamp(0.4, 2.2);
    match preset.rgb() {
        None => [orig[0] * mult, orig[1] * mult, orig[2] * mult],
        Some(target) => {
            let luma = orig[0] * 0.2126 + orig[1] * 0.7152 + orig[2] * 0.0722;
            if luma <= 1e-6 {
                return orig;
            }
            let target_luma = (target[0] * 0.2126 + target[1] * 0.7152 + target[2] * 0.0722).max(0.1);
            let scale = luma / target_luma;
            let tinted = [target[0] * scale, target[1] * scale, target[2] * scale];
            let blend = if subtle { 0.55 } else { 1.0 };
            [
                (orig[0] + (tinted[0] - orig[0]) * blend) * mult,
                (orig[1] + (tinted[1] - orig[1]) * blend) * mult,
                (orig[2] + (tinted[2] - orig[2]) * blend) * mult,
            ]
        }
    }
}

/// Rewrites an SCS `accessory_head_lights_data` `.sii` file with `cfg`.
pub fn patch_headlight_sii(text: &str, cfg: Config) -> Option<String> {
    let cfg = cfg.sanitized();
    if cfg.is_stock() || !text.contains("accessory_head_lights_data") {
        return None;
    }
    let low_preset = cfg.low_color;
    let high_preset = cfg.high_color.resolve(low_preset);
    let low_intensity = f32::from(cfg.intensity) / 100.0;
    let low_range = f32::from(cfg.range) / 100.0;
    let low_angle = f32::from(cfg.angle) / 100.0;
    let low_pitch = f32::from(cfg.pitch);
    let high_intensity = f32::from(cfg.high_intensity) / 100.0;
    let high_range = f32::from(cfg.high_range) / 100.0;
    let high_angle = f32::from(cfg.high_angle) / 100.0;
    let high_pitch = f32::from(cfg.high_pitch);

    let has_low_pitch = text.lines().any(|l| l.trim_start().starts_with("low_beam_pitch"));
    let has_hi_pitch = text.lines().any(|l| l.trim_start().starts_with("hi_beam_pitch"));

    let mut changed = false;
    let mut out = String::with_capacity(text.len() + 128);

    for line in text.split_inclusive('\n') {
        let content = line.trim_end_matches(['\r', '\n']);
        let ending = &line[content.len()..];
        let trimmed = content.trim_start();
        let indent = &content[..content.len() - trimmed.len()];

        if let Some((raw_key, raw_val)) = trimmed.split_once(':') {
            let key = raw_key.trim();
            match key {
                "low_beam_color" | "hi_beam_color" | "front_color" | "roof_color" => {
                    if let Some(orig) = parse_rgb_tuple(raw_val) {
                        let is_low = key == "low_beam_color";
                        let preset = if is_low { low_preset } else { high_preset };
                        let mult = if is_low { low_intensity } else { high_intensity };
                        let [r, g, b] = tint_rgb(orig, preset, mult, false);
                        let _ = write!(out, "{indent}{key}: ({r:.4}, {g:.4}, {b:.4}){ending}");
                        changed = true;
                        continue;
                    }
                }
                "low_beam_color_specular"
                | "low_beam_color_ambient"
                | "hi_beam_color_specular"
                | "hi_beam_color_ambient" => {
                    if let Some(orig) = parse_rgb_tuple(raw_val) {
                        let is_low = key.starts_with("low_");
                        let preset = if is_low { low_preset } else { high_preset };
                        let mult = if is_low { low_intensity } else { high_intensity };
                        let [r, g, b] = tint_rgb(orig, preset, mult, true);
                        let _ = write!(out, "{indent}{key}: ({r:.4}, {g:.4}, {b:.4}){ending}");
                        changed = true;
                        continue;
                    }
                }
                "low_beam_range" | "hi_beam_range" | "front_range" | "roof_range" => {
                    let is_low = key == "low_beam_range";
                    let pct = if is_low { cfg.range } else { cfg.high_range };
                    let scale = if is_low { low_range } else { high_range };
                    if let Ok(val) = raw_val.split('#').next().unwrap_or("").trim().parse::<f32>()
                        && pct != 100
                    {
                        let next = (val * scale).clamp(25.0, 480.0);
                        let _ = write!(out, "{indent}{key}: {next:.1}{ending}");
                        changed = true;
                        continue;
                    }
                }
                "low_beam_angle" | "hi_beam_angle" => {
                    let is_low = key == "low_beam_angle";
                    let pct = if is_low { cfg.angle } else { cfg.high_angle };
                    let scale = if is_low { low_angle } else { high_angle };
                    let pitch_val = if is_low { cfg.pitch } else { cfg.high_pitch };
                    let pitch_deg = if is_low { low_pitch } else { high_pitch };
                    if let Ok(val) = raw_val.split('#').next().unwrap_or("").trim().parse::<f32>() {
                        if pct != 100 {
                            let next = (val * scale).clamp(40.0, 135.0);
                            let _ = write!(out, "{indent}{key}: {next:.1}{ending}");
                            changed = true;
                        } else {
                            out.push_str(line);
                        }
                        if pitch_val != 0 && key == "low_beam_angle" && !has_low_pitch {
                            let _ = write!(out, "{indent}low_beam_pitch: {pitch_deg:.1}{ending}");
                            changed = true;
                        } else if pitch_val != 0 && key == "hi_beam_angle" && !has_hi_pitch {
                            let _ = write!(out, "{indent}hi_beam_pitch: {pitch_deg:.1}{ending}");
                            changed = true;
                        }
                        continue;
                    }
                }
                "low_beam_pitch" | "hi_beam_pitch" => {
                    let is_low = key == "low_beam_pitch";
                    let pitch_val = if is_low { cfg.pitch } else { cfg.high_pitch };
                    let pitch_deg = if is_low { low_pitch } else { high_pitch };
                    if let Ok(val) = raw_val.split('#').next().unwrap_or("").trim().parse::<f32>()
                        && pitch_val != 0
                    {
                        let next = (val + pitch_deg).clamp(-8.0, 8.0);
                        let _ = write!(out, "{indent}{key}: {next:.1}{ending}");
                        changed = true;
                        continue;
                    }
                }
                _ => {}
            }
        }
        out.push_str(line);
    }

    changed.then_some(out)
}

/// Writes `westplay_farois.scs` into `dir` (or `.next` beside it if the game currently holds it open).
fn install(bytes: &[u8], dir: &Path) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(FILE_NAME);
    let partial = dir.join(format!("{FILE_NAME}.partial"));
    let next = dir.join(format!("{FILE_NAME}.next"));
    std::fs::write(&partial, bytes)?;
    if std::fs::rename(&partial, &path).is_ok() {
        let _ = std::fs::remove_file(&next);
        return Ok(path);
    }
    std::fs::rename(&partial, &next)?;
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
SiiNunit
{
accessory_head_lights_data : xenon.daf.2021.head_light
{
\tname: \"LED\"
\tlow_beam_color : (2.00, 2.00, 2.00)
\tlow_beam_color_specular : (0.02, 0.02, 0.02)
\tlow_beam_range : 100.0
\tlow_beam_angle : 80.0
\thi_beam_color : (2.50, 2.50, 2.50)
\thi_beam_range : 200.0
\thi_beam_angle : 70.0
}
}
";

    #[test]
    fn stock_config_leaves_headlights_untouched() {
        assert_eq!(patch_headlight_sii(SAMPLE, Config::default()), None);
    }

    #[test]
    fn patches_color_intensity_range_angle_and_pitch() {
        let cfg = Config {
            low_color: ColorPreset::Xenon8000k,
            high_color: HighBeamColor::Fog2700k,
            intensity: 110,
            range: 120,
            angle: 115,
            pitch: -2,
            high_intensity: 150,
            high_range: 135,
            high_angle: 120,
            high_pitch: 2,
        };
        let patched = patch_headlight_sii(SAMPLE, cfg).expect("patched SII");
        assert!(patched.contains("low_beam_range: 120.0"), "{patched}");
        assert!(patched.contains("hi_beam_range: 270.0"), "{patched}");
        assert!(patched.contains("low_beam_angle: 92.0"), "{patched}");
        assert!(patched.contains("low_beam_pitch: -2.0"), "{patched}");
        assert!(patched.contains("hi_beam_pitch: 2.0"), "{patched}");
        // Low beam Xenon8000k must have blue > red; High beam Fog2700k must have red > blue.
        let low_line = patched.lines().find(|l| l.contains("low_beam_color:")).unwrap();
        let low_rgb = parse_rgb_tuple(low_line.split_once(':').unwrap().1).unwrap();
        assert!(low_rgb[2] > low_rgb[0] * 1.5, "xenon blue should dominate: {low_rgb:?}");

        let hi_line = patched.lines().find(|l| l.contains("hi_beam_color:")).unwrap();
        let hi_rgb = parse_rgb_tuple(hi_line.split_once(':').unwrap().1).unwrap();
        assert!(hi_rgb[0] > hi_rgb[2] * 3.0, "fog yellow red should dominate blue: {hi_rgb:?}");
    }
}
