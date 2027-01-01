//! WestPlay's game mod (`westplay.scs`), built on the player's PC from their own game: for each screen layout
//! (`westplay_shared::screen_layouts`), the game's GPS screen scripts with one image added as the top layer of
//! their "screen on" group, the screen texture WestPlay draws into. Nothing of the game's is shipped: the
//! scripts are the player's own copy's, patched, and the rest is WestPlay's.
//!
//! And the cab's mark in the dashboard scripts of the trucks the tablet goes in (`cab_mark`).
//!
//! Each layout's texture is SCREEN_WIDTH x (SCREEN_HEIGHT + the layout's index), so the plugin knows from its
//! size which kind of screen the game draws. It starts fully transparent: until the plugin fills it, or with
//! WestPlay off, the game's own screen shows through. A layout whose script the game doesn't have (a DLC the
//! player doesn't own) is left out.
//!
//! It isn't put in the game's `mod` folder or shown in its Mod Manager: it's written into WestPlay's own folder
//! (`places::westplay_documents`), and WestPlay's plugin mounts it into the game itself, first of all mods, in
//! every mode (single player, Convoy, TruckersMP). A copy in the game's `mod` folder is taken out
//! (`uninstall::remove_mod`): with both, the game has the screens' scripts twice and stops when a screen starts.
//!
//! The mod is a zip, as `.scs` mods may be. (Ported from the Python script that built it before, and checked
//! against it: the same patch byte for byte, and the same mod from the same game.)

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};

use westplay_mapdata::archive::Archive;
use westplay_mapdata::files::{GameFiles, Mount};
use westplay_shared::{CAB_MARK_HEIGHT, CAB_MARK_WIDTH, SCREEN_WIDTH, ScreenLayout, TABLET, screen_layouts};

use crate::cab_mark;

/// The mod's file, in WestPlay's own folder (`places::westplay_documents`).
pub const FILE_NAME: &str = westplay_shared::names::MOD_FILE;
/// The same, as WestPlay named it: what WestPlay up to 1.2 put in the game's own `mod` folder and listed in the
/// profiles (`uninstall` takes it out).
pub const OLD_FILE_NAME: &str = westplay_shared::names::OLD_MOD_FILE;
/// Where the mod's screen materials and textures live in the game's file system.
const SCREEN_DIR: &str = "material/ui/westplay";
/// The screen's draw order in its group: the stock elements use layers 0 to 3.
const SCREEN_LAYER: u32 = 100;
/// The "screen on" group's id in the GPS scripts.
const SCREEN_ON_GROUP: &str = "100";

/// The split screen (owner 2026-11-02: "YouTube Music on one side, the game's own map on the other half"): off, or
/// the game's map squeezed into one half of each GPS screen, WestPlay's page in the other. The game reads its
/// scripts only as it starts, so the map stays in its half while the game runs; the cab's page fills the whole
/// screen over it, or only its half, as the player switches (the cab's sidebar).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Split {
    #[default]
    Off,
    MapLeft,
    MapRight,
}

impl Split {
    fn id(self) -> &'static str {
        match self {
            Split::Off => "off",
            Split::MapLeft => "mapLeft",
            Split::MapRight => "mapRight",
        }
    }
}

static SPLIT: AtomicU8 = AtomicU8::new(0);

/// The split screen the mod is built with from now on (the player's setting).
pub fn set_split(split: Split) {
    SPLIT.store(split as u8, Ordering::Release);
}

/// The split screen the mod is built with.
pub fn split() -> Split {
    match SPLIT.load(Ordering::Acquire) {
        1 => Split::MapLeft,
        2 => Split::MapRight,
        _ => Split::Off,
    }
}

/// The split screen a mod was built with, in it. Named anew when the squeeze changes, so a mod made with the one
/// before is made again (`split_v2`: round the truck, not the script's middle).
const SPLIT_FILE: &str = "westplay/split_v2.txt";

/// Whether the mod at `built` was built with the split screen as it is now ([`split`]).
pub fn split_current(built: &Path) -> bool {
    let Ok(archive) = Archive::open(built) else { return false };
    let ours = GameFiles::new(vec![Mount::Archive(archive)]);
    let written = ours.read(SPLIT_FILE).ok().flatten();
    // A mod from before the split screen: off. One with the squeeze before: made again, unless it's off.
    let before = ours.read("westplay/split.txt").ok().flatten();
    match (written, before) {
        (Some(text), _) => text == split().id().as_bytes(),
        (None, Some(text)) => split() == Split::Off && text == Split::Off.id().as_bytes(),
        (None, None) => split() == Split::Off,
    }
}

/// Target render-target resolution (`gps_drawable_size`) for in-cabin GPS displays.
/// Scales up low-resolution `256 x 256` / `512 x 256` / `1024 x 512` targets while preserving their aspect ratio.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ScreenResolution {
    Standard,
    High,
    Ultra,
    #[default]
    GameDefault,
}

impl ScreenResolution {
    pub fn id(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::High => "high",
            Self::Ultra => "ultra",
            Self::GameDefault => "gameDefault",
        }
    }

    pub fn max_edge(self) -> Option<u32> {
        match self {
            Self::Standard => Some(1024),
            Self::High => Some(2048),
            Self::Ultra => Some(2048),
            Self::GameDefault => None,
        }
    }
}

static RESOLUTION: AtomicU8 = AtomicU8::new(1);

/// Sets the target screen resolution tier for subsequent mod builds.
pub fn set_resolution(res: ScreenResolution) {
    let code = match res {
        ScreenResolution::Standard => 0,
        ScreenResolution::High => 1,
        ScreenResolution::Ultra => 2,
        ScreenResolution::GameDefault => 3,
    };
    RESOLUTION.store(code, Ordering::Release);
}

/// Current target screen resolution tier for mod builds.
pub fn resolution() -> ScreenResolution {
    match RESOLUTION.load(Ordering::Acquire) {
        0 => ScreenResolution::Standard,
        2 => ScreenResolution::Ultra,
        3 => ScreenResolution::GameDefault,
        _ => ScreenResolution::High,
    }
}

const RESOLUTION_FILE: &str = "westplay/resolution_v3.txt";

/// Whether the built mod at `built` matches the current [`resolution`] setting and v1 auto-screen format.
pub fn resolution_current(built: &Path) -> bool {
    let Ok(archive) = Archive::open(built) else { return false };
    let ours = GameFiles::new(vec![Mount::Archive(archive)]);
    ours.read(RESOLUTION_FILE).ok().flatten().as_deref() == Some(resolution().id().as_bytes())
}

/// Scales `(width, height)` proportionally by power-of-two multiplier so its longer side reaches `res.max_edge()`,
/// guaranteeing that both dimensions stay strict powers of two (required by SCS Prism3D engine D3D11 render targets).
/// Returns `None` when `res == ScreenResolution::GameDefault`.
pub fn scaled_drawable_size(width: u32, height: u32, res: ScreenResolution) -> Option<(u32, u32)> {
    let target = res.max_edge()?;
    let longest = width.max(height).max(1);
    if longest >= target {
        return Some((width, height));
    }
    let mult = (target / longest).next_power_of_two().max(1);
    Some((width * mult, height * mult))
}

/// Formats `gps_drawable_size: (W, H)` scaled from `(width, height)` under `res`.
pub fn drawable_size_line(width: u32, height: u32, res: ScreenResolution) -> Option<String> {
    let (w, h) = scaled_drawable_size(width, height, res)?;
    Some(format!("gps_drawable_size: ({w}, {h})"))
}

/// Parses `(width, height)` from a `gps_drawable_size: (1024, 512)` line.
pub fn parse_drawable_size(line: &str) -> Option<(u32, u32)> {
    let inside = line.split_once('(')?.1.split_once(')')?.0;
    let (w, h) = inside.split_once(',')?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
}

/// Upgrades an existing `gps_drawable_size: (w, h)` line in `text` proportionally to [`resolution`].
pub fn upgrade_drawable_size_in_text(text: &str) -> Option<String> {
    let res = resolution();
    res.max_edge()?;
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut changed = false;
    let lines: Vec<String> = text
        .split(newline)
        .map(|line| {
            if line.trim_start().starts_with("gps_drawable_size")
                && let Some((w, h)) = parse_drawable_size(line)
                && let Some((nw, nh)) = scaled_drawable_size(w, h, res)
                && (nw, nh) != (w, h)
            {
                changed = true;
                let indent = &line[..line.len() - line.trim_start().len()];
                return format!("{indent}gps_drawable_size: ({nw}, {nh})");
            }
            line.to_owned()
        })
        .collect();
    changed.then(|| lines.join(newline))
}

/// The game's map in a GPS script (`text`, patched: WestPlay's image over `[left, right]` of its screen) squeezed into
/// one half of that (`split`'s), not stretched: each element showing the map (`bare_map.mat`) goes to that half, and
/// shows as much less of the map across, round the same middle (the truck), so the map keeps its scale.
fn squeeze_map(text: &str, newline: &str, [left, right]: [f64; 2], split: Split) -> String {
    let middle = (left + right) / 2.0;
    let (to_left, to_right) = match split {
        Split::Off => return text.to_owned(),
        Split::MapLeft => (left, middle),
        Split::MapRight => (middle, right),
    };
    let mut lines: Vec<String> = text.split(newline).map(str::to_owned).collect();
    let borrowed: Vec<&str> = text.split(newline).collect();
    for block in blocks(&borrowed) {
        let shows_map = |line: &&str| line.contains("bare_map.mat");
        if block.kind != "ui::text" || !borrowed[block.start + 1..block.end].iter().any(shows_map) {
            continue;
        }
        let at = |name| field(&borrowed, &block, name)?.parse::<f64>().ok();
        let (Some(from_left), Some(from_right)) = (at("coords_l"), at("coords_r")) else { continue };
        if from_right <= from_left {
            continue;
        }
        let kept = (to_right - to_left) / (from_right - from_left);
        for line in &mut lines[block.start + 1..block.end] {
            let trimmed = line.trim();
            if trimmed.starts_with("coords_l:") {
                *line = format!(" coords_l: {}", to_left.round() as i64);
            } else if trimmed.starts_with("coords_r:") {
                *line = format!(" coords_r: {}", to_right.round() as i64);
            } else if line.contains("bare_map.mat") {
                *line = narrow_map_image(line, kept);
            }
        }
    }
    lines.join(newline)
}

/// Where the truck is across the game's map (`bare_map`): its middle, as the screens that show the map evenly have it.
const TRUCK_ACROSS: f64 = 0.5;

/// A line with the map's image (`<img src=…bare_map.mat left=0.125 right=0.875 …>`), its `left` and `right` showing
/// `kept` as much of the map across, round the truck ([`TRUCK_ACROSS`]).
fn narrow_map_image(line: &str, kept: f64) -> String {
    let Some(at) = line.find("bare_map.mat") else { return line.to_owned() };
    let end = line[at..].find('>').map_or(line.len(), |end| at + end);
    let tag = &line[at..end];
    let value = |name: &str| -> Option<(usize, usize, f64)> {
        let start = tag.find(&format!(" {name}="))? + name.len() + 2;
        let len =
            tag[start..].find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).unwrap_or(tag.len() - start);
        Some((start, start + len, tag[start..start + len].parse().ok()?))
    };
    let (Some((l_start, l_end, u0)), Some((r_start, r_end, u1))) = (value("left"), value("right")) else {
        return line.to_owned();
    };
    // Round the truck, in the middle of the game's map across, not the script's own middle: some screens show the
    // map off to one side (the Volvo FH 2024's 0 to 0.75, its truck right of the middle), which in a half put the
    // truck by its edge (owner 2026-11-02).
    let (middle, half) = (TRUCK_ACROSS, (u1 - u0) / 2.0 * kept);
    let (u0, u1) = (format!("{:.4}", middle - half), format!("{:.4}", middle + half));
    // The later one first, so the earlier one's place holds.
    let mut tag = tag.to_owned();
    if r_start > l_start {
        tag.replace_range(r_start..r_end, &u1);
        tag.replace_range(l_start..l_end, &u0);
    } else {
        tag.replace_range(l_start..l_end, &u0);
        tag.replace_range(r_start..r_end, &u1);
    }
    format!("{}{tag}{}", &line[..at], &line[end..])
}

/// A screen of WestPlay's own making, for interiors the game gives the same screen script as others: the Smart
/// Dash Advanced (12.9") includes the same screens file as the 10.1" (`computers_2025.sui`, naming one GPS
/// script), so the mod couldn't tell them apart, and the larger screen got the smaller one's sizing. The
/// layout's script (its one, in `screen_layouts.txt`) is a copy of `source`, patched as the others are; its
/// interiors' definitions (the files in `interiors` whose name has `marker`), copies of the player's own with
/// their one `@include` of `screens` changed, include `own_screens` beside them: a copy of that screens file
/// whose `gps_path` names the copy. Built whole or not at all: if anything isn't as read (a game update), the
/// layout is left out, and those interiors keep the screen they share.
struct OwnScreen {
    layout: &'static str,
    source: &'static str,
    screens: &'static str,
    own_screens: &'static str,
    interiors: &'static [&'static str],
    marker: &'static str,
}

