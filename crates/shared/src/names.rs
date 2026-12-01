//! The names MaxDevMod goes by on the player's PC, in one place: its folder in Documents, its game plugin and its
//! mods. Until the Etapa 7 of `docs/launcher/MIGRACAO.md` they were WestPlay's (the fork's); the old names stay
//! here too, to find and take out what an older install left.

/// MaxDevMod's folder in Documents: logs, the screens' mods, the Mapa Vivo, "open with the game", the fleet's and
/// the job market's files.
pub const DOCUMENTS_FOLDER: &str = "MaxDevMod";
/// The same, as WestPlay (and MaxDevMod up to 2.5) named it.
pub const OLD_DOCUMENTS_FOLDER: &str = "WestPlay";

/// The game plugin's file, in the game's `bin/win_x64/plugins`.
pub const PLUGIN_FILE: &str = "maxdevmod.dll";
/// The same, as WestPlay named it: taken out of the game when MaxDevMod's is put in (two would fight over the
/// screens).
pub const OLD_PLUGIN_FILE: &str = "westplay.dll";

/// The screens' mod, which the plugin mounts itself.
pub const MOD_FILE: &str = "maxdevmod.scs";
/// The same, as WestPlay named it (also what WestPlay up to 1.2 put in the game's own `mod` folder).
pub const OLD_MOD_FILE: &str = "westplay.scs";
/// The low suspension's mod, beside the screens'.
pub const SUSPENSION_FILE: &str = "maxdevmod_suspensao.scs";
/// The custom headlights' mod, beside the screens'.
pub const HEADLIGHTS_FILE: &str = "maxdevmod_farois.scs";

/// Old file names in MaxDevMod's Documents folder and their new ones: what moving `Documents\WestPlay` to
/// `Documents\MaxDevMod` renames (each game's folder in it too).
pub const RENAMED_FILES: &[(&str, &str)] = &[
    (OLD_MOD_FILE, MOD_FILE),
    ("westplay_suspensao.scs", SUSPENSION_FILE),
    ("westplay_suspensao.txt", "maxdevmod_suspensao.txt"),
    ("westplay_farois.scs", HEADLIGHTS_FILE),
    ("westplay_farois.txt", "maxdevmod_farois.txt"),
];
