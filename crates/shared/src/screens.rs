//! In-cabin screen layouts, shared frame texture conventions, handheld/iPad dimensions, and paper/note states.

use std::sync::LazyLock;
use std::sync::atomic::Ordering;

use crate::bridge::HostBlock;
use crate::cityhash;

/// Live D3D11 screen sharpness tier in `HostBlock::screen_resolution`: applied immediately by the plugin on the next
/// frame without restarting the game.
pub const SCREEN_RES_GAME_DEFAULT: u32 = 0;
pub const SCREEN_RES_STANDARD: u32 = 1;
pub const SCREEN_RES_HIGH: u32 = 2;
pub const SCREEN_RES_ULTRA: u32 = 3;

/// Size of the app's frames, and the base size of the screen textures in the mod (`westplay_setup::game_mod`
/// builds them from these).
pub const SCREEN_WIDTH: u32 = 1280;
pub const SCREEN_HEIGHT: u32 = 720;

/// One kind of in-cabin screen: the GPS UI scripts the mod patches for it (none for WestPlay's tablet, whose
/// model shows the texture itself). See `screen_layouts.txt`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScreenLayout {
    /// Stable identifier the UI picks its screen profile by, e.g. `scania-2025`.
    pub id: &'static str,
    /// The game's scripts, e.g. `ui/dashboard/scania_2025_gps.sii`: usually one, or the same screen's in
    /// km/h and in mph (the Iveco S-Way's), sharing the layout's texture.
    pub gps_scripts: &'static [&'static str],
}

impl ScreenLayout {
    /// Height of the screen texture of the layout at `index`: `SCREEN_HEIGHT` plus the index, so each
    /// layout's texture can be recognised by its size. The extra rows repeat the frame's bottom row.
    pub fn texture_height(index: usize) -> u32 {
        SCREEN_HEIGHT + index as u32
    }
}

/// `screen_layouts.txt` as WestPlay was built with it: WestPlay's mod keeps a copy, and is made again once it differs
/// (a script added to a layout: the Renault E-Tech T's to the T 2024's, owner 2026-11-02).
pub const SCREEN_LAYOUTS_TEXT: &str = include_str!("../screen_layouts.txt");

/// All screen layouts, in `screen_layouts.txt` order (the order defines the texture sizes).
pub fn screen_layouts() -> &'static [ScreenLayout] {
    static LAYOUTS: LazyLock<Vec<ScreenLayout>> = LazyLock::new(|| parse_screen_layouts(SCREEN_LAYOUTS_TEXT));
    &LAYOUTS
}

/// The height WestPlay's page is laid out at on the layout at `index` (in [`screen_layouts`]), its width
/// [`SCREEN_WIDTH`]: the frame's own, but where the game shows the frame in another shape. The stock screen
/// (`generic`, WestPlay's only in the Scania S and R's 7" display) shows it on a display of 1.615:1 (its model's
/// screen piece: PLAN.md section C), stretching 16:9 to that: laid out at 1280 x 793, of that shape, and
/// squeezed into the frame by the app, the page shows as laid out (owner 2026-10-21). WestPlay's tablet, an iPad
/// Air 5 (owner 2026-10-27), shows the frame's 720 rows whole on its glass, 23.16 x 16.25 cm (1.425:1, its
/// model's: crates/setup tablet.rs): laid out at 1280 x 898. Oyuncuyusbis' coaches' displays, each the shape of its model's screen (its corners,
/// 2026-10-24): the Travego 16 SHD's 16.2 x 9.6 cm (1.691:1, both its bands), the Setra S 531 DT's 15.2 x 9.0 cm
/// (1.682:1), the MAN Lion's Coach's 15.3 x 9.3 cm (1.646:1); the Setra S 516 HD's tablet's, its own screen's no
/// more, 20.1 x 12.2 cm (1.648:1, 2026-10-26). ATS's trucks' own screens, by their scripts' screen areas until
/// measured in the cab: the Cascadias' and the Western Star 57X's 1440 x 540 (2.667:1, laid out 1280 x 480), the
/// Volvo VNL 2018's and VNR Electric's 800 x 480 (1.667:1), the Western Star 5700XE's 512 x 300 (1.707:1); the
/// Kenworth T680 2022's and the Volvo VNL 2025's are 16:9. ATS's Ford cars' (the Bronco's, the F-150's), 1280 x 800
/// shown whole (1.6:1).
pub fn page_height(index: usize) -> u32 {
    match screen_layouts().get(index).map(|layout| layout.id) {
        Some("scania-7") => 793,
        Some("generic") => 800,
        Some("tablet") => 898,
        Some("travego-16" | "travego-16-23") => 757,
        Some("setra-516") => 777,
        Some("setra-531") => 761,
        Some("man-lions-coach") => 778,
        Some("freightliner-cascadia" | "westernstar-57x" | "man-tgx-2020") => 480,
        Some("volvo-vnl-2018") => 768,
        Some("westernstar-5700xe") => 750,
        Some("ford-cars") => 800,
        _ => SCREEN_HEIGHT,
    }
}

