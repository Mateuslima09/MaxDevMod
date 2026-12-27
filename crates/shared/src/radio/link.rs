//! The radio as the plugin has it now, for the app to send and play its voices; and when the app plays one, for the
//! radio's meter. A little shared memory of its own (the [`crate::Bridge`]'s layout stays as it is).

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
use windows::Win32::System::Memory::{CreateFileMappingW, FILE_MAP_ALL_ACCESS, MapViewOfFile, PAGE_READWRITE};
use windows::core::HSTRING;

/// The radio now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Radio {
    /// On, with the truck's electrics on.
    pub on: bool,
    /// Its talk key held.
    pub talking: bool,
    pub channel: u8,
    /// 0 AM, 1 FM, 2 USB, 3 LSB.
    pub mode: u8,
    /// 0 none, else [`super::beeps::BEEPS`] from 1.
    pub beep: u8,
    /// 0..10 (0 too when muted).
    pub volume: u8,
    /// How strong the band's noise is, 0..10 (`voice::hiss_amount`).
    pub hiss: u8,
    /// The player is speaking on the game's own radio (its key held): nothing of theirs goes by the app meanwhile.
    pub game: bool,
}

impl Radio {
    fn pack(self) -> u32 {
        u32::from(self.on)
            | u32::from(self.talking) << 1
            | u32::from(self.mode & 3) << 2
            | u32::from(self.beep & 15) << 4
            | u32::from(self.volume & 15) << 8
            | u32::from(self.channel) << 16
            | u32::from(self.hiss & 15) << 24
            | u32::from(self.game) << 28
    }

    fn unpack(v: u32) -> Self {
        Self {
            on: v & 1 != 0,
            talking: v & 2 != 0,
            mode: (v >> 2 & 3) as u8,
            beep: (v >> 4 & 15) as u8,
            volume: (v >> 8 & 15) as u8,
            channel: (v >> 16) as u8,
            hiss: (v >> 24 & 15) as u8,
            game: v >> 28 & 1 != 0,
        }
    }

    /// Whether it hears what's said on `channel`: on, tuned there, and not sending itself.
    pub fn hears(&self, channel: u8) -> bool {
        self.on && !self.talking && self.channel == channel
    }
}

/// What's in the memory: zeroed when new.
#[repr(C)]
#[derive(Default)]
pub struct Link {
    radio: AtomicU32,
    /// Grows with each of the plugin's frames: stopped, the game's gone.
    beat: AtomicU32,
    /// Grows with each piece of a voice the app plays.
    heard: AtomicU32,
}

impl Link {
    /// This PC's, kept for the program's life; `None`: Windows gave no memory.
    pub fn get() -> Option<&'static Link> {
        static LINK: OnceLock<Option<&'static Link>> = OnceLock::new();
        *LINK.get_or_init(|| Self::open("Local\\MaxDevMod.RadioPx.v1"))
    }

    fn open(name: &str) -> Option<&'static Link> {
        let size = size_of::<Link>();
        // SAFETY: a mapping of a `Link`'s size, zeroed when new (a valid `Link`: atomics), never unmapped.
        unsafe {
            let handle =
                CreateFileMappingW(INVALID_HANDLE_VALUE, None, PAGE_READWRITE, 0, size as u32, &HSTRING::from(name)).ok()?;
            let view = MapViewOfFile(handle, FILE_MAP_ALL_ACCESS, 0, 0, size);
            if view.Value.is_null() {
                let _ = CloseHandle(handle);
                return None;
            }
            Some(&*(view.Value as *const Link))
        }
    }

    /// The plugin, each frame.
    pub fn tell(&self, radio: Radio) {
        self.radio.store(radio.pack(), Ordering::Release);
        self.beat.fetch_add(1, Ordering::Release);
    }

    /// The app: a piece of a voice came to be played.
    pub fn note_heard(&self) {
        self.heard.fetch_add(1, Ordering::Release);
    }

    /// The plugin: how many came so far.
    pub fn heard(&self) -> u32 {
        self.heard.load(Ordering::Acquire)
    }
}

/// The app's look at the radio: off once the game no longer says anything.
#[derive(Debug, Default)]
pub struct Watch {
    beat: u32,
    since: Option<Instant>,
}

/// The game said nothing for this long: gone (or loading: its radio is quiet meanwhile).
const GONE: Duration = Duration::from_millis(1500);

impl Watch {
    pub fn radio(&mut self, link: &Link) -> Radio {
        let beat = link.beat.load(Ordering::Acquire);
        if beat != self.beat {
            (self.beat, self.since) = (beat, Some(Instant::now()));
        }
        if self.since.is_none_or(|at| at.elapsed() > GONE) {
            return Radio::default();
        }
        Radio::unpack(link.radio.load(Ordering::Acquire))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_radio_goes_across_whole_and_is_off_without_the_game() {
        let name = format!("Local\\MaxDevMod.Test.RadioPx.{}", std::process::id());
        let (plugin, app) = (Link::open(&name).unwrap(), Link::open(&name).unwrap());
        let mut watch = Watch::default();
        assert_eq!(watch.radio(app), Radio::default(), "no game yet");
        let radio = Radio { on: true, talking: true, channel: 40, mode: 3, beep: 12, volume: 10, hiss: 9, game: true };
        plugin.tell(radio);
        assert_eq!(watch.radio(app), radio);
        app.note_heard();
        assert_eq!(plugin.heard(), 1);
        watch.since = Some(Instant::now().checked_sub(GONE * 2).unwrap());
        assert_eq!(watch.radio(app), Radio::default(), "the game's gone");
    }

    #[test]
    fn only_the_same_channel_is_heard_and_not_while_sending() {
        let radio = Radio { on: true, channel: 19, ..Default::default() };
        assert!(radio.hears(19) && !radio.hears(20));
        assert!(!Radio { talking: true, ..radio }.hears(19) && !Radio { on: false, ..radio }.hears(19));
    }
}