const OWN_SCREENS: &[OwnScreen] = &[OwnScreen {
    layout: "scania-2025-advanced",
    source: "ui/dashboard/scania_2025_gps.sii",
    screens: "computers_2025.sui",
    own_screens: "westplay_computers_2025_advanced.sui",
    interiors: &["def/vehicle/truck/scania.s_2016/interior", "def/vehicle/truck/scania.r_2016/interior"],
    marker: "smartdash_advanced",
}];

/// The part of a GPS script's screen its display shows, where the display shows only part of it: fractions of
/// the "screen on" group's width from the left and of its height from the top. WestPlay's image goes on that
/// part alone, so none of it is cut off and it isn't drawn out of shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShownPart {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}

/// The parts shown, by layout. `scania-7` (`ui/dashboard/westplay_scania_7_gps.sii`) is copied from `ui/gps.sii`
/// for the Scania S/R and S BEV 7" display, which shows rows 12.2%-73.5% from its top (254 x 157, 1.615:1).
/// `generic` (`ui/gps.sii`) is left unrestricted so MaxDevMod covers 100% of the stock square on fallback trucks
/// without leaking the stock GPS underneath.
const SHOWN_PARTS: &[(&str, ShownPart)] =
    &[("scania-7", ShownPart { left: 0.005, right: 0.995, top: 0.122, bottom: 0.735 })];

const SCANIA_7_GPS: &str = "ui/dashboard/westplay_scania_7_gps.sii";

/// A mod vehicle's own screen WestPlay draws on (owner 2026-10-24, Oyuncuyusbis' coaches: "directly in their
/// screen"), from the installed mod that brings the vehicle: the layout's script (its one, in
/// `screen_layouts.txt`) is a copy of the mod's `source`, patched as the game's are, WestPlay's image on the part
/// of it the display shows (`shown`); and the vehicle's interiors naming `source` (`gps_path`), those whose
/// `model` is one of `models` (all of them, with none), are copies of the mod's with `gps_path` naming the copy and
/// the screen drawn at [`SHARP_SIZE`] (theirs 256 x 256 or 512 x 512, of which only a band shows). WestPlay's own
/// script, not the mod's: two of the coaches name the same path (`actros_gps.sii`) for different scripts, another
/// truck's mod may bring a script by that path too, and one coach's interiors show two parts of theirs. Built
/// whole or not at all: if anything isn't as read (a version of the mod not read yet), the layout is left out and
/// the vehicle keeps its own screen.
struct ModScreen {
    layout: &'static str,
    truck: &'static str,
    source: &'static str,
    models: &'static [&'static str],
    shown: ShownPart,
}

/// Oyuncuyusbis' coaches. What each display shows of its script's 256 x 256 screen (fractions from its left and
/// top), and its size, from its model's screen piece (the interior's model's or its animated model's piece on
/// `share/gps.tobj`: its corners and their texture coordinates, `examples/cab_model` CAB_VERTS, 2026-10-24).
const MOD_SCREENS: &[ModScreen] = &[
    // MB Travego 16 SHD: its standard and metallic interiors (`model`, `modelo`: the screen in their animated
    // models) show rows 13.5%-75.6%, 16.2 x 9.6 cm; its 2023 ones (`model23`) 13.4%-86.6% of the same display.
    ModScreen {
        layout: "travego-16",
        truck: "t16shd",
        source: "ui/dashboard/t16_gps.sii",
        models: &["/kazanciyan/newt16shd/interior/model.pmd", "/kazanciyan/newt16shd/interior/modelo.pmd"],
        shown: ShownPart { left: 0.0, right: 1.0, top: 0.135, bottom: 0.756 },
    },
    ModScreen {
        layout: "travego-16-23",
        truck: "t16shd",
        source: "ui/dashboard/t16_gps.sii",
        models: &["/kazanciyan/newt16shd/interior/model23.pmd"],
        shown: ShownPart { left: 0.001, right: 0.999, top: 0.134, bottom: 0.866 },
    },
    // Setra S 531 DT: the whole screen (its script maps the whole of it), 15.2 x 9.0 cm.
    ModScreen {
        layout: "setra-531",
        truck: "setradt531",
        source: "ui/dashboard/actros_gps.sii",
        models: &[],
        shown: ShownPart { left: 0.001, right: 0.999, top: 0.001, bottom: 0.999 },
    },
    // MAN Lion's Coach: rows 7.9%-66.6%, 15.3 x 9.3 cm (rounded corners).
    ModScreen {
        layout: "man-lions-coach",
        truck: "manlions",
        source: "ui/gps/man_e6_gps.sii",
        models: &[],
        shown: ShownPart { left: 0.0, right: 0.997, top: 0.079, bottom: 0.666 },
    },
];

/// The screen scripts WestPlay has a way of its own with (`crates/setup mod_screens.rs` leaves them be): every
/// layout's, the mod screens' sources, the window screens' and the stock screen's (shared by trucks whose displays
/// show it in shapes of their own).
pub(crate) fn own_scripts() -> impl Iterator<Item = &'static str> {
    screen_layouts()
        .iter()
        .flat_map(|layout| layout.gps_scripts.iter().copied())
        .chain(MOD_SCREENS.iter().map(|screen| screen.source))
        .chain(["ui/gps.sii", "ui/dashboard/gps.dlc_toys.sii", "ui/dashboard/cellphone_gps.dlc_toys.sii"])
}

/// Whether `layout` is a mod vehicle's own screen ([`MOD_SCREENS`]).
pub fn mod_screen_layout(layout: &str) -> bool {
    MOD_SCREENS.iter().any(|screen| screen.layout == layout)
}

/// A screen of the game's own whose script is a bare window (no "screen on" group): WestPlay's image goes on the part
/// of the window the screen's glass shows (`shown`). The script is the game's, patched as the GPS screens' are, and
/// WestPlay shows on it only in its trucks (`westplay_shared::screen_supported`); a player without it (the DLC it's
/// from) gets a window of WestPlay's at its path. Nothing of the mod whose part shows it is changed.
struct WindowScreen {
    layout: &'static str,
    shown: ShownPart,
}

/// The game's toy GPS (Cabin Accessories: `gps.dlc_toys.sii`, a 300 x 168 window), the screen of Oyuncuyusbis' Setra S
/// 516 HD/2's tablet part ("Gps", on either of its mounts): WestPlay on it rather than on the bus's own screen (owner
/// 2026-10-26: "way better"; "we should not change anything of the bus mod, just detect that screen"). The tablet's
/// screen, 20.1 x 12.2 cm (1.648:1), shows 2.14%-97.86% of the part's texture both ways (its models' screen piece,
/// `examples/cab_model` CAB_VERTS), drawn at the part's own 512 x 256.
const WINDOW_SCREENS: &[WindowScreen] = &[WindowScreen {
    layout: "setra-516",
    shown: ShownPart { left: 0.0214, right: 0.9786, top: 0.0214, bottom: 0.9786 },
}];

/// The vehicles whose own screens WestPlay draws on ([`MOD_SCREENS`], and [`WINDOW_SCREENS`]' trucks).
pub fn mod_screen_trucks() -> impl Iterator<Item = &'static str> {
    let mut trucks: Vec<&'static str> = MOD_SCREENS
        .iter()
        .map(|screen| screen.truck)
        .chain(WINDOW_SCREENS.iter().flat_map(|screen| westplay_shared::layout_trucks(screen.layout).iter().copied()))
        .collect();
    trucks.sort_unstable();
    trucks.dedup();
    trucks.into_iter()
}

/// The mods among `mods` (archives or folders: the installed ones, in no particular order) that bring a vehicle
/// whose own screen WestPlay draws on, mounted, for [`build`]. Two copies of one vehicle's mod: the last listed is
/// read.
pub fn mod_screen_mods(mods: &[PathBuf]) -> GameFiles {
    let mut mounted = GameFiles::new(Vec::new());
    for path in mods {
        let defines =
            |dir: &dyn Fn(&str) -> bool| mod_screen_trucks().any(|truck| dir(&format!("def/vehicle/truck/{truck}")));
        if path.is_dir() {
            if defines(&|dir: &str| path.join(dir).is_dir()) {
                mounted.mount(Mount::Folder(path.clone()));
            }
            continue;
        }
        let Ok(archive) = Archive::open(path) else { continue };
        // Its folder listed, or (an archive whose folders are hidden) the vehicle's own definition in it.
        let has =
            |dir: &str| archive.list(dir).ok().flatten().is_some() || archive.contains(&format!("{dir}/data.sii"));
        if defines(&has) {
            mounted.mount(Mount::Archive(archive));
        }
    }
    mounted
}

/// A mod screen's files (`screen`, its layout's `script`, its texture `texture`), from `mods`: the script's copy and
/// the interiors' definitions.
fn mod_screen_files(
    mods: &GameFiles,
    screen: &ModScreen,
    script: &str,
    texture: &str,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let read = |path: &str| -> Result<String, String> {
        let bytes = mods.read(path).map_err(|error| error.to_string())?.ok_or(format!("no {path}"))?;
        String::from_utf8(bytes).map_err(|_| format!("{path}: not UTF-8 text"))
    };
    let mut files =
        vec![(script.to_owned(), patch_gps_script(&read(screen.source)?, texture, Some(&screen.shown))?.into_bytes())];
    let dir = format!("def/vehicle/truck/{}/interior", screen.truck);
    let names = mods.list(&dir).map_err(|error| error.to_string())?;
    for name in names.iter().filter(|name| name.ends_with(".sii")) {
        let path = format!("{dir}/{name}");
        let text = read(&path)?;
        if quoted(&text, "gps_path").as_deref() != Some(&format!("/{}", screen.source)) {
            continue;
        }
        let model = quoted(&text, "model");
        if !screen.models.is_empty() && !model.is_some_and(|model| screen.models.contains(&model.as_str())) {
            continue;
        }
        files.push((path.clone(), own_screen_interior(&text, script).map_err(|problem| format!("{path}: {problem}"))?));
    }
    if files.len() == 1 {
        return Err(format!("no interiors of {} name {}", screen.truck, screen.source));
    }
    Ok(files)
}

/// Whether the mod built at `built` (WestPlay's `.scs`) has the mod vehicles' screens as `screen_mods` (the installed
/// mods bringing them: [`mod_screen_mods`]) would make them now: each screen's files there, the same, and no screen of
/// a vehicle whose mod is gone (or changed so it can't be made).
pub fn mod_screens_current(screen_mods: &GameFiles, built: &Path) -> bool {
    let Ok(archive) = Archive::open(built) else { return false };
    let ours = GameFiles::new(vec![Mount::Archive(archive)]);
    MOD_SCREENS.iter().all(|screen| {
        let Some(layout) = screen_layouts().iter().find(|layout| layout.id == screen.layout) else { return false };
        let [script] = layout.gps_scripts else { return false };
        match mod_screen_files(screen_mods, screen, script, &texture_name(layout)) {
            Ok(files) => files.iter().all(|(path, bytes)| ours.read(path).ok().flatten().as_ref() == Some(bytes)),
            Err(_) => ours.read(script).ok().flatten().is_none(),
        }
    })
}

/// Whether the mod built at `built` has every screen layout WestPlay knows: one added in an update (the Ford cars':
/// owner 2026-11-02) is in it only once it's made again. Each layout's texture is in the mod, whether its script is.
pub fn layouts_current(built: &Path) -> bool {
    let Ok(archive) = Archive::open(built) else { return false };
    let ours = GameFiles::new(vec![Mount::Archive(archive)]);
    // The layouts as it was made with them: a script added to one is in it only once it's made again.
    let listed = ours.read(LAYOUTS_FILE).ok().flatten();
    listed.as_deref() == Some(westplay_shared::SCREEN_LAYOUTS_TEXT.as_bytes())
        && screen_layouts()
            .iter()
            .all(|layout| ours.read(&format!("{SCREEN_DIR}/{}.mat", texture_name(layout))).ok().flatten().is_some())
        // And the flashlight as this version makes it (added in one: owner 2026-11-05).
        && crate::flashlight::files().iter().all(|(path, bytes)| ours.read(path).ok().flatten().as_ref() == Some(bytes))
        // And the pump's nozzle (owner 2026-11-12).
        && crate::nozzle::files().iter().all(|(path, bytes)| ours.read(path).ok().flatten().as_ref() == Some(bytes))
        // And the beach chair (owner 2026-12-27).
        && crate::chair::files().iter().all(|(path, bytes)| ours.read(path).ok().flatten().as_ref() == Some(bytes))
        // And the convenience store's room (owner 2026-12-29).
        && crate::room::files().iter().all(|(path, bytes)| ours.read(path).ok().flatten().as_ref() == Some(bytes))
        // And the hotel (owner 2026-12-31).
        && crate::hotel::files().iter().all(|(path, bytes)| ours.read(path).ok().flatten().as_ref() == Some(bytes))
        // And WestPlay's own person as its files are now (put there or changed: owner 2026-11-05).
        && crate::own_character::current(&ours)
        // And the clerk as the game's workers, with the advice to couple (owner 2026-11-11).
        && crate::clerk::movers_current(ours.read(crate::clerk::MOVERS_FILE).ok().flatten().as_deref())
}

/// The screen layouts a mod was made with, in it (`screen_layouts.txt`'s copy).
const LAYOUTS_FILE: &str = "westplay/screen_layouts.txt";