/// The game's own folder in WestPlay's in Documents (`Documents\WestPlay`), by its SDK id: the mod built from it, its
/// tablet's and its mod screens' files (owner 2026-11-02: WestPlay in ETS2 too). ATS's (`ats`) are in WestPlay's folder
/// itself, where they were before ETS2 had them: `None`; ETS2's (`eut2`) in `ets2`.
pub fn westplay_game_folder(game_id: &str) -> Option<&'static str> {
    (game_id == "eut2").then_some("ets2")
}

/// Whether `id` is a slot for a mod vehicle's own screen found by setup (`screen_layouts.txt`'s `mod-1`...): which
/// mod's is in it is setup's choice, the mod's shape in [`MOD_SCREENS_FILE`].
pub fn is_mod_slot(id: &str) -> bool {
    id.strip_prefix("mod-").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The file in WestPlay's own folder, beside `westplay.scs`, of the mod screens' slots in use and the height the page
/// is laid out at in each (its width [`SCREEN_WIDTH`], the screen's shape): `mod-3 793`, a slot a line. Written by
/// setup with the mod, read by the app as the screen changes.
pub const MOD_SCREENS_FILE: &str = "mod_screens.txt";

/// The page's height in mod screen slot `id`, by [`MOD_SCREENS_FILE`]'s `text` (`None`: not in it, or not a height
/// a page is laid out at).
pub fn mod_page_height(text: &str, id: &str) -> Option<u32> {
    text.lines().find_map(|line| {
        let (slot, height) = line.trim().split_once(' ')?;
        let height: u32 = height.trim().parse().ok()?;
        (slot == id && (MOD_PAGE_HEIGHTS.0..=MOD_PAGE_HEIGHTS.1).contains(&height)).then_some(height)
    })
}

/// The heights a mod screen's page may be laid out at: from a wide screen's (8:3, as the Cascadia's) to a square's.
pub const MOD_PAGE_HEIGHTS: (u32, u32) = (480, 1280);

/// WestPlay's tablet's layout: a dashboard toy any truck can have (WestPlay shows on it in every truck), its
/// model showing the layout's texture itself.
pub const TABLET: &str = "tablet";

/// The tablet's layout's index in [`screen_layouts`] (layouts are added after it: not the last).
pub fn tablet_layout() -> usize {
    screen_layouts().iter().position(|layout| layout.id == TABLET).expect("screen_layouts.txt has the tablet")
}

/// The file in WestPlay's own folder, beside `westplay.scs`, of the vehicles WestPlay's tablet shows nothing in (owner
/// 2026-10-26: the tablet a hookup any vehicle's dashboard set takes, so blank where it mustn't show): their ids'
/// hashes ([`cityhash::city_hash64`]), each in hex on a line of its own. Written by setup with the mod, read by the
/// plugin as the truck changes.
pub const TABLET_APART_FILE: &str = "tablet_apart.txt";

/// The vehicle `id` (the SDK's, with or without `vehicle.`) among `marks`: its id's hash is, or one of its parts'
/// (each between dots).
pub fn vehicle_marked(id: &str, marks: &[u64]) -> bool {
    let id = id.strip_prefix("vehicle.").unwrap_or(id);
    std::iter::once(id).chain(id.split('.')).any(|part| marks.contains(&cityhash::city_hash64(part.as_bytes())))
}

/// [`TABLET_APART_FILE`]'s text for `marks`.
pub fn write_marks(marks: &[u64]) -> String {
    marks
        .iter()
        .map(|mark| {
            format!(
                "{mark:016x}
"
            )
        })
        .collect()
}

/// The marks in [`TABLET_APART_FILE`]'s `text`; a line that isn't one is passed over.
pub fn read_marks(text: &str) -> Vec<u64> {
    text.lines().filter_map(|line| u64::from_str_radix(line.trim(), 16).ok()).collect()
}

/// Index (in [`screen_layouts`]) of the layout whose screen texture has this size.
pub fn screen_layout_for_texture(width: u32, height: u32) -> Option<usize> {
    let index = height.checked_sub(SCREEN_HEIGHT)? as usize;
    (width == SCREEN_WIDTH && index < screen_layouts().len()).then_some(index)
}

/// The cab's mark: a fully transparent texture the mod adds to the dashboard scripts of every truck the tablet goes
/// in. The game draws a dashboard's script every frame the camera is in the cab, wherever the player looks, and
/// never from outside, as it draws the GPS screens' (whose WestPlay screen tells the camera in the cab): the tablet
/// is drawn with the cab's models, left out as the player looks away from it (owner 2026-10-25: the music muffled
/// as the head turned in the interior). Its size, no screen layout's texture's.
pub const CAB_MARK_WIDTH: u32 = SCREEN_WIDTH;
pub const CAB_MARK_HEIGHT: u32 = 1;

/// [`crate::PluginBlock::truck_supported`]: a screen of WestPlay's drawn in the player's truck.
pub const TRUCK_SUPPORTED: u32 = 1;
/// [`crate::PluginBlock::truck_supported`]: the truck's screen isn't WestPlay's (one other trucks share, WestPlay's only in
/// some), or its cab is drawn with the electrics on and no screen of WestPlay's layouts at all (a mod truck's own).
pub const TRUCK_UNSUPPORTED: u32 = 2;

/// The trucks WestPlay shows in on a layout that trucks it doesn't support share (SDK model ids, without the
/// `vehicle.` prefix). The stock GPS screen (`generic`, `ui/gps.sii`), which most trucks' interiors name, isn't one:
/// WestPlay's in every truck that has it (owner 2026-11-02: "every truck with a screen"), on the 7" Scania's part of it
/// until each truck's display is measured (the cab's Adjust Screen fits it meanwhile). The other layouts are their own
/// trucks' scripts.
const SHARED_LAYOUT_TRUCKS: &[(&str, &[&str])] = &[
    // The game's toy GPS (Cabin Accessories), WestPlay's on Oyuncuyusbis' Setra S 516 HD/2 and Shop Pisc Volvo FH23.
    ("setra-516", &["setra516hd", "pisc.fh23"]),
];

/// The trucks WestPlay shows in on the layout `id`, if it's one other trucks share ([`SHARED_LAYOUT_TRUCKS`]); none
/// otherwise (a layout of its own trucks' scripts).
pub fn layout_trucks(id: &str) -> &'static [&'static str] {
    SHARED_LAYOUT_TRUCKS.iter().find(|(layout, _)| *layout == id).map_or(&[], |(_, trucks)| *trucks)
}

