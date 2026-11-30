//! Live automatic headlight controller + courtesy double-flash (`Sinal 2x`) for the Faróis app.
//!
//! - **Auto-Farol (Twilight + Rain)**: switches Low Beam on automatically at dusk/night (`18:30..06:00`)
//!   or during rain (`Sky::Rain` / wet roads `>= 15%`), and switches back off (or to DRL) in clear daylight.
//!   Respects manual player light changes for 60 seconds.
//! - **Highway DRL (`Off` | `Parking` | `LowBeam`)**: automatically activates Parking Lights or Low Beam
//!   when the engine is running and moving (above 5 km/h for Parking, above 45 km/h for Low Beam).
//! - **Double-Flash (`Sinal 2x`)**: fires two crisp 160 ms `lighthorn` pulses separated by 140 ms.

use std::time::{Duration, Instant};

use westplay_shared::{Telemetry, truck_command_bit};

use crate::settings::DrlMode;
use crate::weather::{Sky, Weather};

const PULSE: Duration = Duration::from_millis(120);
const COOLDOWN: Duration = Duration::from_millis(1500);
const MANUAL_PAUSE: Duration = Duration::from_secs(60);

const FLASH_ON: Duration = Duration::from_millis(160);
const FLASH_GAP: Duration = Duration::from_millis(140);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Desired {
    Off,
    Parking,
    LowBeam,
}

#[derive(Default)]
pub struct AutoLights {
    /// Active command pulse (`(bit, until)`).
    pressing: Option<(u64, Instant)>,
    /// Cooldown before sending another automatic light switch command.
    next_allowed: Option<Instant>,
    /// Player manually pressed a light switch in the app: pause automatic control briefly.
    manual_until: Option<Instant>,
    /// Start instant of an active 2x high-beam courtesy flash sequence.
    double_flash_start: Option<Instant>,
}

impl AutoLights {
    /// Triggers a crisp 2x high-beam courtesy flash (`lighthorn`).
    pub fn trigger_double_flash(&mut self, now: Instant) {
        self.double_flash_start = Some(now);
    }

    /// Pauses automatic light switching briefly after a manual light switch from the phone.
    pub fn note_manual(&mut self, now: Instant) {
        self.manual_until = Some(now + MANUAL_PAUSE);
    }

    /// Returns the `truck_commands` bitmask to hold on this host tick.
    pub fn tick(
        &mut self,
        auto_lights: bool,
        drl: DrlMode,
        telemetry: Option<&Telemetry>,
        weather: Option<&Weather>,
        now: Instant,
    ) -> u64 {
        let mut bits = 0u64;

        // 1) Courtesy 2x double-flash (`lighthorn`: ON 0..160ms, OFF 160..300ms, ON 300..460ms).
        if let Some(start) = self.double_flash_start {
            let elapsed = now.saturating_duration_since(start);
            let total = FLASH_ON + FLASH_GAP + FLASH_ON;
            if elapsed >= total {
                self.double_flash_start = None;
            } else if elapsed < FLASH_ON || elapsed >= FLASH_ON + FLASH_GAP {
                bits |= truck_command_bit("lighthorn").unwrap_or(0);
            }
        }

        // 2) Finish any active automatic switch pulse.
        if let Some((cmd, until)) = self.pressing {
            if now < until {
                return bits | cmd;
            }
            self.pressing = None;
        }

        if !auto_lights && drl == DrlMode::Off {
            return bits;
        }
        if self.manual_until.is_some_and(|until| now < until) {
            return bits;
        }
        if self.next_allowed.is_some_and(|next| now < next) {
            return bits;
        }
        let Some(t) = telemetry else {
            return bits;
        };
        if t.paused || !t.electric_enabled {
            return bits;
        }

        let desired = compute_desired(auto_lights, drl, t, weather);
        let current = if t.low_beam {
            Desired::LowBeam
        } else if t.parking_lights {
            Desired::Parking
        } else {
            Desired::Off
        };

        if desired != current {
            let name = match desired {
                Desired::LowBeam => "lighton",
                Desired::Parking => "lightpark",
                Desired::Off => "lightoff",
            };
            if let Some(cmd) = truck_command_bit(name) {
                self.pressing = Some((cmd, now + PULSE));
                self.next_allowed = Some(now + COOLDOWN);
                bits |= cmd;
            }
        }

        bits
    }
}

fn compute_desired(auto_lights: bool, drl: DrlMode, t: &Telemetry, weather: Option<&Weather>) -> Desired {
    if auto_lights {
        let minute_of_day = t.game_time % 1440;
        let dark = minute_of_day >= 18 * 60 + 30 || minute_of_day < 6 * 60;
        let rainy = weather.is_some_and(|w| w.now == Sky::Rain || w.wetness.is_some_and(|wet| wet >= 15));
        if dark || rainy {
            return Desired::LowBeam;
        }
    }
    if t.engine_enabled {
        let kmh = t.speed.abs() * 3.6;
        match drl {
            DrlMode::LowBeam if kmh >= 45.0 => return Desired::LowBeam,
            DrlMode::Parking if kmh >= 5.0 => return Desired::Parking,
            _ => {}
        }
    }
    Desired::Off
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_lights_turns_on_at_night_and_in_rain_and_off_in_daylight() {
        let mut ctrl = AutoLights::default();
        let t0 = Instant::now();
        let mut tel = Telemetry { electric_enabled: true, engine_enabled: true, game_time: 21 * 60, ..Default::default() };

        let night = ctrl.tick(true, DrlMode::Off, Some(&tel), None, t0);
        assert_eq!(night, truck_command_bit("lighton").unwrap());

        // Clear daylight at noon with low_beam currently on -> switches off after cooldown.
        tel.game_time = 12 * 60;
        tel.low_beam = true;
        let day = ctrl.tick(true, DrlMode::Off, Some(&tel), Some(&Weather::sky(Sky::Clear, Sky::Clear)), t0 + Duration::from_secs(2));
        assert_eq!(day, truck_command_bit("lightoff").unwrap());

        // Rain at noon -> turns low beam on.
        tel.low_beam = false;
        let rain = ctrl.tick(true, DrlMode::Off, Some(&tel), Some(&Weather::sky(Sky::Rain, Sky::Rain)), t0 + Duration::from_secs(4));
        assert_eq!(rain, truck_command_bit("lighton").unwrap());
    }

    #[test]
    fn double_flash_emits_two_clean_lighthorn_pulses() {
        let mut ctrl = AutoLights::default();
        let t0 = Instant::now();
        let horn = truck_command_bit("lighthorn").unwrap();
        ctrl.trigger_double_flash(t0);

        assert_eq!(ctrl.tick(false, DrlMode::Off, None, None, t0 + Duration::from_millis(50)), horn);
        assert_eq!(ctrl.tick(false, DrlMode::Off, None, None, t0 + Duration::from_millis(200)), 0);
        assert_eq!(ctrl.tick(false, DrlMode::Off, None, None, t0 + Duration::from_millis(350)), horn);
        assert_eq!(ctrl.tick(false, DrlMode::Off, None, None, t0 + Duration::from_millis(500)), 0);
    }
}