/// The quoted value of a definition's one `name:` line (`gps_path: "/ui/gps.sii"`, however spaced); `None` without
/// one, or with more than one.
fn quoted(text: &str, name: &str) -> Option<String> {
    let mut found = text.lines().filter_map(|line| {
        let rest = line.trim_start().strip_prefix(name)?.trim_start().strip_prefix(':')?;
        Some(rest.trim().strip_prefix('"')?.split('"').next()?.to_owned())
    });
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

/// An interior's definition naming `script` (WestPlay's) as its screen, drawn sharp at [`resolution`]: its `gps_path`
/// line changed, its `gps_drawable_size` line scaled or inserted after `gps_path`.
pub(crate) fn own_screen_interior(text: &str, script: &str) -> Result<Vec<u8>, String> {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.split(newline).map(str::to_owned).collect();
    let at = |name: &str, lines: &[String]| -> Vec<usize> {
        (0..lines.len()).filter(|&i| lines[i].trim_start().starts_with(name)).collect()
    };
    let [path] = at("gps_path", &lines)[..] else { return Err("not one gps_path line".into()) };
    let indent = lines[path][..lines[path].len() - lines[path].trim_start().len()].to_owned();
    lines[path] = format!("{indent}gps_path: \"/{script}\"");
    let res = resolution();
    match at("gps_drawable_size", &lines)[..] {
        [] => {
            if let Some(size_line) = drawable_size_line(256, 256, res) {
                lines.insert(path + 1, format!("{indent}{size_line}"));
            }
        }
        [size] => {
            let (w, h) = parse_drawable_size(&lines[size]).unwrap_or((256, 256));
            if let Some(size_line) = drawable_size_line(w, h, res) {
                lines[size] = format!("{indent}{size_line}");
            }
        }
        _ => return Err("more than one gps_drawable_size line".into()),
    }
    Ok(lines.join(newline).into_bytes())
}

/// The 7" Scania's screen drawn sharp on its own `scania-7` layout (`SCANIA_7_GPS`).
const SHARP_INTERIORS: &[&str] =
    &["def/vehicle/truck/scania.s_2016/interior", "def/vehicle/truck/scania.r_2016/interior"];
/// The interiors with a screen of their own, left as they are.
const SHARP_SKIP: &str = "smartdash";
/// Screens files that set the 7" screen's size themselves (`gps_drawable_size: (256, 256)` beside the stock
/// `gps_path`), included by every interior of their truck: the Scania S BEV's.
const SHARP_SCREENS: &[&str] = &["def/vehicle/truck/scania.s_2024e/interior/computers.sui"];
/// The stock GPS screen's script.
pub(crate) const STOCK_GPS: &str = "ui/gps.sii";

/// The 7" interiors' definitions, each pointing to `SCANIA_7_GPS` and scaled to [`resolution`].
fn sharp_screen_files(game: &GameFiles) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut files = Vec::new();
    let res = resolution();
    for dir in SHARP_INTERIORS {
        let names = game.list(dir).map_err(|error| error.to_string())?;
        for name in names.iter().filter(|name| name.ends_with(".sii") && !name.contains(SHARP_SKIP)) {
            let path = format!("{dir}/{name}");
            let bytes = game.read(&path).map_err(|error| error.to_string())?.ok_or(format!("no {path}"))?;
            let text = String::from_utf8(bytes).map_err(|_| format!("{path}: not UTF-8 text"))?;
            let other_screen = text.lines().any(|line| {
                let line = line.trim_start();
                line.starts_with("gps_path") && !line.contains(&format!("\"/{STOCK_GPS}\""))
            });
            if other_screen || text.contains("gps_drawable_size") {
                return Err(format!("{path}: names a GPS screen of its own, or its size"));
            }
            let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
            let mut lines: Vec<String> = text.split(newline).map(str::to_owned).collect();
            let found: Vec<usize> =
                (0..lines.len()).filter(|&at| lines[at].trim_start().starts_with("dashboard_path")).collect();
            let [at] = found[..] else {
                return Err(format!("{path}: {} dashboard_path lines, not one", found.len()));
            };
            let indent = lines[at][..lines[at].len() - lines[at].trim_start().len()].to_owned();
            let gps_lines: Vec<usize> =
                (0..lines.len()).filter(|&i| lines[i].trim_start().starts_with("gps_path")).collect();
            match gps_lines[..] {
                [] => {
                    let mut insert_at = at + 1;
                    lines.insert(insert_at, format!("{indent}gps_path: \"/{SCANIA_7_GPS}\""));
                    insert_at += 1;
                    if let Some(size_line) = drawable_size_line(256, 256, res) {
                        lines.insert(insert_at, format!("{indent}{size_line}"));
                    }
                }
                [gps_at] => {
                    lines[gps_at] = format!("{indent}gps_path: \"/{SCANIA_7_GPS}\"");
                    if let Some(size_line) = drawable_size_line(256, 256, res) {
                        lines.insert(at + 1, format!("{indent}{size_line}"));
                    }
                }
                _ => return Err(format!("{path}: multiple gps_path lines")),
            }
            files.push((path, lines.join(newline).into_bytes()));
        }
    }
    if files.is_empty() {
        return Err("no 7\" interiors".into());
    }
    Ok(files)
}

/// A screens file of [`SHARP_SCREENS`] pointing to `SCANIA_7_GPS` and scaled to [`resolution`].
fn sharp_screens_file(game: &GameFiles, path: &str) -> Result<Option<Vec<u8>>, String> {
    let Some(bytes) = game.read(path).map_err(|error| error.to_string())? else { return Ok(None) };
    let text = String::from_utf8(bytes).map_err(|_| format!("{path}: not UTF-8 text"))?;
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.split(newline).map(str::to_owned).collect();
    let starting = |name: &str| -> Vec<usize> {
        (0..lines.len()).filter(|&at| lines[at].trim_start().starts_with(name)).collect()
    };
    let (screens, sizes) = (starting("gps_path"), starting("gps_drawable_size"));
    let ([screen], [size]) = (&screens[..], &sizes[..]) else {
        return Err(format!(
            "{path}: {} gps_path and {} gps_drawable_size lines, not one each",
            screens.len(),
            sizes.len()
        ));
    };
    if !lines[*screen].contains(&format!("\"/{STOCK_GPS}\"")) {
        return Err(format!("{path}: names a GPS screen of its own"));
    }
    let screen_indent = lines[*screen][..lines[*screen].len() - lines[*screen].trim_start().len()].to_owned();
    lines[*screen] = format!("{screen_indent}gps_path: \"/{SCANIA_7_GPS}\"");
    if let Some(size_line) = drawable_size_line(256, 256, resolution()) {
        let indent = lines[*size][..lines[*size].len() - lines[*size].trim_start().len()].to_owned();
        lines[*size] = format!("{indent}{size_line}");
    }
    Ok(Some(lines.join(newline).into_bytes()))
}

/// Upgrades `gps_drawable_size` across all vanilla truck and car `interior/*.sui` screen include files in `game`
/// (except `SHARP_SCREENS`, which [`sharp_screens_file`] already handles) so `1024 x 512` and `512 x 256` displays
/// also render sharply at [`resolution`].
fn sharp_custom_sui_files(game: &GameFiles) -> Vec<(String, Vec<u8>)> {
    if resolution().max_edge().is_none() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for root in ["def/vehicle/truck", "def/vehicle/car"] {
        let Ok(vehicles) = game.dirs(root) else { continue };
        for vehicle in vehicles {
            let dir = format!("{root}/{vehicle}/interior");
            let Ok(names) = game.list(&dir) else { continue };
            for name in names.iter().filter(|n| n.ends_with(".sui")) {
                let path = format!("{dir}/{name}");
                if SHARP_SCREENS.contains(&path.as_str()) {
                    continue;
                }
                let Some(bytes) = game.read(&path).ok().flatten() else { continue };
                let Ok(text) = String::from_utf8(bytes) else { continue };
                // Leave stock-GPS `.sui` files to `mod_screens` if they also remap `gps_path`.
                if text.contains(&format!("\"/{STOCK_GPS}\"")) {
                    continue;
                }
                if let Some(upgraded) = upgrade_drawable_size_in_text(&text) {
                    out.push((path, upgraded.into_bytes()));
                }
            }
        }
    }
    out
}

/// An own screen's files (`own`, its layout's `script`, its texture `texture`), from `game`: the script's
/// copy, and per interiors' folder the screens file's copy and the interiors' definitions.
fn own_screen_files(
    game: &GameFiles,
    own: &OwnScreen,
    script: &str,
    texture: &str,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let read = |path: &str| -> Result<String, String> {
        let bytes = game.read(path).map_err(|error| error.to_string())?.ok_or(format!("no {path}"))?;
        String::from_utf8(bytes).map_err(|_| format!("{path}: not UTF-8 text"))
    };
    let mut files = vec![(script.to_owned(), patch_gps_script(&read(own.source)?, texture, None)?.into_bytes())];
    let replace_once = |text: &str, from: &str, to: &str, path: &str| -> Result<String, String> {
        match text.matches(from).count() {
            1 => Ok(text.replacen(from, to, 1)),
            count => Err(format!("{path}: {count} times {from}, not once")),
        }
    };
    let mut interiors = 0;
    for dir in own.interiors {
        let screens_path = format!("{dir}/{}", own.screens);
        let mut screens = replace_once(
            &read(&screens_path)?,
            &format!("\"/{}\"", own.source),
            &format!("\"/{script}\""),
            &screens_path,
        )?;
        if let Some(upgraded) = upgrade_drawable_size_in_text(&screens) {
            screens = upgraded;
        }
        files.push((format!("{dir}/{}", own.own_screens), screens.into_bytes()));
        let names = game.list(dir).map_err(|error| error.to_string())?;
        for name in names.iter().filter(|name| name.contains(own.marker) && name.ends_with(".sii")) {
            let path = format!("{dir}/{name}");
            let include = |file: &str| format!("@include \"{file}\"");
            let text = replace_once(&read(&path)?, &include(own.screens), &include(own.own_screens), &path)?;
            files.push((path, text.into_bytes()));
            interiors += 1;
        }
    }
    if interiors == 0 {
        return Err(format!("no interiors named {}", own.marker));
    }
    Ok(files)
}

/// What a build made: the layouts patched, and those whose scripts the game doesn't have; why the 7" Scania
/// screen stays at the game's size, if it does (its interiors not as read: `sharp_screen_files`); and how many
/// dashboard scripts have the cab's mark.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Built {
    pub patched: Vec<&'static str>,
    pub missing: Vec<&'static str>,
    pub not_sharp: Option<String>,
    pub cab_marks: usize,
}

/// Why the mod couldn't be built.
#[derive(Debug)]
pub enum BuildError {
    /// A script couldn't be read from the game.
    Read(String),
    /// A script isn't laid out as WestPlay expects (a new game version, or a mod's own).
    Script { script: &'static str, problem: String },
    /// The mod couldn't be written.
    Write(std::io::Error),
}

impl std::fmt::Display for BuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Read(error) => write!(f, "{error}"),
            Self::Write(error) => write!(f, "{error}"),
            Self::Script { script, problem } => write!(f, "{script}: {problem}"),
        }
    }
}

impl std::error::Error for BuildError {}

/// The mod built from `game` (the installed game, mounted), as the bytes of its `.scs` file; the tablet at the
/// game's trucks' slots for it and at `mod_trucks` (the installed mods': `tablet::mod_trucks`); the screens of the
/// mod vehicles in `screen_mods` (the installed mods bringing them: [`mod_screen_mods`]); the cab's mark in the
/// dashboard scripts of `cab_marks` (`cab_mark::for_tablet`).
pub fn build(
    game: &GameFiles,
    mod_trucks: &[crate::tablet::Spot],
    screen_mods: &GameFiles,
    cab_marks: &cab_mark::Marks,
) -> Result<(Vec<u8>, Built), BuildError> {
    build_with(game, mod_trucks, screen_mods, cab_marks, &crate::mod_screens::ModScreens::default())
}

/// [`build`], with the installed mods' vehicles' own screens found (`mod_screens::find`) in their slots.
pub fn build_with(
    game: &GameFiles,
    mod_trucks: &[crate::tablet::Spot],
    screen_mods: &GameFiles,
    cab_marks: &cab_mark::Marks,
    mod_screens: &crate::mod_screens::ModScreens,
) -> Result<(Vec<u8>, Built), BuildError> {
    let (files, built) = gather(game, mod_trucks, screen_mods, cab_marks, mod_screens)?;
    let mut out = Vec::new();
    write_files(files, None, &mut out)?;
    Ok((out, built))
}

/// What a build would make, from `game` alone and the mod vehicles' screens in `screen_mods`, without making it.
pub fn check(game: &GameFiles, screen_mods: &GameFiles) -> Result<Built, BuildError> {
    let none = crate::mod_screens::ModScreens::default();
    gather(game, &[], screen_mods, &cab_mark::Marks::default(), &none).map(|(_, built)| built)
}