/// Whether WestPlay shows on the layout at `index` (in [`screen_layouts`]) in the truck `truck_id` (the SDK's
/// id, with or without its `vehicle.` prefix): every other truck keeps the game's own screen.
pub fn screen_supported(index: usize, truck_id: &str) -> bool {
    let Some(layout) = screen_layouts().get(index) else { return false };
    let model = truck_id.strip_prefix("vehicle.").unwrap_or(truck_id);
    SHARED_LAYOUT_TRUCKS.iter().find(|(id, _)| *id == layout.id).is_none_or(|(_, trucks)| trucks.contains(&model))
}

fn parse_screen_layouts(text: &'static str) -> Vec<ScreenLayout> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            let mut fields = line.split_whitespace();
            let id = fields.next().unwrap_or_default();
            let gps_scripts: Vec<&'static str> = fields.collect();
            // Only the tablet and the mod screens' slots are drawn by no script of their own: any other line without
            // one is a mistake.
            assert!(
                !gps_scripts.is_empty() || id == TABLET || is_mod_slot(id),
                "screen_layouts.txt: expected `id gps-script...`, got {line:?}"
            );
            // Read once, for the program's life.
            ScreenLayout { id, gps_scripts: Box::leak(gps_scripts.into_boxed_slice()) }
        })
        .collect()
}

