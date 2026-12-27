//! The radio as it's set: its channel, knobs and buttons, where it is in each truck, and the file that keeps it
//! (`radio-px.txt`, read by the phone's app through the host too). The app's presses come in `radio-px-app.txt`, a
//! line each (`number action value`), taken once.

use std::collections::BTreeMap;

/// The 40 channels, in kHz (the CB band's own: 23 to 25 out of order, as they are).
const CHANNELS: [u32; 40] = [
    26965, 26975, 26985, 27005, 27015, 27025, 27035, 27055, 27065, 27075, 27085, 27105, 27115, 27125, 27135, 27155, 27165,
    27175, 27185, 27205, 27215, 27225, 27255, 27235, 27245, 27265, 27275, 27285, 27295, 27305, 27315, 27325, 27335, 27345,
    27355, 27365, 27375, 27385, 27395, 27405,
];
pub const MODES: [&str; 4] = ["AM", "FM", "USB", "LSB"];
/// The knobs' most, and the brightness's.
pub const KNOB_MOST: u8 = 10;
pub const BRIGHT_MOST: u8 = 4;
/// The squelch from this up shuts the noise out (no one's on the channel yet).
pub const QUIET_FROM: u8 = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Control {
    Beep,
    Mode,
    Mute,
    Scan,
    Up,
    Down,
    Bright,
    Nine,
    Channel,
    Volume,
    Squelch,
}

/// Each control's part in the model, its middle (cm; right, up) and its half size (a knob's twice the same).
pub const CONTROLS: [(Control, &str, [f32; 2], [f32; 2]); 11] = [
    (Control::Beep, "bip", [-5.05, 1.1], [0.85, 0.38]),
    (Control::Mode, "modo", [-5.05, 0.3], [0.85, 0.38]),
    (Control::Mute, "mudo", [-5.05, -0.5], [0.85, 0.38]),
    (Control::Scan, "f", [-5.05, -1.3], [0.85, 0.38]),
    (Control::Up, "chmais", [4.5, 1.1], [0.85, 0.38]),
    (Control::Down, "chmenos", [4.5, 0.3], [0.85, 0.38]),
    (Control::Bright, "brilho", [4.5, -0.5], [0.85, 0.38]),
    (Control::Nine, "nove", [4.5, -1.3], [0.85, 0.38]),
    (Control::Channel, "canal", [7.15, 1.15], [0.8, 0.8]),
    (Control::Volume, "volume", [7.15, -1.3], [1.05, 1.05]),
    (Control::Squelch, "sql", [-7.25, 1.2], [0.75, 0.75]),
];

impl Control {
    pub fn is_knob(self) -> bool {
        matches!(self, Control::Channel | Control::Volume | Control::Squelch)
    }
}