/// The mod built ([`build_with`]) straight into `mod_dir` ([`install`]), a file at a time, so it's never whole in
/// memory (the people's files are some 480 MB: owner 2026-12-24); what's the same in the one there now is taken from
/// it as it is, not packed again.
pub fn build_into(
    mod_dir: &Path,
    game: &GameFiles,
    mod_trucks: &[crate::tablet::Spot],
    screen_mods: &GameFiles,
    cab_marks: &cab_mark::Marks,
    mod_screens: &crate::mod_screens::ModScreens,
) -> Result<Built, BuildError> {
    let (files, built) = gather(game, mod_trucks, screen_mods, cab_marks, mod_screens)?;
    install_made(mod_dir, |out| {
        let before = Archive::open(&upcoming(mod_dir)).ok();
        write_files(files, before.as_ref(), out).map_err(|error| match error {
            BuildError::Write(error) => error,
            other => std::io::Error::other(other.to_string()),
        })
    })
    .map_err(BuildError::Write)?;
    Ok(built)
}

/// A file of the mod: made here, or one on this PC, read only as it's put in.
enum Content {
    Made(Vec<u8>),
    OnDisk(PathBuf),
}

/// The mod's `files` as a zip into `out`, those the same in `before` as it has them packed.
fn write_files(
    files: BTreeMap<String, Content>,
    before: Option<&Archive>,
    out: &mut impl Write,
) -> Result<(), BuildError> {
    let mut zip = ZipWriter::new(out);
    for (path, content) in files {
        let bytes = match content {
            Content::Made(bytes) => bytes,
            Content::OnDisk(file) => std::fs::read(&file)
                .map_err(|error| BuildError::Read(format!("reading {}: {error}", file.display())))?,
        };
        let packed = before
            .filter(|before| before.read(&path).ok().flatten().as_ref() == Some(&bytes))
            .and_then(|before| before.read_deflated(&path).ok().flatten());
        zip.put(&path, &bytes, packed).map_err(BuildError::Write)?;
    }
    zip.finish().map_err(BuildError::Write)
}

/// The mod's files, by their paths ([`build_with`]).
fn gather(
    game: &GameFiles,
    mod_trucks: &[crate::tablet::Spot],
    screen_mods: &GameFiles,
    cab_marks: &cab_mark::Marks,
    mod_screens: &crate::mod_screens::ModScreens,
) -> Result<(BTreeMap<String, Content>, Built), BuildError> {
    let mut files: Vec<(String, Vec<u8>)> = vec![
        ("manifest.sii".into(), manifest().into_bytes()),
        ("description.txt".into(), b"MaxDevMod screens. Requires the MaxDevMod app and plugin.\n".to_vec()),
    ];
    // The Modo Personagem's flashlight: a light of the game's on a speck of WestPlay's (`flashlight`).
    files.extend(crate::flashlight::files());
    // The pump's nozzle in the hand, filling the tank on foot (`nozzle`).
    files.extend(crate::nozzle::files());
    // The beach chair they sit on (`chair`).
    files.extend(crate::chair::files());
    // The convenience store's room (`room`: a test).
    files.extend(crate::room::files());
    // The hotel (`hotel`: a test).
    files.extend(crate::hotel::files());
    // The clerk by the trailer, as the game's own workers, and the game's advice to couple told as it's done now
    // (`clerk`).
    files.extend(crate::clerk::files(game));
    let mut built = Built::default();
    for (index, layout) in screen_layouts().iter().enumerate() {
        let texture = texture_name(layout);
        files.push((format!("{SCREEN_DIR}/{texture}.mat"), material(&texture).into_bytes()));
        files.push((format!("{SCREEN_DIR}/{texture}.tobj"), tobj(&format!("/{SCREEN_DIR}/{texture}.dds"))));
        files.push((
            format!("{SCREEN_DIR}/{texture}.dds"),
            transparent_dds(SCREEN_WIDTH, ScreenLayout::texture_height(index)),
        ));
        // A mod screen's slot: its texture only, a script found put in it below (`mod_screens`).
        if westplay_shared::is_mod_slot(layout.id) {
            continue;
        }
        // WestPlay's tablet: its model shows the texture (no script draws it), whole or missing.
        if layout.id == TABLET {
            let screen = format!("/{SCREEN_DIR}/{texture}.tobj");
            let trucks = crate::tablet::trucks(game).map(|own| {
                let all: std::collections::BTreeSet<crate::tablet::Spot> =
                    own.into_iter().chain(mod_trucks.iter().cloned()).collect();
                all.into_iter().collect::<Vec<_>>()
            });
            // Each truck's hanging point's pitch, from its interiors in the game (a mod truck's aren't there: none).
            let made = trucks.and_then(|trucks| {
                let pitches = crate::tablet::hanging_pitches(game, &trucks);
                crate::tablet::files(&trucks, &pitches, &screen, ScreenLayout::texture_height(index))
            });
            match made {
                Ok(tablet) => {
                    files.extend(tablet);
                    built.patched.push(layout.id);
                }
                Err(_) => built.missing.push(layout.id),
            }
            continue;
        }
        // A mod vehicle's own screen: whole, or missing (its mod not installed).
        if let Some(screen) = MOD_SCREENS.iter().find(|screen| screen.layout == layout.id) {
            match layout.gps_scripts {
                [script] => match mod_screen_files(screen_mods, screen, script, &texture) {
                    Ok(own_files) => {
                        files.extend(own_files);
                        built.patched.push(layout.id);
                    }
                    Err(_) => built.missing.push(layout.id),
                },
                _ => built.missing.push(layout.id),
            }
            continue;
        }
        // A screen of WestPlay's own making: whole, or missing.
        if let Some(own) = OWN_SCREENS.iter().find(|own| own.layout == layout.id) {
            match layout.gps_scripts {
                [script] => match own_screen_files(game, own, script, &texture) {
                    Ok(own_files) => {
                        files.extend(own_files);
                        built.patched.push(layout.id);
                    }
                    Err(_) => built.missing.push(layout.id),
                },
                _ => built.missing.push(layout.id),
            }
            continue;
        }
        // Each of its scripts the game has (a layout whose scripts it has none of is missing); `scania-7` copies
        // the stock `ui/gps.sii`; a window screen uses WestPlay's own window where the game has none.
        let window = WINDOW_SCREENS.iter().find(|screen| screen.layout == layout.id);
        let mut any = false;
        for &script in layout.gps_scripts {
            let source_path = if layout.id == "scania-7" { STOCK_GPS } else { script };
            let original = game.read(source_path).map_err(|error| BuildError::Read(error.to_string()))?;
            let text = match (original, window) {
                (Some(original), _) => String::from_utf8(original)
                    .map_err(|_| BuildError::Script { script, problem: "not UTF-8 text".into() })?,
                (None, Some(_)) => own_window(),
                (None, None) => continue,
            };
            let shown = SHOWN_PARTS.iter().find(|(id, _)| *id == layout.id).map(|(_, part)| part);
            let patched = match window {
                Some(window) => patch_window_script(&text, &texture, &window.shown),
                None => patch_gps_script(&text, &texture, shown),
            }
            .map_err(|problem| BuildError::Script { script, problem })?;
            files.push((script.to_owned(), patched.into_bytes()));
            any = true;
        }
        if any {
            built.patched.push(layout.id);
        } else {
            built.missing.push(layout.id);
        }
    }
    // The mod & auto-measured vehicles' own screens found, each in its slot (its texture made with the slot's), listed.
    for screen in &mod_screens.screens {
        files.push((screen.script.clone(), screen.text.clone()));
        built.patched.push(screen.layout);
    }
    files.extend(mod_screens.extra_files.iter().cloned());
    files.push((crate::mod_screens::LIST.to_owned(), mod_screens.list().into_bytes()));
    // The cab's mark: its texture, fully transparent, and the dashboard scripts with it, listed.
    let mark = cab_mark::TEXTURE;
    files.push((format!("{SCREEN_DIR}/{mark}.mat"), material(mark).into_bytes()));
    files.push((format!("{SCREEN_DIR}/{mark}.tobj"), tobj(&format!("/{SCREEN_DIR}/{mark}.dds"))));
    files.push((format!("{SCREEN_DIR}/{mark}.dds"), transparent_dds(CAB_MARK_WIDTH, CAB_MARK_HEIGHT)));
    files.push((cab_mark::LIST.to_owned(), cab_marks.list().into_bytes()));
    files.push((SPLIT_FILE.to_owned(), split().id().as_bytes().to_vec()));
    files.push((RESOLUTION_FILE.to_owned(), resolution().id().as_bytes().to_vec()));
    files.push((LAYOUTS_FILE.to_owned(), westplay_shared::SCREEN_LAYOUTS_TEXT.as_bytes().to_vec()));
    files.extend(cab_marks.scripts.iter().cloned());
    built.cab_marks = cab_marks.scripts.len();
    // Upgrade custom dashboard `.sui` screen targets (e.g. 1024x512 -> 1536x768) across vanilla trucks & cars.
    files.extend(sharp_custom_sui_files(game));
    // The 7" screen at a size it shows sharp, if its interiors are as read (else the game's size stays, and
    // the build says why).
    match sharp_screen_files(game) {
        Ok(sharp) => files.extend(sharp),
        Err(why) => built.not_sharp = Some(why),
    }
    for path in SHARP_SCREENS {
        match sharp_screens_file(game, path) {
            Ok(Some(sharp)) => files.push(((*path).to_owned(), sharp)),
            Ok(None) => {}
            Err(why) => {
                built.not_sharp.get_or_insert(why);
            }
        }
    }
    // Keep the last entry for any path if both a general pass and a specific override produced it, sorted by path.
    // WestPlay's own people first, if their converted files are on this PC (`own_character`).
    let mut unique = BTreeMap::new();
    if let Some(people) = crate::own_character::people() {
        unique.extend(people.files.into_iter().map(|(path, file)| (path, Content::OnDisk(file))));
        unique.insert(people.movers.0, Content::Made(people.movers.1));
    }
    unique.extend(files.into_iter().map(|(path, bytes)| (path, Content::Made(bytes))));
    Ok((unique, built))
}

/// Writes the mod into `mod_dir` (WestPlay's own folder), replacing the one there whole: written beside it
/// first, then moved over it, so the plugin never finds half a file.
/// A step that failed names itself and its path (`writing C:\…\WestPlay\westplay.scs.partial: …`), so a
/// player's report says which.
pub fn install(bytes: &[u8], mod_dir: &Path) -> std::io::Result<PathBuf> {
    install_made(mod_dir, |out| out.write_all(bytes))
}

/// [`install`], the mod's bytes written by `write`.
fn install_made(
    mod_dir: &Path,
    write: impl FnOnce(&mut std::io::BufWriter<std::fs::File>) -> std::io::Result<()>,
) -> std::io::Result<PathBuf> {
    let step = |what: &str, path: &Path| {
        let what = format!("{what} {}", path.display());
        move |error: std::io::Error| std::io::Error::new(error.kind(), format!("{what}: {error}"))
    };
    std::fs::create_dir_all(mod_dir).map_err(step("making the folder", mod_dir))?;
    let path = mod_dir.join(FILE_NAME);
    let partial = mod_dir.join(format!("{FILE_NAME}.partial"));
    let written = std::fs::File::create(&partial).and_then(|file| {
        let mut out = std::io::BufWriter::with_capacity(1 << 20, file);
        write(&mut out)?;
        out.flush()
    });
    if let Err(error) = written {
        let _ = std::fs::remove_file(&partial);
        return Err(step("writing", &partial)(error));
    }
    if std::fs::rename(&partial, &path).is_ok() {
        // The next one, if one was waiting, is this one now.
        let _ = std::fs::remove_file(next_path(mod_dir));
        return Ok(path);
    }
    // The game has it open (it mounts it while it runs): beside it, for the plugin to put in its place as the game
    // starts again (owner 2026-11-11: the game opened again before WestPlay could make it, the changes never in it).
    let next = next_path(mod_dir);
    std::fs::rename(&partial, &next).map_err(step("moving it beside", &next))?;
    Ok(next)
}

/// Where a mod made while the game had the last one open waits (`install`): the plugin puts it in its place.
pub fn next_path(mod_dir: &Path) -> PathBuf {
    mod_dir.join(format!("{FILE_NAME}.next"))
}

/// The mod as the game will mount it next: the one waiting beside it, if one is, else the one in place.
pub fn upcoming(mod_dir: &Path) -> PathBuf {
    let next = next_path(mod_dir);
    if next.is_file() { next } else { mod_dir.join(FILE_NAME) }
}

/// A layout's screen texture's name: `screen_daf_2021`.
pub fn texture_name(layout: &ScreenLayout) -> String {
    format!("screen_{}", layout.id.replace('-', "_"))
}

/// The mod's manifest. Optional in convoys (`mp_mod_optional`, as Workshop mods mark it): it changes only the
/// player's own truck screen, so players with and without it join each other's convoys.
fn manifest() -> String {
    format!(
        "SiiNunit\n{{\nmod_package : .package_name\n{{\n\tpackage_version: \"{}\"\n\tdisplay_name: \"MaxDevMod\"\n\tauthor: \"MaxDevMod\"\n\tcategory[]: \"ui\"\n\tdescription_file: \"description.txt\"\n\tmp_mod_optional: true\n}}\n}}\n",
        env!("CARGO_PKG_VERSION")
    )
}