/// Keyed-mutex key of the shared frame texture (the same for both sides: the mutex is a plain lock).
pub const FRAME_KEY: u64 = 0;

/// Name of the shared frame texture. The generation changes whenever the app recreates the texture.
pub fn frame_texture_name(generation: u32) -> String {
    format!("Local\\WestPlay.Frame.v8.{generation}")
}

/// The phone in the game (owner 2026-11-01: "a phone that shows up in the game at a key"): its page's size, the
/// size of its own shared frame, which the plugin draws over the game's picture while it's out.
pub const PHONE_WIDTH: u32 = 340;
pub const PHONE_HEIGHT: u32 = 720;

/// Vertical iPad (portrait iPadOS) mode for the in-game handheld overlay (owner 2026-11-24).
pub const IPAD_WIDTH: u32 = 560;
pub const IPAD_HEIGHT: u32 = 760;

/// Active dimensions of the in-game handheld overlay (iPhone or vertical iPad), falling back to iPhone when unset.
pub fn phone_size(host: &HostBlock) -> (u32, u32) {
    let w = host.phone_width.load(Ordering::Acquire);
    let h = host.phone_height.load(Ordering::Acquire);
    if (w, h) == (IPAD_WIDTH, IPAD_HEIGHT) {
        (IPAD_WIDTH, IPAD_HEIGHT)
    } else {
        (PHONE_WIDTH, PHONE_HEIGHT)
    }
}

/// `HostBlock::phone_shown` while the phone is put away but its top shows for a notification (owner 2026-11-11:
/// as GTA RP's phones). A plugin from before it draws the phone whole meanwhile.
pub const PHONE_PEEKS: u32 = 2;

/// `HostBlock::phone_shown` while the phone's frame holds a paper to sign instead of the phone (owner 2026-11-11:
/// the cargo's nota fiscal): drawn large in the middle of the screen, and it has the mouse without the screen's key
/// being held.
pub const PHONE_PAPER: u32 = 3;
/// Standalone Backpack overlay floating on the right side (on foot): drawn like the phone's right-side slot with
/// mouse control, but does NOT trigger the character's phone-holding animation (owner 2026-12-08).
pub const PHONE_BACKPACK_RIGHT: u32 = 4;