/// The control at a point of the front (cm).
pub fn control_at(at: [f32; 2], knobs: bool) -> Option<Control> {
    CONTROLS
        .iter()
        .find(|(control, _, middle, half)| {
            let d = [(at[0] - middle[0]).abs(), (at[1] - middle[1]).abs()];
            control.is_knob() == knobs
                && if knobs { d[0].hypot(d[1]) <= half[0] } else { d[0] <= half[0] && d[1] <= half[1] }
        })
        .map(|c| c.0)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Radio {
    pub channel: u8,
    /// The channel to go back to after 9 and 19.
    pub before: u8,
    pub mode: u8,
    /// 0 none, else `beeps::BEEPS` from 1.
    pub beep: u8,
    pub volume: u8,
    pub squelch: u8,
    /// How strong the band's noise is (0..10; only in the app).
    pub hiss: u8,
    pub bright: u8,
    pub mute: bool,
    pub scan: bool,
}

impl Default for Radio {
    fn default() -> Self {
        Self { channel: 19, before: 19, mode: 0, beep: 1, volume: 6, squelch: 4, hiss: 5, bright: 3, mute: false, scan: false }
    }
}

impl Radio {
    pub fn khz(&self) -> u32 {
        CHANNELS[usize::from(self.channel.clamp(1, 40)) - 1]
    }

    pub fn step_channel(&mut self, by: i32) {
        self.channel = ((i32::from(self.channel) - 1 + by).rem_euclid(40) + 1) as u8;
    }

    /// Whether the noise is heard (the squelch open, nothing muted).
    pub fn hissing(&self) -> bool {
        self.squelch < QUIET_FROM && self.hiss > 0 && !self.mute && self.volume > 0
    }

    pub fn press(&mut self, control: Control) {
        let scanned = std::mem::replace(&mut self.scan, false);
        match control {
            Control::Beep => self.beep = (self.beep + 1) % (westplay_shared::radio::beeps::BEEPS.len() as u8 + 1),
            Control::Mode => self.mode = (self.mode + 1) % MODES.len() as u8,
            Control::Mute => self.mute = !self.mute,
            Control::Scan => self.scan = !scanned,
            Control::Up | Control::Channel => self.step_channel(1),
            Control::Down => self.step_channel(-1),
            Control::Bright => self.bright = self.bright % BRIGHT_MOST + 1,
            Control::Nine => match self.channel {
                9 => self.channel = 19,
                19 if self.before != 19 && self.before != 9 => self.channel = self.before,
                now => {
                    if now != 19 {
                        self.before = now;
                    }
                    self.channel = 9;
                }
            },
            Control::Volume | Control::Squelch => self.turn(control, 1),
        }
    }

    pub fn turn(&mut self, control: Control, by: i32) {
        let knob = |now: u8| (i32::from(now) + by).clamp(0, i32::from(KNOB_MOST)) as u8;
        match control {
            Control::Volume => self.volume = knob(self.volume),
            Control::Squelch => self.squelch = knob(self.squelch),
            _ => {
                self.scan = false;
                self.step_channel(by);
            }
        }
    }
}

/// Where it is from the driver's head: right, up, back (metres); turned, tilted up, leaned (degrees); size (percent).
pub type Pose = [f32; 7];
pub const POSE: Pose = [0.36, -0.36, -0.58, -24.0, 14.0, 0.0, 100.0];

pub fn kept_within(p: Pose) -> Pose {
    let round = |v: f32, to: f32| (v * to).round() / to;
    let turn = |v: f32| round((v + 180.0).rem_euclid(360.0) - 180.0, 10.0);
    [
        round(p[0].clamp(-2.0, 2.0), 1000.0),
        round(p[1].clamp(-1.5, 1.0), 1000.0),
        round(p[2].clamp(-2.0, 1.5), 1000.0),
        turn(p[3]),
        round(p[4].clamp(-90.0, 90.0), 10.0),
        turn(p[5]),
        p[6].clamp(50.0, 160.0).round(),
    ]
}

#[derive(Clone, PartialEq, Debug)]
pub struct Kept {
    pub on: bool,
    pub hud: bool,
    /// The mouse can't move it.
    pub locked: bool,
    /// Where the microphone rests: on the radio, or hung on its right or left side.
    pub rest: u8,
    pub key_talk: i32,
    pub key_use: i32,
    /// The microphone comes with the game's own talk key, which the game gets too (owner 2026-12-24: pretending to use
    /// the radio while speaking in a convoy); that key as last read (0: none found), only told to the app.
    pub game_radio: bool,
    pub key_game: i32,
    pub radio: Radio,
    pub by_truck: BTreeMap<String, Pose>,
}

impl Default for Kept {
    fn default() -> Self {
        Self {
            on: false,
            hud: true,
            locked: false,
            rest: 0,
            key_talk: 0x2D,
            key_use: 0x24,
            game_radio: false,
            key_game: 0,
            radio: Radio::default(),
            by_truck: BTreeMap::new(),
        }
    }
}

impl Kept {
    pub fn pose(&self, truck: &str) -> Pose {
        self.by_truck.get(truck).copied().unwrap_or(POSE)
    }

    /// The key that brings the microphone.
    pub fn talk_key(&self) -> u32 {
        (if self.game_radio && self.key_game != 0 { self.key_game } else { self.key_talk }) as u32
    }

    pub fn read(text: &str) -> Self {
        let mut k = Self::default();
        for line in text.lines() {
            let Some((name, value)) = line.split_once('=') else { continue };
            let (name, value) = (name.trim(), value.trim());
            if let Some(truck) = name.strip_prefix("truck:") {
                let n: Vec<f32> = value.split(' ').filter_map(|w| w.parse().ok()).filter(|n: &f32| n.is_finite()).collect();
                if let Ok(pose) = Pose::try_from(n) {
                    k.by_truck.insert(truck.to_string(), kept_within(pose));
                }
                continue;
            }
            let Ok(n) = value.parse::<i32>() else { continue };
            let small = |least: i32, most: i32| n.clamp(least, most) as u8;
            let r = &mut k.radio;
            match name {
                "ligado" => k.on = n != 0,
                "hud" => k.hud = n != 0,
                "travado" => k.locked = n != 0,
                "descanso" => k.rest = small(0, 2),
                "tecla_falar" if (1..=0xFE).contains(&n) => k.key_talk = n,
                "tecla_mexer" if (1..=0xFE).contains(&n) => k.key_use = n,
                "radio_jogo" => k.game_radio = n != 0,
                "canal" => r.channel = small(1, 40),
                "canal_antes" => r.before = small(1, 40),
                "modo" => r.mode = small(0, 3),
                "bipe" => r.beep = small(0, westplay_shared::radio::beeps::BEEPS.len() as i32),
                "volume" => r.volume = small(0, 10),
                "squelch" => r.squelch = small(0, 10),
                "chiado" => r.hiss = small(0, 10),
                "brilho" => r.bright = small(1, 4),
                "mudo" => r.mute = n != 0,
                _ => {}
            }
        }
        k
    }

    /// The file: what's kept, and for the app's page the truck's pose now and the key being chosen.
    pub fn write(&self, truck: &str, listening: u8) -> String {
        let r = &self.radio;
        let pose = |p: Pose| p.map(|n| n.to_string()).join(" ");
        let mut text = format!(
            "ligado={}\nhud={}\ntravado={}\ndescanso={}\ntecla_falar={}\ntecla_mexer={}\ncanal={}\ncanal_antes={}\nkhz={}\nmodo={}\nbipe={}\nvolume={}\nsquelch={}\nchiado={}\nbrilho={}\nmudo={}\nvarrendo={}\nradio_jogo={}\ntecla_jogo={}\nouvindo={listening}\nlugar={}\n",
            u8::from(self.on),
            u8::from(self.hud),
            u8::from(self.locked),
            self.rest,
            self.key_talk,
            self.key_use,
            r.channel,
            r.before,
            r.khz(),
            r.mode,
            r.beep,
            r.volume,
            r.squelch,
            r.hiss,
            r.bright,
            u8::from(r.mute),
            u8::from(r.scan),
            u8::from(self.game_radio),
            self.key_game,
            pose(self.pose(truck)),
        );
        for (truck, p) in &self.by_truck {
            text.push_str(&format!("truck:{truck}={}\n", pose(*p)));
        }
        text
    }
}

/// What a press on the app asks beyond the settings.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Asked {
    /// The beep now chosen heard.
    pub hear: bool,
    /// A key to be chosen: 1 talking, 2 the mouse, 0 no longer.
    pub listen: Option<u8>,
}