/// A UI material showing `texture`'s texture object, beside it (the screens', and the tablet's shop icon).
pub(crate) fn material(texture: &str) -> String {
    format!(
        "effect : \"ui.rfx\" {{\n\ttexture : \"texture\" {{\n\t\tsource : \"{texture}.tobj\"\n\t\tu_address : clamp\n\t\tv_address : clamp\n\t\tmip_filter : none\n\t}}\n}}\n"
    )
}

/// A texture object pointing at `dds_path`: the header of a stock UI texture object (`/material/ui/white.tobj`),
/// then the path.
pub(crate) fn tobj(dds_path: &str) -> Vec<u8> {
    const HEADER: [u8; 40] = [
        0x01, 0x0a, 0xb1, 0x70, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x01, 0, 0, 0, 0x02, 0, 0x01, 0x01,
        0x02, 0, 0x02, 0x02, 0, 0, 0, 0, 0, 0x01, 0, 0,
    ];
    let mut bytes = HEADER.to_vec();
    bytes.extend((dds_path.len() as u32).to_le_bytes());
    bytes.extend(0u32.to_le_bytes());
    bytes.extend(dds_path.as_bytes());
    bytes
}

/// A fully transparent `width` x `height` texture: a DDS with a DX10 header, B8G8R8A8_UNORM_SRGB (91), the
/// format the plugin copies WestPlay's frames into.
fn transparent_dds(width: u32, height: u32) -> Vec<u8> {
    screen_dds(width, height, &vec![0; (width * height * 4) as usize])
}

/// A `width` x `height` texture of `pixels` (blue, green, red, alpha each, row by row), laid out as the screens'
/// ([`transparent_dds`]).
pub(crate) fn screen_dds(width: u32, height: u32, pixels: &[u8]) -> Vec<u8> {
    let mut header = [0u8; 148];
    header[0..4].copy_from_slice(b"DDS ");
    for (at, value) in [(4, 124u32), (8, 0x1007), (12, height), (16, width), (76, 32), (80, 0x4), (108, 0x1000)] {
        header[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    header[84..88].copy_from_slice(b"DX10");
    for (at, value) in [(128, 91u32), (132, 3), (136, 0), (140, 1), (144, 0)] {
        header[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    let mut bytes = header.to_vec();
    bytes.extend(pixels);
    bytes
}

/// A top-level `ui::kind : name {` block of a UI script: its kind and name, and its lines (header to brace).
struct Block<'a> {
    kind: &'a str,
    name: &'a str,
    start: usize,
    end: usize,
}

fn blocks<'a>(lines: &[&'a str]) -> Vec<Block<'a>> {
    let mut blocks = Vec::new();
    let mut current: Option<(&str, &str, usize)> = None;
    for (index, line) in lines.iter().enumerate() {
        if current.is_none() {
            current = block_header(line).map(|(kind, name)| (kind, name, index));
        } else if line.trim() == "}" {
            let (kind, name, start) = current.take().unwrap();
            blocks.push(Block { kind, name, start, end: index });
        }
    }
    blocks
}

/// `ui::group : _nameless.0abc {` → (`ui::group`, `_nameless.0abc`).
fn block_header(line: &str) -> Option<(&str, &str)> {
    let rest = line.trim_end().strip_suffix('{')?.trim_end();
    let (kind, name) = rest.split_once(" : ")?;
    let kind_ok = kind
        .strip_prefix("ui::")
        .is_some_and(|word| !word.is_empty() && word.chars().all(|c| c.is_alphanumeric() || c == '_'));
    (kind_ok && !name.is_empty() && !name.contains(char::is_whitespace)).then_some((kind, name))
}

/// A field's value in a block (`id: 100` → `100`).
fn field<'a>(lines: &[&'a str], block: &Block, name: &str) -> Option<&'a str> {
    lines[block.start + 1..block.end].iter().find_map(|line| {
        let (key, value) = line.trim().split_once(':').unwrap_or((line.trim(), ""));
        (key == name).then(|| value.trim())
    })
}

/// Adds the WestPlay screen image `texture` as the top layer of the GPS script's "screen on" group (id 100):
/// a child of the group, over the whole of it, or over the part of it the display shows (`shown`). The rest
/// of the script stays as it is.
///
/// A group whose own box is a small corner of what its children cover (ATS's Freightliner Cascadia and Western
/// Star 57X: a 128 x 128 box, children over the whole 1440 x 540 screen) is taken as the children's extent.
pub fn patch_gps_script(text: &str, texture: &str, shown: Option<&ShownPart>) -> Result<String, String> {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let lines: Vec<&str> = text.split(newline).collect();
    let blocks = blocks(&lines);
    let group = blocks
        .iter()
        .find(|block| block.kind == "ui::group" && field(&lines, block, "id") == Some(SCREEN_ON_GROUP))
        .or_else(|| {
            // Custom GPS-only mod scripts that draw a `ui::map` directly without an `id: 100` group:
            // fall back to the map's parent group or root window (strictly only when `ui::map` is present).
            let map = blocks.iter().find(|block| block.kind == "ui::map")?;
            field(&lines, map, "my_parent")
                .and_then(|parent_name| blocks.iter().find(|block| block.name == parent_name))
                .or_else(|| blocks.iter().find(|block| block.kind == "ui::window"))
        })
        .ok_or("no group with id 100")?;
    // Attach to the root `ui::window` (always drawn, even when `id: 100` is hidden with truck electrics off)
    // so the plugin can either keep WestPlay on or make it transparent to show the game's `id: 200` off-screen.
    let parent = blocks
        .iter()
        .find(|block| block.kind == "ui::window" && field(&lines, block, "my_children").is_some())
        .unwrap_or(group);
    let count: usize =
        field(&lines, parent, "my_children").unwrap_or("0").parse().map_err(|_| "my_children isn't a count")?;
    let coord = |name| field(&lines, group, name).ok_or_else(|| format!("the group has no {name}"));
    let (left, right, top, bottom) = (coord("coords_l")?, coord("coords_r")?, coord("coords_t")?, coord("coords_b")?);
    let boxed = |block: &Block| -> Option<[f64; 4]> {
        let at = |name| field(&lines, block, name)?.parse::<f64>().ok();
        Some([at("coords_l")?, at("coords_r")?, at("coords_t")?, at("coords_b")?])
    };
    let area = |[l, r, t, b]: [f64; 4]| (r - l) * (t - b);
    let extent = blocks
        .iter()
        .filter(|block| field(&lines, block, "my_parent") == Some(group.name))
        .filter_map(boxed)
        .reduce(|[l, r, t, b], [l2, r2, t2, b2]| [l.min(l2), r.max(r2), t.max(t2), b.min(b2)]);
    let (left, right, top, bottom) = match (boxed(group), extent) {
        (Some(own), Some(extent)) if area(own) * 4.0 < area(extent) => {
            let at = |value: f64| format!("{}", value.round() as i64);
            (at(extent[0]), at(extent[1]), at(extent[2]), at(extent[3]))
        }
        _ => (left.to_owned(), right.to_owned(), top.to_owned(), bottom.to_owned()),
    };
    let (left, right, top, bottom) = (left.as_str(), right.as_str(), top.as_str(), bottom.as_str());
    let (left, right, top, bottom) = match shown {
        None => (left.to_owned(), right.to_owned(), top.to_owned(), bottom.to_owned()),
        Some(part) => {
            let number = |text: &str| text.parse::<f64>().map_err(|_| format!("the group's coordinate {text}"));
            let (l, r, t, b) = (number(left)?, number(right)?, number(top)?, number(bottom)?);
            // Its coordinates go up the screen: the top is the larger.
            let at = |value: f64| format!("{}", value.round() as i64);
            (
                at(l + (r - l) * part.left),
                at(l + (r - l) * part.right),
                at(t - (t - b) * part.top),
                at(t - (t - b) * part.bottom),
            )
        }
    };
    let element = "_nameless.westplay.screen";

    let mut body = Vec::new();
    for line in &lines[parent.start + 1..parent.end] {
        let trimmed = line.trim();
        let line = if trimmed.starts_with("my_children:") {
            format!(" my_children: {}", count + 1)
        } else {
            (*line).to_owned()
        };
        let after = if count == 0 {
            trimmed.starts_with("my_children:")
        } else {
            trimmed.starts_with(&format!("my_children[{}]:", count - 1))
        };
        body.push(line);
        if after {
            body.push(format!(" my_children[{count}]: {element}"));
        }
    }
    let screen = [
        String::new(),
        format!("ui::text : {element} {{"),
        format!(" text: \"<img src=/{SCREEN_DIR}/{texture}.mat xscale=stretch yscale=stretch>\""),
        format!(" coords_l: {left}"),
        format!(" coords_r: {right}"),
        format!(" coords_t: {top}"),
        format!(" coords_b: {bottom}"),
        " area_l: 1".into(),
        " area_r: 0".into(),
        " area_t: 0".into(),
        " area_b: 1".into(),
        " id: 0".into(),
        format!(" layer: {SCREEN_LAYER}"),
        " tab: -1".into(),
        " pointer: -1".into(),
        format!(" my_parent: {}", parent.name),
        "}".into(),
    ];
    let last_end = blocks.last().map(|block| block.end).ok_or("no blocks")?;
    let mut patched: Vec<String> = lines[..=parent.start].iter().map(|line| (*line).to_owned()).collect();
    patched.extend(body);
    patched.extend(lines[parent.end..=last_end].iter().map(|line| (*line).to_owned()));
    patched.extend(screen);
    patched.extend(lines[last_end + 1..].iter().map(|line| (*line).to_owned()));
    let patched = patched.join(newline);
    // The split screen: the game's map in its half of what WestPlay's image covers.
    match (left.parse::<f64>(), right.parse::<f64>()) {
        (Ok(l), Ok(r)) if split() != Split::Off => Ok(squeeze_map(&patched, newline, [l, r], split())),
        _ => Ok(patched),
    }
}

/// Adds the cab's mark (`texture`, `cab_mark`) to a dashboard script: a child of its window (its one block with no
/// parent), a unit square in the window's corner, fully transparent. The rest of the script stays as it is.
pub fn patch_dashboard_script(text: &str, texture: &str) -> Result<String, String> {
    if text.contains("_nameless.westplay.cab") {
        return Err("has the mark already".into());
    }
    // Its left and bottom corner, a unit in from both (its coordinates may go up the screen or down it).
    add_to_window(text, "_nameless.westplay.cab", texture, |[left, _, top, bottom]| {
        let inward = if top >= bottom { 1.0 } else { -1.0 };
        [left, left + 1.0, bottom + inward, bottom]
    })
}

/// Adds the WestPlay screen image `texture` to a window screen's script ([`WindowScreen`]), over the part of the
/// window its glass shows (`shown`), on top. The rest of the script stays as it is.
pub fn patch_window_script(text: &str, texture: &str, shown: &ShownPart) -> Result<String, String> {
    if text.contains("_nameless.westplay.screen") {
        return Err("has the screen already".into());
    }
    // Its coordinates may go up the screen or down it: its top is the top, either way. The script's coordinates are
    // whole units, a unit some pixels of the screen: each edge rounded outward, and a unit further, so none of what's
    // under it shows at the glass's edge (rounded to the nearest, the toy GPS's map showed a pixel's line at the
    // Setra's tablet's top and bottom: owner 2026-10-26).
    add_to_window(text, "_nameless.westplay.screen", texture, |[l, r, t, b]| {
        let outward = |inside: f64, outside: f64, value: f64| {
            if outside >= inside { value.ceil() + 1.0 } else { value.floor() - 1.0 }
        };
        let (left, right) = (l + (r - l) * shown.left, l + (r - l) * shown.right);
        let (top, bottom) = (t - (t - b) * shown.top, t - (t - b) * shown.bottom);
        [
            outward(right, left, left),
            outward(left, right, right),
            outward(bottom, top, top),
            outward(top, bottom, bottom),
        ]
    })
}

/// A window of WestPlay's for a window screen whose script the game doesn't have: 1000 units each way, nothing in it.
fn own_window() -> String {
    [
        "SiiNunit",
        "{",
        "ui::window : _nameless.westplay.window {",
        " window_handler: null",
        " clip_children: true",
        " keep_aspect: none",
        " user_string_data: \"\"",
        " first_direction_focus_id: 0",
        " fitting: false",
        " my_children: 0",
        " coords_l: 0",
        " coords_r: 1000",
        " coords_t: 1000",
        " coords_b: 0",
        " area_l: 0",
        " area_r: 1000",
        " area_t: 1000",
        " area_b: 0",
        " id: 0",
        " layer: 0",
        " tab: -1",
        " pointer: -1",
        " my_parent: null",
        "}",
        "",
        "}",
        "",
    ]
    .join("\n")
}