/// The cargo's papers (`PluginBlock::note_wanted`, `HostBlock::note_done`): the nota fiscal signed and collected
/// before the trailer is coupled (or the cargo loaded), and the recipient's signature before it's delivered.
pub const NOTE_PICKUP: u32 = 1;
pub const NOTE_DELIVERY: u32 = 2;
/// Not papers: the coupling's steps done by hand (owner 2026-11-19: "a drawing of the fifth wheel, the mouse on its
/// lock: pull it to uncouple, push it to couple; and the trailer's legs, cranked down and up as in real life").
/// Shown as the papers are, and answered as one: the same kind done, [`NOTE_LEFT`] put down.
pub const NOTE_LOCK_PULL: u32 = 3;
pub const NOTE_LOCK_PUSH: u32 = 4;
pub const NOTE_LEGS_UP: u32 = 5;
pub const NOTE_LEGS_DOWN: u32 = 6;
/// Police / Weigh Station inspection (`inspection.rs`): officer asks for CNH, CRV, DANFE, and checks weight.
pub const NOTE_INSPECTION: u32 = 7;
/// The fuel station's convenience store (`shop.rs`, owner 2026-12-28): not a paper either, only ever put down.
pub const NOTE_SHOP: u32 = 8;
/// A night at the hotel, paid at its desk (`hotel.rs`, owner 2026-12-31).
pub const NOTE_HOTEL: u32 = 9;
/// `HostBlock::note_done`: the paper was put down without being collected.
pub const NOTE_LEFT: u32 = 0xff;
/// `HostBlock::note_done`: not done yet, the trailer's crank turned so far (thousandths of the way, added to this).
pub const NOTE_TURNED: u32 = 0x4000_0000;