/// A press on the app, done.
pub fn apply(kept: &mut Kept, truck: &str, action: &str, value: f32) -> Asked {
    let mut asked = Asked::default();
    let mut p = kept.pose(truck);
    let before = p;
    let small = |least: f32, most: f32| value.clamp(least, most) as u8;
    match action {
        "ligar" => kept.on = value != 0.0,
        "hud" => kept.hud = value != 0.0,
        "radio_jogo" => kept.game_radio = value != 0.0,
        "travar" => kept.locked = value != 0.0,
        "descanso" => kept.rest = small(0.0, 2.0),
        "bipe" => {
            kept.radio.beep = small(0.0, westplay_shared::radio::beeps::BEEPS.len() as f32);
            asked.hear = true;
        }
        "canal" => {
            kept.radio.scan = false;
            kept.radio.channel = small(1.0, 40.0);
        }
        "modo" => kept.radio.mode = small(0.0, 3.0),
        "volume" => kept.radio.volume = small(0.0, 10.0),
        "squelch" => kept.radio.squelch = small(0.0, 10.0),
        "chiado" => kept.radio.hiss = small(0.0, 10.0),
        "brilho" => kept.radio.bright = small(1.0, 4.0),
        "mudo" => kept.radio.mute = value != 0.0,
        "ouvir" => asked.listen = Some(small(0.0, 2.0)),
        "lado" => p[0] += value,
        "altura" => p[1] += value,
        "fundo" => p[2] += value,
        "girar" => p[3] += value,
        "inclinar" => p[4] += value,
        "tombar" => p[5] += value,
        "tamanho" => p[6] += value,
        "lugar_padrao" => {
            kept.by_truck.remove(truck);
        }
        _ => {}
    }
    if p != before {
        kept.by_truck.insert(truck.to_string(), kept_within(p));
    }
    asked
}