/// Adds `texture`'s image to a UI script as the last child of its window (its one block with no parent), as `element`,
/// where `place` puts it (left, right, top, bottom) from the window's own coordinates (the same).
fn add_to_window(
    text: &str,
    element: &str,
    texture: &str,
    place: impl Fn([f64; 4]) -> [f64; 4],
) -> Result<String, String> {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let lines: Vec<&str> = text.split(newline).collect();
    let blocks = blocks(&lines);
    let roots: Vec<&Block> = blocks.iter().filter(|block| field(&lines, block, "my_parent") == Some("null")).collect();
    let [window] = roots[..] else { return Err(format!("{} blocks without a parent, not one", roots.len())) };
    let count: usize =
        field(&lines, window, "my_children").unwrap_or("0").parse().map_err(|_| "my_children isn't a count")?;
    let coord = |name| -> Result<f64, String> {
        let text = field(&lines, window, name).ok_or_else(|| format!("the window has no {name}"))?;
        text.parse().map_err(|_| format!("the window's {name} {text}"))
    };
    let [left, right, top, bottom] =
        place([coord("coords_l")?, coord("coords_r")?, coord("coords_t")?, coord("coords_b")?]);
    let at = |value: f64| format!("{}", value.round() as i64);

    let mut body = Vec::new();
    for line in &lines[window.start + 1..window.end] {
        let trimmed = line.trim();
        let line = if trimmed.starts_with("my_children:") {
            format!(" my_children: {}", count + 1)
        } else {
            (*line).to_owned()
        };
        let after = if count == 0 {
            trimmed.starts_with("my_children:")
        } else {
            trimmed.starts_with(&format!("my_children[{}]:", count - 1))
        };
        body.push(line);
        if after {
            body.push(format!(" my_children[{count}]: {element}"));
        }
    }
    let image = [
        String::new(),
        format!("ui::text : {element} {{"),
        format!(" text: \"<img src=/{SCREEN_DIR}/{texture}.mat xscale=stretch yscale=stretch>\""),
        format!(" coords_l: {}", at(left)),
        format!(" coords_r: {}", at(right)),
        format!(" coords_t: {}", at(top)),
        format!(" coords_b: {}", at(bottom)),
        " area_l: 1".into(),
        " area_r: 0".into(),
        " area_t: 0".into(),
        " area_b: 1".into(),
        " id: 0".into(),
        format!(" layer: {SCREEN_LAYER}"),
        " tab: -1".into(),
        " pointer: -1".into(),
        format!(" my_parent: {}", window.name),
        "}".into(),
    ];
    let last_end = blocks.last().map(|block| block.end).ok_or("no blocks")?;
    let mut patched: Vec<String> = lines[..=window.start].iter().map(|line| (*line).to_owned()).collect();
    patched.extend(body);
    patched.extend(lines[window.end..=last_end].iter().map(|line| (*line).to_owned()));
    patched.extend(image);
    patched.extend(lines[last_end + 1..].iter().map(|line| (*line).to_owned()));
    Ok(patched.join(newline))
}

/// A zip of `files` (path, contents), deflated, as the game reads `.scs` mods.
pub(crate) fn zip(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut zip = ZipWriter::new(&mut out);
    for (path, contents) in files {
        zip.put(path, contents, None).expect("zipping to memory");
    }
    zip.finish().expect("zipping to memory");
    out
}

/// A zip written a file at a time.
struct ZipWriter<'a, W: Write> {
    out: &'a mut W,
    /// How much is written.
    at: u64,
    directory: Vec<u8>,
    count: usize,
}

impl<'a, W: Write> ZipWriter<'a, W> {
    fn new(out: &'a mut W) -> Self {
        Self { out, at: 0, directory: Vec::new(), count: 0 }
    }

    fn write(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        self.at += bytes.len() as u64;
        self.out.write_all(bytes)
    }

    /// A size or place in the file: 4 GB at most (no ZIP64).
    fn small(value: u64) -> std::io::Result<[u8; 4]> {
        let value = u32::try_from(value).map_err(|_| std::io::Error::other("the mod is over 4 GB"))?;
        Ok(value.to_le_bytes())
    }

    /// `contents` at `path`: deflated here, or `packed`, them deflated already.
    fn put(&mut self, path: &str, contents: &[u8], packed: Option<Vec<u8>>) -> std::io::Result<()> {
        let packed = match packed {
            Some(packed) => packed,
            None => {
                let mut encoder = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
                encoder.write_all(contents)?;
                encoder.finish()?
            }
        };
        let mut crc = flate2::Crc::new();
        crc.update(contents);
        // Version 2.0, no flags, deflated, no time.
        let mut common = Vec::with_capacity(26);
        common.extend(20u16.to_le_bytes());
        common.extend(0u16.to_le_bytes());
        common.extend(8u16.to_le_bytes());
        common.extend([0u8; 4]);
        common.extend(crc.sum().to_le_bytes());
        common.extend(Self::small(packed.len() as u64)?);
        common.extend(Self::small(contents.len() as u64)?);
        common.extend((path.len() as u16).to_le_bytes());
        common.extend(0u16.to_le_bytes());
        self.directory.extend(b"PK\x01\x02");
        self.directory.extend(20u16.to_le_bytes());
        self.directory.extend(&common);
        // No comment, disk 0, no attributes.
        self.directory.extend([0u8; 10]);
        self.directory.extend(Self::small(self.at)?);
        self.directory.extend(path.as_bytes());
        self.count += 1;
        self.write(b"PK\x03\x04")?;
        self.write(&common)?;
        self.write(path.as_bytes())?;
        self.write(&packed)
    }