/// Name of the phone's shared frame texture ([`PHONE_WIDTH`] x [`PHONE_HEIGHT`]), as [`frame_texture_name`].
pub fn phone_texture_name(generation: u32) -> String {
    format!("Local\\WestPlay.Phone.v1.{generation}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_a_vehicle_by_its_ids_hash_or_a_parts() {
        let marks =
            read_marks(&write_marks(&[cityhash::city_hash64(b"truckx"), cityhash::city_hash64(b"brand.model")]));
        assert_eq!(marks.len(), 2);
        assert!(vehicle_marked("vehicle.truckx", &marks) && vehicle_marked("mod.truckx", &marks));
        assert!(vehicle_marked("brand.model", &marks) && !vehicle_marked("brand.other", &marks));
        assert!(
            read_marks(
                "not one

"
            )
            .is_empty()
        );
    }

    #[test]
    fn the_7_inch_screens_page_takes_its_displays_shape() {
        let index = |id: &str| screen_layouts().iter().position(|layout| layout.id == id).unwrap();
        // 1280 x 793: 1.614, the 7" Scania display's 1.615; generic covers the full canvas at 1280 x 800.
        assert_eq!(page_height(index("scania-7")), 793);
        assert_eq!(page_height(index("generic")), 800);
        // The coaches' displays, each its shape.
        for (layout, height) in [
            ("travego-16", 757),
            ("travego-16-23", 757),
            ("setra-516", 777),
            ("setra-531", 761),
            ("man-lions-coach", 778),
            // ATS's own screens.
            ("freightliner-cascadia", 480),
            ("westernstar-57x", 480),
            ("volvo-vnl-2018", 768),
            ("westernstar-5700xe", 750),
            ("kenworth-t680-2022", SCREEN_HEIGHT),
            ("ford-cars", 800),
            ("man-tgx-2020", 480),
        ] {
            assert_eq!(page_height(index(layout)), height, "{layout}");
        }
        assert_eq!(page_height(index("daf-2021")), SCREEN_HEIGHT);
        assert_eq!(page_height(screen_layouts().len()), SCREEN_HEIGHT);
    }

    #[test]
    fn screen_layouts_are_well_formed() {
        let layouts = screen_layouts();
        assert_eq!(layouts[0].id, "generic", "the generic layout must keep the exact frame size");
        for (index, layout) in layouts.iter().enumerate() {
            assert!(layout.gps_scripts.iter().all(|script| script.ends_with(".sii")), "{layout:?}");
            assert!(layouts[..index].iter().all(|other| other.id != layout.id), "duplicate id {}", layout.id);
        }
    }

    #[test]
    fn screen_layouts_are_recognised_by_texture_size() {
        for index in 0..screen_layouts().len() {
            assert_eq!(screen_layout_for_texture(SCREEN_WIDTH, ScreenLayout::texture_height(index)), Some(index));
        }
        let past_last = ScreenLayout::texture_height(screen_layouts().len());
        assert_eq!(screen_layout_for_texture(SCREEN_WIDTH, past_last), None);
        assert_eq!(screen_layout_for_texture(SCREEN_WIDTH, SCREEN_HEIGHT - 1), None);
        assert_eq!(screen_layout_for_texture(SCREEN_WIDTH + 1, SCREEN_HEIGHT), None);
    }

    #[test]
    fn mod_screens_have_slots_their_heights_told_by_setups_file() {
        let slots: Vec<&str> = screen_layouts().iter().map(|layout| layout.id).filter(|id| is_mod_slot(id)).collect();
        assert_eq!(slots.len(), 48);
        assert!(screen_layouts().iter().filter(|layout| is_mod_slot(layout.id)).all(|l| l.gps_scripts.is_empty()));
        assert!(!is_mod_slot("mod-") && !is_mod_slot("mod-x") && !is_mod_slot("generic"));
        let file = "mod-1 793\nmod-2 2000\nmod-12 480\n";
        assert_eq!(mod_page_height(file, "mod-1"), Some(793));
        // Not a height a page is laid out at.
        assert_eq!(mod_page_height(file, "mod-2"), None);
        assert_eq!(mod_page_height(file, "mod-12"), Some(480));
        assert_eq!(mod_page_height(file, "mod-3"), None);
    }

    #[test]
    fn the_stock_screen_is_westplays_in_every_truck_that_has_it() {
        let layout = |id: &str| screen_layouts().iter().position(|layout| layout.id == id).unwrap();
        let generic = layout("generic");
        for truck in [
            "vehicle.scania.s_2016",
            "scania.r_2016",
            "vehicle.volvo.fh16",
            "vehicle.mercedes.actros2014",
            "vehicle.volvo.fh16_2012",
            "vehicle.kenworth.w900",
        ] {
            assert!(screen_supported(generic, truck), "{truck}");
        }
        // A truck's own layout is its own.
        assert!(screen_supported(layout("daf-2021"), "vehicle.daf.2021"));
        assert!(screen_supported(layout("iveco-sway"), "vehicle.iveco.sway"));
        assert!(!screen_supported(screen_layouts().len(), "vehicle.scania.s_2016"));
    }

    #[test]
    fn the_tablet_is_westplays_in_every_truck() {
        let tablet = tablet_layout();
        // Where it was first put (its texture 1280 x 727, the size the plugin knows it by); layouts added since
        // come after it, so it and those before it keep their textures' sizes.
        assert_eq!(tablet, 7);
        assert_eq!(screen_layouts()[tablet].id, TABLET);
        assert!(screen_layouts()[tablet].gps_scripts.is_empty());
        for truck in ["vehicle.mercedes.actros2014", "vehicle.volvo.fh16_2012", "scania.s_2016", "vehicle.daf.2021"] {
            assert!(screen_supported(tablet, truck), "{truck}");
        }
        // Laid out in its glass's shape (the iPad's).
        assert_eq!(page_height(tablet), 898);
    }

    #[test]
    fn the_games_toy_gps_is_westplays_only_on_the_setra_516s_tablet() {
        let setra = screen_layouts().iter().position(|layout| layout.id == "setra-516").unwrap();
        assert_eq!(screen_layouts()[setra].gps_scripts, ["ui/dashboard/gps.dlc_toys.sii"]);
        assert!(screen_supported(setra, "vehicle.setra516hd"));
        // Also the Shop Pisc Volvo FH23, which uses the same toy GPS tablet.
        assert!(screen_supported(setra, "vehicle.pisc.fh23"));
        // Any other truck with the toy GPS keeps the game's own.
        for truck in ["vehicle.daf.2021", "vehicle.scania.s_2016", "vehicle.setradt531"] {
            assert!(!screen_supported(setra, truck), "{truck}");
        }
        assert_eq!(layout_trucks("setra-516"), ["setra516hd", "pisc.fh23"]);
        assert!(layout_trucks("daf-2021").is_empty());
        // Laid out at the tablet's 1.648:1.
        assert_eq!(page_height(setra), 777);
    }
}