/// The app's lines after number `seen`: the presses, and the last number.
pub fn new_presses(text: &str, seen: u64) -> (Vec<(String, f32)>, u64) {
    let mut last = seen;
    let mut presses = Vec::new();
    for line in text.lines() {
        let mut words = line.split(' ');
        let (Some(n), Some(action)) = (words.next().and_then(|w| w.parse::<u64>().ok()), words.next()) else { continue };
        let value = words.next().and_then(|w| w.parse::<f32>().ok()).filter(|v| v.is_finite()).unwrap_or(0.0);
        if n > last {
            last = n;
            presses.push((action.to_string(), value));
        }
    }
    (presses, last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_kept_comes_back() {
        let mut k = Kept { on: true, rest: 2, key_talk: 0x56, ..Default::default() };
        k.radio.channel = 7;
        k.radio.mute = true;
        apply(&mut k, "", "chiado", 8.0);
        assert_eq!(k.radio.hiss, 8);
        apply(&mut k, "scania.s 2016", "lado", 0.02);
        assert_eq!(k.pose("scania.s 2016")[0], 0.38);
        assert_eq!(Kept::read(&k.write("scania.s 2016", 0)), k);
        apply(&mut k, "scania.s 2016", "lugar_padrao", 0.0);
        assert_eq!(k.pose("scania.s 2016"), POSE);
    }

    #[test]
    fn the_microphone_comes_with_the_games_key_when_asked() {
        let mut k = Kept { key_game: 0x58, ..Default::default() };
        assert_eq!(k.talk_key(), 0x2D);
        apply(&mut k, "", "radio_jogo", 1.0);
        assert_eq!(k.talk_key(), 0x58);
        assert!(Kept::read(&k.write("", 0)).game_radio);
        k.key_game = 0;
        assert_eq!(k.talk_key(), 0x2D, "none found in the game: the radio's own");
    }

    #[test]
    fn the_buttons_do_what_they_say() {
        let mut r = Radio::default();
        assert_eq!(r.khz(), 27185);
        r.channel = 40;
        r.press(Control::Up);
        assert_eq!((r.channel, r.khz()), (1, 26965));
        r.press(Control::Down);
        assert_eq!((r.channel, r.khz()), (40, 27405));
        // 9, 19, and back where it was.
        for want in [9, 19, 40] {
            r.press(Control::Nine);
            assert_eq!(r.channel, want);
        }
        r.press(Control::Scan);
        assert!(r.scan);
        r.press(Control::Scan);
        assert!(!r.scan);
        for _ in 0..12 {
            r.press(Control::Beep);
        }
        assert_eq!(r.beep, 0, "none, after the twelfth");
        r.turn(Control::Volume, 50);
        assert_eq!(r.volume, 10);
        r.turn(Control::Squelch, -50);
        assert!(r.hissing());
        r.press(Control::Mute);
        assert!(!r.hissing());
    }

    #[test]
    fn each_control_is_found_under_the_mouse() {
        for (control, _, middle, _) in CONTROLS {
            assert_eq!(control_at(middle, control.is_knob()), Some(control));
        }
        assert_eq!(control_at([0.0, 0.0], false), None);
    }

    #[test]
    fn the_apps_presses_are_taken_once() {
        let text = "5 lado 0.02\n6 bipe 3\nlixo\n";
        let (presses, last) = new_presses(text, 5);
        assert_eq!((presses, last), (vec![("bipe".to_string(), 3.0)], 6));
        assert!(new_presses(text, 6).0.is_empty());
    }
}