    /// The directory and the end, after the last file.
    fn finish(mut self) -> std::io::Result<()> {
        let offset = Self::small(self.at)?;
        let directory = std::mem::take(&mut self.directory);
        self.write(&directory)?;
        let mut end = b"PK\x05\x06".to_vec();
        end.extend([0u8; 4]);
        end.extend((self.count as u16).to_le_bytes());
        end.extend((self.count as u16).to_le_bytes());
        end.extend(Self::small(directory.len() as u64)?);
        end.extend(offset);
        end.extend(0u16.to_le_bytes());
        self.write(&end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_split_screen_squeezes_the_map_into_its_half_unstretched() {
        let script = "SiiNunit\n{\nui::text : _nameless._.bare_map {\n text: \"<img src=/material/ui/dashboard/bare_map.mat left=0.125 right=0.875 bottom=0.35 top=0.68 xscale=stretch yscale=stretch>\"\n coords_l: 0\n coords_r: 1280\n coords_t: 656\n coords_b: 106\n my_parent: _nameless.group\n}\n\nui::text : _nameless._.clock {\n text: \"12:00\"\n coords_l: 0\n coords_r: 200\n}\n\n}";
        let right = squeeze_map(script, "\n", [0.0, 1280.0], Split::MapRight);
        assert!(right.contains(" coords_l: 640\n coords_r: 1280"));
        // Half as wide on the screen, half as much of the map across, round the same middle.
        assert!(right.contains("left=0.3125 right=0.6875 bottom=0.35 top=0.68"));
        // Its height, and what doesn't show the map, as they were.
        assert!(right.contains(" coords_t: 656\n coords_b: 106"));
        assert!(right.contains(" coords_l: 0\n coords_r: 200"));
        let left = squeeze_map(script, "\n", [0.0, 1280.0], Split::MapLeft);
        assert!(left.contains(" coords_l: 0\n coords_r: 640"));
        assert_eq!(squeeze_map(script, "\n", [0.0, 1280.0], Split::Off), script);
        // A screen showing the map off to one side (the Volvo FH 2024's): round the truck, in the map's middle.
        let aside = script.replace("left=0.125 right=0.875", "left=0 right=0.75");
        let squeezed = squeeze_map(&aside, "\n", [0.0, 1280.0], Split::MapLeft);
        assert!(squeezed.contains("left=0.3125 right=0.6875"), "{squeezed}");
    }

    #[test]
    fn installs_the_mod_whole_and_says_which_step_failed_where() {
        let root = std::env::temp_dir().join(format!("westplay-install-{}", std::process::id()));
        let mod_dir = root.join("Euro Truck Simulator 2").join("mod");
        let path = install(b"mod", &mod_dir).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"mod");
        assert!(!mod_dir.join(format!("{FILE_NAME}.partial")).exists());
        // A file where the folder should be: the step and its path in the error.
        let blocked = root.join("blocked");
        std::fs::write(&blocked, b"").unwrap();
        // The one in place open (the game's): beside it, then put in place by the next install that can.
        assert_eq!(upcoming(&mod_dir), path);
        let open = std::fs::File::open(&path).unwrap();
        let next = install(b"mod 2", &mod_dir);
        if let Ok(next) = &next
            && *next != path
        {
            assert_eq!(upcoming(&mod_dir), *next);
            drop(open);
            assert_eq!(install(b"mod 3", &mod_dir).unwrap(), path);
            assert!(!next_path(&mod_dir).exists());
        }
        let error = install(b"mod", &blocked.join("mod")).unwrap_err().to_string();
        assert!(error.starts_with("making the folder ") && error.contains("blocked"), "{error}");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Built into its folder a file at a time, it's the same mod, byte for byte; made again with a file changed, the
    /// rest taken from the one there, the same too; and one it can't read leaves the one in place as it was.
    #[test]
    fn written_a_file_at_a_time_its_the_same_mod() {
        let dir = std::env::temp_dir().join(format!("westplay-streamed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let on_disk = dir.join("walk.pma");
        std::fs::write(&on_disk, b"walking ".repeat(5000)).unwrap();
        let wanted = |text: &str| {
            vec![
                ("a/empty.sii".to_owned(), Vec::new()),
                ("def/text.sii".to_owned(), text.as_bytes().to_vec()),
                ("model/walk.pma".to_owned(), std::fs::read(&on_disk).unwrap()),
            ]
        };
        let make = |text: &str, file: &Path| {
            let mut files: BTreeMap<_, _> =
                wanted(text).into_iter().map(|(path, bytes)| (path, Content::Made(bytes))).collect();
            files.insert("model/walk.pma".into(), Content::OnDisk(file.to_owned()));
            install_made(&dir, |out| {
                let before = Archive::open(&upcoming(&dir)).ok();
                write_files(files, before.as_ref(), out).map_err(|error| std::io::Error::other(error.to_string()))
            })
        };
        for text in ["one", "another"] {
            let path = make(text, &on_disk).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), zip(&wanted(text)), "{text}");
        }
        assert!(make("third", &dir.join("none.pma")).is_err());
        assert_eq!(std::fs::read(dir.join(FILE_NAME)).unwrap(), zip(&wanted("another")));
        assert!(!dir.join(format!("{FILE_NAME}.partial")).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Optional in convoys: a friend without WestPlay can join, and be joined.
    #[test]
    fn the_mod_is_optional_in_convoys() {
        let units = westplay_mapdata::sii::parse(&manifest());
        let package = units.iter().find(|unit| unit.class == "mod_package").expect("a mod_package");
        assert_eq!(package.get("mp_mod_optional"), Some("true"));
    }

    /// A GPS script laid out as the game's: a window, the "screen on" group with two children, and them.
    const SCRIPT: &str = "SiiNunit\n{\nui::window : _nameless.1 {\n my_children: 1\n my_children[0]: _nameless.2\n}\n\nui::group : _nameless.2 {\n coords_l: 0\n coords_r: 1279\n coords_t: 719\n coords_b: 0\n id: 100\n my_children: 2\n my_children[0]: _nameless.3\n my_children[1]: _nameless.4\n my_parent: _nameless.1\n}\n\nui::text : _nameless.3 {\n my_parent: _nameless.2\n}\n\nui::text : _nameless.4 {\n my_parent: _nameless.2\n}\n\n}\n";

    #[test]
    fn adds_the_screen_on_top_of_the_screen_on_group() {
        let patched = patch_gps_script(SCRIPT, "screen_generic", None).unwrap();
        assert!(patched.contains(" my_children: 2\n my_children[0]: _nameless.2\n my_children[1]: _nameless.westplay.screen\n"));
        assert!(patched.contains("ui::text : _nameless.westplay.screen {\n text: \"<img src=/material/ui/westplay/screen_generic.mat xscale=stretch yscale=stretch>\"\n coords_l: 0\n coords_r: 1279\n coords_t: 719\n coords_b: 0\n"));
        assert!(patched.contains(" layer: 100\n tab: -1\n pointer: -1\n my_parent: _nameless.1\n}\n\n}\n"));
        // The screen-on group still keeps its two original children untouched.
        assert!(patched.contains(" id: 100\n my_children: 2\n my_children[0]: _nameless.3\n my_children[1]: _nameless.4\n"));
    }

    #[test]
    fn puts_the_screen_on_the_part_the_display_shows() {
        // The 7" Scania's: the stock square's full width, rows 12.2%-73.5% from its top; `generic` covers all of it.
        let square = SCRIPT.replace("coords_r: 1279", "coords_r: 256").replace("coords_t: 719", "coords_t: 256");
        assert!(SHOWN_PARTS.iter().find(|(id, _)| *id == "generic").is_none());
        let shown = SHOWN_PARTS.iter().find(|(id, _)| *id == "scania-7").map(|(_, part)| part);
        let patched = patch_gps_script(&square, "screen_scania_7", shown).unwrap();
        let placed = "screen_scania_7.mat xscale=stretch yscale=stretch>\"\n coords_l: 1\n coords_r: 255\n coords_t: 225\n coords_b: 68\n";
        assert!(patched.contains(placed), "{patched}");
        // The group itself keeps its coordinates.
        assert!(patched.contains(" coords_r: 256\n coords_t: 256\n coords_b: 0\n id: 100\n"));
    }

    #[test]
    fn a_corner_sized_group_gets_the_screen_over_its_childrens_extent() {
        // ATS's Cascadia: a 128 x 128 group in the corner, its children over the whole 1440 x 540 screen.
        let children = |l: u32, r: u32| format!(" coords_l: {l}\n coords_r: {r}\n coords_t: 540\n coords_b: 0\n");
        let script = SCRIPT
            .replace(
                " coords_r: 1279\n coords_t: 719\n coords_b: 0\n",
                " coords_r: 128\n coords_t: 540\n coords_b: 412\n",
            )
            .replace("ui::text : _nameless.3 {\n", &format!("ui::text : _nameless.3 {{\n{}", children(0, 124)))
            .replace("ui::text : _nameless.4 {\n", &format!("ui::text : _nameless.4 {{\n{}", children(124, 1440)));
        let patched = patch_gps_script(&script, "screen_cascadia", None).unwrap();
        let placed = "screen_cascadia.mat xscale=stretch yscale=stretch>\"\n coords_l: 0\n coords_r: 1440\n coords_t: 540\n coords_b: 0\n";
        assert!(patched.contains(placed), "{patched}");
        // A group as large as its children keeps its own box.
        let kept =
            SCRIPT.replace("ui::text : _nameless.3 {\n", &format!("ui::text : _nameless.3 {{\n{}", children(0, 1300)));
        assert!(
            patch_gps_script(&kept, "x", None)
                .unwrap()
                .contains("x.mat xscale=stretch yscale=stretch>\"\n coords_l: 0\n coords_r: 1279\n")
        );
    }

    #[test]
    fn the_s_bevs_screens_file_gets_the_sharp_size() {
        let root = std::env::temp_dir().join(format!("westplay-sharp-bev-{}", std::process::id()));
        let dir = root.join("def/vehicle/truck/scania.s_2024e/interior");
        std::fs::create_dir_all(&dir).unwrap();
        let files = GameFiles::new(vec![westplay_mapdata::files::Mount::Folder(root.clone())]);
        let path = SHARP_SCREENS[0];
        // Not in the game (its DLC not owned): nothing to make.
        assert_eq!(sharp_screens_file(&files, path), Ok(None));
        // As the game has it: the size line made the sharp one, the rest as it was.
        let stock = "\tdashboard_path: \"/ui/dashboard/scania_s_2024e.sii\"\r\n\r\n\tgps_path: \"/ui/gps.sii\"\r\n\tgps_drawable_size: (256, 256)\r\n";
        std::fs::write(root.join(path), stock).unwrap();
        let sharp = String::from_utf8(sharp_screens_file(&files, path).unwrap().unwrap()).unwrap();
        assert_eq!(
            sharp,
            stock
                .replace("/ui/gps.sii", "/ui/dashboard/westplay_scania_7_gps.sii")
                .replace("(256, 256)", "(2048, 2048)")
        );
        // Another screen named: left as the game has it.
        std::fs::write(root.join(path), stock.replace("/ui/gps.sii", "/ui/dashboard/other_gps.sii")).unwrap();
        assert!(sharp_screens_file(&files, path).is_err());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_7_inch_interiors_get_a_sharp_screen() {
        let root = smart_dash_game("sharp", "/ui/dashboard/scania_2025_gps.sii");
        for truck in ["s", "r"] {
            let unit = format!("{truck}_high_black_dark");
            let path = root.join(format!("def/vehicle/truck/scania.{truck}_2016/interior/cab_{unit}.sii"));
            let text = format!(
                "SiiNunit\r\n{{\r\naccessory_interior_data: {unit}\r\n{{\r\n\tdashboard_path: \"/ui/dashboard/scania_2016_std.sii\"\r\n\r\n\tglass_panes[]: x\r\n}}\r\n}}\r\n"
            );
            std::fs::write(path, text).unwrap();
            // An exclusive interior names the stock screen itself.
            let exclusive =
                root.join(format!("def/vehicle/truck/scania.{truck}_2016/interior/cab_{truck}_high_v8.sii"));
            let text = "SiiNunit\r\n{\r\naccessory_interior_data: v8\r\n{\r\n\tdashboard_path: \"/ui/dashboard/scania_2016_exc.sii\"\r\n\tgps_path: \"/ui/gps.sii\"\r\n}\r\n}\r\n";
            std::fs::write(exclusive, text).unwrap();
        }
        let files = GameFiles::new(vec![westplay_mapdata::files::Mount::Folder(root.clone())]);
        let (bytes, built) = build(&files, &[], &GameFiles::new(Vec::new()), &cab_mark::Marks::default()).unwrap();
        assert_eq!(built.not_sharp, None);
        let out = root.join("westplay.scs");
        std::fs::write(&out, bytes).unwrap();
        let archive = westplay_mapdata::archive::Archive::open(&out).unwrap();
        let text = |path: &str| archive.read(path).unwrap().map(|bytes| String::from_utf8(bytes).unwrap());
        for truck in ["s", "r"] {
            let dir = format!("def/vehicle/truck/scania.{truck}_2016/interior");
            let interior = text(&format!("{dir}/cab_{truck}_high_black_dark.sii")).unwrap();
            let sized = "\tdashboard_path: \"/ui/dashboard/scania_2016_std.sii\"\r\n\tgps_path: \"/ui/dashboard/westplay_scania_7_gps.sii\"\r\n\tgps_drawable_size: (2048, 2048)\r\n\r\n\tglass_panes[]: x\r\n";
            assert!(interior.contains(sized), "{interior}");
            let v8 = text(&format!("{dir}/cab_{truck}_high_v8.sii")).unwrap();
            let sized = "exc.sii\"\r\n\tgps_drawable_size: (2048, 2048)\r\n\tgps_path: \"/ui/dashboard/westplay_scania_7_gps.sii\"\r\n";
            assert!(v8.contains(sized), "{v8}");
            // The Smart Dash's own interior `.sii` isn't touched (`computers_2025.sui` is upgraded separately).
            assert_eq!(text(&format!("{dir}/cab_{truck}_high_smartdash_dark.sii")), None);
        }
        drop(archive);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn marks_a_dashboard_in_its_windows_corner_once() {
        let script = "SiiNunit\r\n{\r\nui::window : _nameless.w {\r\n my_children: 0\r\n coords_l: 10\r\n coords_r: 500\r\n coords_t: 0\r\n coords_b: 300\r\n my_parent: null\r\n}\r\n\r\n}\r\n";
        let patched = patch_dashboard_script(script, "cab_mark").unwrap();
        assert!(patched.contains(" my_children: 1\r\n my_children[0]: _nameless.westplay.cab\r\n"), "{patched}");
        // Its coordinates going down the screen: the square a unit up from the bottom corner.
        assert!(
            patched.contains(" coords_l: 10\r\n coords_r: 11\r\n coords_t: 299\r\n coords_b: 300\r\n"),
            "{patched}"
        );
        assert!(
            patched.ends_with("my_parent: _nameless.w\r\n}\r\n\r\n}\r\n") && !patched.contains("\r\r"),
            "{patched}"
        );
        assert!(patch_dashboard_script(&patched, "cab_mark").is_err());
        // Two windows: which is the dashboard's isn't known.
        let two = script.replace("\r\n\r\n}", "\r\nui::window : _nameless.v {\r\n my_parent: null\r\n}\r\n}");
        assert!(patch_dashboard_script(&two, "cab_mark").is_err());
    }

    #[test]
    fn keeps_a_scripts_windows_line_endings() {
        let patched = patch_gps_script(&SCRIPT.replace('\n', "\r\n"), "screen_generic", None).unwrap();
        assert!(patched.contains(" my_children[1]: _nameless.westplay.screen\r\n") && !patched.contains("\r\r"));
    }

    #[test]
    fn refuses_a_script_without_a_screen_on_group() {
        assert_eq!(
            patch_gps_script(&SCRIPT.replace("id: 100", "id: 7"), "x", None),
            Err("no group with id 100".into())
        );
    }

    #[test]
    fn makes_a_transparent_texture_of_each_layouts_size() {
        let dds = transparent_dds(1280, 721);
        assert_eq!(&dds[..4], b"DDS ");
        assert_eq!(u32::from_le_bytes(dds[12..16].try_into().unwrap()), 721);
        assert_eq!(u32::from_le_bytes(dds[128..132].try_into().unwrap()), 91);
        assert_eq!(dds.len(), 148 + 1280 * 721 * 4);
        assert!(dds[148..].iter().all(|&byte| byte == 0));
    }

    /// The real thing: the mod built from the game installed on this PC (written to the temp folder, not the
    /// game's). `cargo test -p westplay-setup -- --ignored --nocapture builds_the_mod`
    #[test]
    #[ignore = "reads the PC's game"]
    fn builds_the_mod_from_the_installed_game() {
        // Each game installed (ATS's and ETS2's, owner 2026-11-02), its own trucks with the tablet.
        for game in crate::game::find() {
            let files = GameFiles::install(&game.dir).unwrap();
            let (bytes, built) = build(&files, &[], &GameFiles::new(Vec::new()), &cab_mark::Marks::default()).unwrap();
            let out = std::env::temp_dir().join(format!("{}-{FILE_NAME}", game.kind.sdk_id()));
            std::fs::write(&out, &bytes).unwrap();
            println!(
                "{}: {} bytes, patched {:?}, missing {:?}: {}",
                game.kind.name(),
                bytes.len(),
                built.patched,
                built.missing,
                out.display()
            );
            // Every layout's in it: the app doesn't make it again.
            assert!(layouts_current(&out));
            let archive = westplay_mapdata::archive::Archive::open(&out).unwrap();
            for layout in screen_layouts().iter().filter(|layout| built.patched.contains(&layout.id)) {
                for script in layout.gps_scripts.iter().filter_map(|script| archive.read(script).unwrap()) {
                    let script = String::from_utf8(script).unwrap();
                    assert!(script.contains("_nameless.westplay.screen"), "{}", layout.id);
                }
            }
            assert!(built.patched.contains(&TABLET));
            let truck = match game.kind {
                crate::game::Kind::Ats => "kenworth.w900",
                crate::game::Kind::Ets2 => "mercedes.actros2014",
            };
            let tablet = format!("def/vehicle/truck/{truck}/accessory/toyhang/westplay_tablet.sii");
            assert!(archive.read(&tablet).unwrap().is_some(), "{tablet}");
            assert!(archive.read("vehicle/truck/upgrade/westplay_tablet/westplay_tablet_hang.pmg").unwrap().is_some());
        }
        assert!(!layouts_current(&std::env::temp_dir().join("none.scs")));
    }

    /// A game folder with the Smart Dash's script and screens file, and an Advanced and a 10.1" interior in
    /// each truck's folder (`gps_path`: what its screens file names).
    fn smart_dash_game(name: &str, gps_path: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("westplay-own-screen-{name}-{}", std::process::id()));
        let write = |path: &str, text: &str| {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write("ui/dashboard/scania_2025_gps.sii", SCRIPT);
        for truck in ["s", "r"] {
            let dir = format!("def/vehicle/truck/scania.{truck}_2016/interior");
            write(
                &format!("{dir}/computers_2025.sui"),
                &format!("\tgps_path:\"{gps_path}\"\r\n\tgps_drawable_size: (1024, 512)\r\n"),
            );
            let interior = |unit: &str| {
                format!(
                    "SiiNunit\r\n{{\r\naccessory_interior_data: {unit}\r\n{{\r\n@include \"computers_2025.sui\"\r\n}}\r\n}}\r\n"
                )
            };
            write(&format!("{dir}/cab_{truck}_high_smartdash_advanced_dark.sii"), &interior("a_sda_drk"));
            write(&format!("{dir}/cab_{truck}_high_smartdash_dark.sii"), &interior("a_sd_drk"));
        }
        root
    }

    #[test]
    fn the_smart_dash_advanced_gets_a_screen_of_its_own() {
        let root = smart_dash_game("whole", "/ui/dashboard/scania_2025_gps.sii");
        let files = GameFiles::new(vec![westplay_mapdata::files::Mount::Folder(root.clone())]);
        let (bytes, built) = build(&files, &[], &GameFiles::new(Vec::new()), &cab_mark::Marks::default()).unwrap();
        assert!(built.patched.contains(&"scania-2025") && built.patched.contains(&"scania-2025-advanced"));
        // No 7" interiors here (the Smart Dash's alone): the build says the 7" screen stays as the game has it.
        assert_eq!(built.not_sharp.as_deref(), Some("no 7\" interiors"));
        let out = root.join("westplay.scs");
        std::fs::write(&out, bytes).unwrap();
        let archive = westplay_mapdata::archive::Archive::open(&out).unwrap();
        let text = |path: &str| archive.read(path).unwrap().map(|bytes| String::from_utf8(bytes).unwrap());
        // Its own script, patched with its own texture.
        let script = text("ui/dashboard/westplay_scania_2025_advanced_gps.sii").unwrap();
        assert!(script.contains("/material/ui/westplay/screen_scania_2025_advanced.mat"), "{script}");
        for truck in ["s", "r"] {
            let dir = format!("def/vehicle/truck/scania.{truck}_2016/interior");
            let screens = text(&format!("{dir}/westplay_computers_2025_advanced.sui")).unwrap();
            assert_eq!(
                screens,
                "\tgps_path:\"/ui/dashboard/westplay_scania_2025_advanced_gps.sii\"\r\n\tgps_drawable_size: (2048, 1024)\r\n"
            );
            let advanced = text(&format!("{dir}/cab_{truck}_high_smartdash_advanced_dark.sii")).unwrap();
            assert!(advanced.contains("@include \"westplay_computers_2025_advanced.sui\"\r\n"), "{advanced}");
            assert!(advanced.contains("accessory_interior_data: a_sda_drk\r\n"));
            // The 10.1" isn't touched.
            assert_eq!(text(&format!("{dir}/cab_{truck}_high_smartdash_dark.sii")), None);
        }
        drop(archive);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_own_screen_not_as_read_is_left_out_whole() {
        // A screens file naming another script (a game update): no Advanced screen, and nothing of it.
        let root = smart_dash_game("unlike", "/ui/dashboard/scania_2026_gps.sii");
        let files = GameFiles::new(vec![westplay_mapdata::files::Mount::Folder(root.clone())]);
        let (bytes, built) = build(&files, &[], &GameFiles::new(Vec::new()), &cab_mark::Marks::default()).unwrap();
        assert!(built.patched.contains(&"scania-2025") && built.missing.contains(&"scania-2025-advanced"));
        let out = root.join("westplay.scs");
        std::fs::write(&out, bytes).unwrap();
        let archive = westplay_mapdata::archive::Archive::open(&out).unwrap();
        assert_eq!(archive.read("ui/dashboard/westplay_scania_2025_advanced_gps.sii").unwrap(), None);
        let interior = "def/vehicle/truck/scania.s_2016/interior/cab_s_high_smartdash_advanced_dark.sii";
        assert_eq!(archive.read(interior).unwrap(), None);
        drop(archive);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A bus mod's folder: its GPS script (`script`, a 256 x 256 screen) and its interiors (`interiors`: each its
    /// file's name and text).
    fn bus_mod(root: &Path, truck: &str, script: &str, interiors: &[(&str, String)]) -> PathBuf {
        let screen = "SiiNunit\n{\nui::window : _nameless.1 {\n my_children: 1\n my_children[0]: _nameless.2\n}\n\nui::group : _nameless.2 {\n coords_l: 0\n coords_r: 256\n coords_t: 256\n coords_b: 0\n id: 100\n my_children: 1\n my_children[0]: _nameless.3\n my_parent: _nameless.1\n}\n\nui::text : _nameless.3 {\n my_parent: _nameless.2\n}\n\n}\n";
        let folder = root.join(truck);
        let dir = folder.join(format!("def/vehicle/truck/{truck}/interior"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::create_dir_all(folder.join(script).parent().unwrap()).unwrap();
        std::fs::write(folder.join(script), screen).unwrap();
        for (name, text) in interiors {
            std::fs::write(dir.join(name), text).unwrap();
        }
        folder
    }

    /// An interior's definition naming `gps` as its screen (as the coaches' are written), its model `model`.
    fn bus_interior(unit: &str, model: &str, gps: &str, size: Option<&str>) -> String {
        let size = size.map(|size| format!("\r\n\tgps_drawable_size: {size}")).unwrap_or_default();
        format!(
            "SiiNunit\r\n{{\r\naccessory_interior_data : {unit}\r\n{{\r\n\tmodel: \"{model}\"\r\n\tdashboard_path: \"/ui/dashboard/d.sii\"\r\n\tgps_path:\"{gps}\"{size}\r\n}}\r\n}}\r\n"
        )
    }

    #[test]
    fn the_coaches_get_screens_of_their_own_on_the_part_their_displays_show() {
        let root = std::env::temp_dir().join(format!("westplay-mod-buses-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let t16 = "/kazanciyan/newt16shd/interior";
        let travego = bus_mod(
            &root,
            "t16shd",
            "ui/dashboard/t16_gps.sii",
            &[
                (
                    "standard.sii",
                    bus_interior("std.t16shd.interior", &format!("{t16}/model.pmd"), "/ui/dashboard/t16_gps.sii", None),
                ),
                (
                    "stdo.sii",
                    bus_interior(
                        "stdo.t16shd.interior",
                        &format!("{t16}/modelo.pmd"),
                        "/ui/dashboard/t16_gps.sii",
                        None,
                    ),
                ),
                (
                    "std23.sii",
                    bus_interior(
                        "std23.t16shd.interior",
                        &format!("{t16}/model23.pmd"),
                        "/ui/dashboard/t16_gps.sii",
                        None,
                    ),
                ),
                // Another screen: not WestPlay's.
                ("other.sii", bus_interior("oth.t16shd.interior", &format!("{t16}/model.pmd"), "/ui/gps.sii", None)),
            ],
        );
        // The 531's script by the Actros's name, its interiors' screen at 512 x 512.
        let setra = bus_mod(
            &root,
            "setradt531",
            "ui/dashboard/actros_gps.sii",
            &[(
                "standard.sii",
                bus_interior(
                    "std.setradt531.interior",
                    "/a/model.pmd",
                    "/ui/dashboard/actros_gps.sii",
                    Some("(512, 512)"),
                ),
            )],
        );
        let screen_mods = mod_screen_mods(&[travego.clone(), root.join("gone.scs"), setra.clone()]);
        let (bytes, built) =
            build(&GameFiles::new(Vec::new()), &[], &screen_mods, &cab_mark::Marks::default()).unwrap();
        for layout in ["travego-16", "travego-16-23", "setra-531"] {
            assert!(built.patched.contains(&layout), "{layout}: {built:?}");
        }
        // The others' mods aren't installed: their screens left out.
        // The Setra S 516 HD/2's screen is the game's toy GPS's, made whatever mods are installed.
        assert!(built.missing.contains(&"man-lions-coach") && built.patched.contains(&"setra-516"));
        let out = root.join("westplay.scs");
        std::fs::write(&out, &bytes).unwrap();
        let archive = Archive::open(&out).unwrap();
        let text = |path: &str| archive.read(path).unwrap().map(|bytes| String::from_utf8(bytes).unwrap());
        // Each layout's own script, WestPlay's image on the band its display shows (13.5%-75.6% from the top of
        // 256 rows, which count upwards).
        let script = text("ui/dashboard/westplay_travego_16_gps.sii").unwrap();
        assert!(script.contains("/material/ui/westplay/screen_travego_16.mat"), "{script}");
        assert!(script.contains(" coords_t: 221\n coords_b: 62\n"), "{script}");
        let script = text("ui/dashboard/westplay_travego_16_23_gps.sii").unwrap();
        assert!(script.contains(" coords_t: 222\n coords_b: 34\n"), "{script}");
        // Each interior naming WestPlay's script for its display, drawn at 1024 x 1024; the other left as it is.
        let dir = "def/vehicle/truck/t16shd/interior";
        let standard = text(&format!("{dir}/standard.sii")).unwrap();
        assert!(
            standard.contains(
                "\tgps_path: \"/ui/dashboard/westplay_travego_16_gps.sii\"\r\n\tgps_drawable_size: (2048, 2048)\r\n"
            ),
            "{standard}"
        );
        assert!(standard.contains("accessory_interior_data : std.t16shd.interior\r\n"));
        assert!(text(&format!("{dir}/stdo.sii")).unwrap().contains("westplay_travego_16_gps.sii"));
        assert!(text(&format!("{dir}/std23.sii")).unwrap().contains("westplay_travego_16_23_gps.sii"));
        assert_eq!(text(&format!("{dir}/other.sii")), None);
        // Its size replaced, not added twice.
        let setra_std = text("def/vehicle/truck/setradt531/interior/standard.sii").unwrap();
        assert_eq!(setra_std.matches("gps_drawable_size").count(), 1);
        assert!(
            setra_std.contains("gps_drawable_size: (2048, 2048)") && setra_std.contains("westplay_setra_531_gps.sii")
        );
        // Nothing of the coaches' own scripts: WestPlay's names its own.
        assert_eq!(text("ui/dashboard/actros_gps.sii"), None);
        drop(archive);

        // The built mod is as the installed coaches want it, until one changes or goes.
        assert!(mod_screens_current(&screen_mods, &out));
        let interior = travego.join(format!("{dir}/stdo.sii"));
        // Its dashboard changed in a new version of the mod (a size line alone wouldn't change WestPlay's copy, which
        // sets its own).
        let changed =
            std::fs::read_to_string(&interior).unwrap().replace("/ui/dashboard/d.sii", "/ui/dashboard/d2.sii");
        std::fs::write(&interior, changed).unwrap();
        assert!(!mod_screens_current(&mod_screen_mods(&[travego.clone(), setra.clone()]), &out));
        assert!(!mod_screens_current(&mod_screen_mods(&[travego]), &out));
        assert!(!mod_screens_current(&screen_mods, &root.join("none.scs")));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_setra_516s_screen_is_the_games_toy_gps_its_tablet_shows_the_mod_untouched() {
        let root = std::env::temp_dir().join(format!("westplay-mod-setra-toy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        // The game, with the toy GPS's script (Cabin Accessories): its window 300 x 168.
        let game = root.join("game");
        std::fs::create_dir_all(game.join("ui/dashboard")).unwrap();
        let toy = "SiiNunit\n{\nui::window : _nameless.wnd {\n my_children: 1\n my_children[0]: _nameless._.map\n coords_l: 0\n coords_r: 300\n coords_t: 168\n coords_b: 0\n my_parent: null\n}\n\nui::text : _nameless._.map {\n my_parent: _nameless.wnd\n}\n\n}\n";
        std::fs::write(game.join("ui/dashboard/gps.dlc_toys.sii"), toy).unwrap();
        let with_toy = GameFiles::new(vec![westplay_mapdata::files::Mount::Folder(game.clone())]);
        let script = "ui/dashboard/gps.dlc_toys.sii";
        let built_script = |game: &GameFiles| {
            let (bytes, built) = build(game, &[], &GameFiles::new(Vec::new()), &cab_mark::Marks::default()).unwrap();
            assert!(built.patched.contains(&"setra-516"), "{built:?}");
            let out = root.join("westplay.scs");
            std::fs::write(&out, bytes).unwrap();
            let archive = westplay_mapdata::archive::Archive::open(&out).unwrap();
            // Nothing of the bus's mod: no part of it, no interior.
            assert_eq!(archive.read("def/vehicle/truck/setra516hd/accessory/knsgps/1.sii").unwrap(), None);
            assert_eq!(archive.read("def/vehicle/truck/setra516hd/interior/standard.sii").unwrap(), None);
            String::from_utf8(archive.read(script).unwrap().unwrap()).unwrap()
        };
        // WestPlay's image over the part of the toy GPS's window the tablet's glass shows (2.14%-97.86% each way), on
        // top of its map.
        let patched = built_script(&with_toy);
        assert!(
            patched.contains(
                " my_children: 2\n my_children[0]: _nameless._.map\n my_children[1]: _nameless.westplay.screen\n"
            ),
            "{patched}"
        );
        assert!(patched.contains("screen_setra_516.mat"), "{patched}");
        assert!(patched.contains(" coords_l: 5\n coords_r: 295\n coords_t: 166\n coords_b: 2\n"), "{patched}");
        // A player without Cabin Accessories: a window of WestPlay's at its path, its image alone.
        let own = built_script(&GameFiles::new(Vec::new()));
        assert!(own.contains(" coords_l: 20\n coords_r: 980\n coords_t: 980\n coords_b: 20\n"), "{own}");
        // The Setra is one of the vehicles WestPlay draws on (no tablet of WestPlay's in it).
        assert!(mod_screen_trucks().any(|truck| truck == "setra516hd"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_coachs_interior_not_as_read_leaves_its_screen_out() {
        let root = std::env::temp_dir().join(format!("westplay-mod-bus-unlike-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        // Two gps_path lines: not as read.
        let twice = bus_interior("std.manlions.interior", "/ob/m.pmd", "/ui/gps/man_e6_gps.sii", None)
            .replace("\tdashboard_path", "\tgps_path: \"/ui/gps/man_e6_gps.sii\"\r\n\tdashboard_path");
        let lions = bus_mod(&root, "manlions", "ui/gps/man_e6_gps.sii", &[("standard.sii", twice)]);
        let (bytes, built) =
            build(&GameFiles::new(Vec::new()), &[], &mod_screen_mods(&[lions]), &cab_mark::Marks::default()).unwrap();
        assert!(built.missing.contains(&"man-lions-coach"), "{built:?}");
        let out = root.join("westplay.scs");
        std::fs::write(&out, &bytes).unwrap();
        let archive = Archive::open(&out).unwrap();
        assert_eq!(archive.read("ui/dashboard/westplay_man_lions_coach_gps.sii").unwrap(), None);
        assert_eq!(archive.read("def/vehicle/truck/manlions/interior/standard.sii").unwrap(), None);
        drop(archive);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn its_zip_reads_back() {
        let files = vec![("a/b.txt".to_owned(), b"hello".to_vec()), ("c.txt".to_owned(), vec![7u8; 5000])];
        let path = std::env::temp_dir().join(format!("westplay-mod-zip-{}.scs", std::process::id()));
        std::fs::write(&path, zip(&files)).unwrap();
        let archive = westplay_mapdata::archive::Archive::open(&path).unwrap();
        assert_eq!(archive.read("a/b.txt").unwrap().as_deref(), Some(&b"hello"[..]));
        assert_eq!(archive.read("c.txt").unwrap(), Some(vec![7u8; 5000]));
        drop(archive);
        let _ = std::fs::remove_file(path);
    }
}
