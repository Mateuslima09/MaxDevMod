//! MAXDEV INTERACTION — Contextual prompt publisher bridging character/world state to the Liquid Glass HUD (`hints`).

use std::sync::atomic::Ordering;

use super::{
    CONTROL_KEYS, CROUCH_CONTROL, DOOR_REACH, FLASHLIGHT_KEY, FLASHLIGHT_ON, STOPPED, State, WASH_KEY, enabled,
    freight, from_door, language, refuel, view_key, virtual_key, walk_key,
};

/// What the key hints bar shows now (`hints`): getting out (the truck stopped on its parking brake, the mode on,
/// single player) and the screen's key in the cab; getting back in by the driver's door on foot; nothing while
/// climbing in; the phone's key always.
pub(super) fn publish_hints(state: &State) {
    use crate::hints::{Action, Hint, key_name};
    let Some(bridge) = crate::bridge::get() else { return };
    let host = &bridge.host;
    let mut hints = Vec::new();
    let walk_vk = u32::from(walk_key().0);
    let walk = key_name(walk_vk);
    let truck = crate::telemetry::truck();
    let screen_key = match host.interaction_key.load(Ordering::Acquire) {
        0 => westplay_shared::DEFAULT_INTERACTION_KEY,
        key => key,
    };
    // The phone's Câmera aiming: only its two buttons.
    if crate::photo_camera::aiming() {
        let (lmb, rmb) = if language() == "pt" { ("Mouse Esq", "Mouse Dir") } else { ("LMB", "RMB") };
        hints.push(Hint::single(lmb.into(), 0x01, Action::TakePhoto));
        hints.push(Hint::single(rmb.into(), 0x02, Action::PhotoBack));
        crate::hints::set(hints);
        return;
    }
    match &state.walking {
        Some(walking) if walking.climb.is_some() || walking.descend.is_some() => {
            crate::hints::set(hints);
            return;
        }
        Some(walking) => {
            if from_door(walking, &truck).is_some_and(|d| d <= DOOR_REACH) {
                hints.push(Hint::single(walk, walk_vk, Action::GetIn));
            }
            // By the clerk, at the fifth wheel (`freight`), or at a pump (`refuel`):
            // inside 2-stage Refuelling Mode show both [Enter] Hold to refuel and [E] Exit refuel mode.
            if crate::wash_mode::is_active() {
                let soap = crate::wash_mode::is_soap_mode();
                let lmb_label = if language() == "pt" { "Mouse Esq" } else { "LMB" };
                let rmb_label = if language() == "pt" { "Mouse Dir" } else { "RMB" };
                hints.push(Hint::single(lmb_label.into(), 0x01, if soap { Action::SpraySoap } else { Action::SprayWap }));
                hints.push(Hint::single(
                    rmb_label.into(),
                    0x02,
                    if soap { Action::SwitchToWater } else { Action::SwitchToSoap },
                ));
                let wash_vk = u32::from(virtual_key(WASH_KEY));
                hints.push(Hint::single(key_name(wash_vk), wash_vk, Action::StopWashWap));
            } else if refuel::in_mode(state) {
                let lmb_label = if language() == "pt" { "Mouse Esq" } else { "LMB" };
                hints.push(Hint::single(lmb_label.into(), 0x01, Action::PumpFuel));
                let interact_vk = u32::from(virtual_key((b'E' as u16, 0x12)));
                hints.push(Hint::single(key_name(interact_vk), interact_vk, Action::StopRefuel));
            } else if walking_in_shop(state) {
                if let Some(action) = super::hotel::offer(state).or_else(|| super::shop::offer(state)) {
                    let interact_vk = u32::from(virtual_key((b'E' as u16, 0x12)));
                    hints.push(Hint::single(key_name(interact_vk), interact_vk, action));
                    if action == Action::UseBathroom {
                        let toilet_vk = u32::from(virtual_key(super::shop::TOILET_KEY));
                        hints.push(Hint::single(key_name(toilet_vk), toilet_vk, Action::UseToilet));
                    } else if action == Action::SleepAtHotel {
                        let lie_vk = u32::from(virtual_key(super::shop::TOILET_KEY));
                        hints.push(Hint::single(key_name(lie_vk), lie_vk, Action::LieOnBed));
                    }
                }
            } else {
                if let Some(action) = refuel::offer_at_pump(state) {
                    let vk = refuel::activate_vk(state);
                    hints.push(Hint::single(key_name(vk), vk, action));
                }
                if refuel::aim_is_on_tank(state) {
                    let rmb_label = if language() == "pt" { "Mouse Dir" } else { "RMB" };
                    hints.push(Hint::single(rmb_label.into(), 0x02, Action::PutNozzleIn));
                }
                if let Some(action) = freight::offer(state).or_else(|| refuel::offer(state)).or_else(|| super::shop::offer(state)).or_else(|| super::hotel::offer(state)) {
                    let interact_vk = u32::from(virtual_key((b'E' as u16, 0x12)));
                    hints.push(Hint::single(key_name(interact_vk), interact_vk, action));
                }
                if crate::dirt::can_use_wap() {
                    let wash_vk = u32::from(virtual_key(WASH_KEY));
                    hints.push(Hint::single(key_name(wash_vk), wash_vk, Action::WashWap));
                }
            }
            if FLASHLIGHT_ON && !crate::wash_mode::is_active() {
                let fl_on = crate::flashlight_mode::is_active();
                let action = if fl_on { Action::FlashlightOff } else { Action::Flashlight };
                let fl_vk = u32::from(virtual_key(FLASHLIGHT_KEY));
                hints.push(Hint::single(key_name(fl_vk), fl_vk, action));
                if fl_on {
                    let rmb_label = if language() == "pt" { "Mouse Dir" } else { "RMB" };
                    hints.push(Hint::single(rmb_label.into(), 0x02, Action::FlashlightMode));
                }
            }
            // The camera: first or third person (locked to 1st person while holding the WAP washer or flashlight).
            let hints_mask = host.hints_mask.load(Ordering::Relaxed);
            let show_camera_hint = hints_mask & (1 << 31) == 0 || hints_mask & (1 << 6) != 0;
            if show_camera_hint && !crate::wash_mode::is_active() && !crate::flashlight_mode::is_active() {
                let view_vk = u32::from(view_key().0);
                hints.push(Hint::single(key_name(view_vk), view_vk, Action::Camera));
            }
            // The wheel of gestures, for a person who has them.
            if super::GESTURES.load(Ordering::Acquire) && !crate::wash_mode::is_active() && !crate::flashlight_mode::is_active() {
                let vk = u32::from(super::gesture_key().0);
                hints.push(Hint::single(key_name(vk), vk, Action::Gestures));
            }
            // Crouching (Ctrl).
            let crouch_vk = u32::from(virtual_key(CONTROL_KEYS[CROUCH_CONTROL]));
            hints.push(Hint::single(key_name(crouch_vk), crouch_vk, Action::Crouch));
        }
        None => {
            let can_get_out = enabled()
                && truck.speed.abs() <= STOPPED
                && truck.parking_brake
                && !crate::truckersmp::loaded();
            let hints_mask = host.hints_mask.load(Ordering::Relaxed);
            let show_hint = |bit: u32| hints_mask & (1 << 31) == 0 || hints_mask & (1 << bit) != 0;
            if can_get_out && show_hint(0) {
                hints.push(Hint::single(walk, walk_vk, Action::GetOut));
            }
            if host.screen_enabled.load(Ordering::Acquire) == 1 && show_hint(1) {
                hints.push(Hint::single(key_name(screen_key), screen_key, Action::Screen));
            }
            // Looking at another seat, its balloon hidden in the app: the key in the bar instead (`seats`).
            if let Some(seat_key) = super::seats::hint() {
                hints.push(Hint::single(key_name(seat_key), seat_key, Action::ChangeSeat));
            }
            // 3D cabin air hose shortcuts (can be hidden via `show_hud=0` in the Configurator App).
            if let Some(key) = crate::air_hose::editing_key() {
                let pt = language() == "pt";
                hints.push(Hint::single(if pt { "Mouse Esq" } else { "LMB" }.into(), 0x01, Action::RadioPut));
                hints.push(Hint::single(if pt { "Mouse Dir" } else { "RMB" }.into(), 0x02, Action::RadioMove));
                hints.push(Hint::single(key_name(key), key, Action::AirHosePlaced));
            } else if crate::air_hose::show_on_hud() {
                let (grab_vk, blow_vk, aim_vk) = crate::air_hose::keys_for_hud();
                let key_label = |vk: u32| -> String {
                    match (vk, language()) {
                        (0x01, "pt") => "Mouse Esq".into(),
                        (0x02, "pt") => "Mouse Dir".into(),
                        (0x01, _) => "LMB".into(),
                        (0x02, _) => "RMB".into(),
                        _ => key_name(vk),
                    }
                };
                if crate::air_hose::is_grabbed() {
                    hints.push(Hint::single(key_label(blow_vk), blow_vk, Action::BlowAirHose));
                    hints.push(Hint::single(key_label(aim_vk), aim_vk, Action::AimAirHose));
                    hints.push(Hint::single(key_label(grab_vk), grab_vk, Action::PutAirHose));
                } else {
                    hints.push(Hint::single(key_label(grab_vk), grab_vk, Action::GrabAirHose));
                }
            }
            // The PX radio's (`radio_px`; its app hides them).
            if let Some((talk, buttons, using, movable)) = crate::radio_px::hints() {
                hints.push(Hint::single(key_name(talk), talk, Action::RadioTalk));
                hints.push(Hint::single(key_name(buttons), buttons, if using { Action::RadioLeave } else { Action::RadioUse }));
                if using {
                    let pt = language() == "pt";
                    if movable {
                        hints.push(Hint::single(if pt { "Mouse Esq" } else { "LMB" }.into(), 0x01, Action::RadioPut));
                        hints.push(Hint::single(if pt { "Mouse Dir" } else { "RMB" }.into(), 0x02, Action::RadioMove));
                    } else {
                        hints.push(Hint::single(if pt { "Celular" } else { "Phone" }.into(), 0, Action::RadioLocked));
                    }
                    hints.push(Hint::single(if pt { "Rodinha" } else { "Wheel" }.into(), 0, Action::RadioZoom));
                }
            }
        }
    }
    let hints_mask = host.hints_mask.load(Ordering::Relaxed);
    let show_hint = |bit: u32| hints_mask & (1 << 31) == 0 || hints_mask & (1 << bit) != 0;
    // The keybinds' own (the app's Controls): phone, Personagem, Mochila, hiding this HUD.
    let keybind = |keybind: westplay_shared::Keybind, action: Action| -> Option<Hint> {
        let value = host.keybind_slot(keybind).load(Ordering::Acquire);
        westplay_shared::keybind_of(value).map(|(key, with_screen_key)| {
            if with_screen_key {
                Hint::combo(format!("{} + {}", key_name(screen_key), key_name(key)), screen_key, key, action)
            } else {
                Hint::single(key_name(key), key, action)
            }
        })
    };
    if show_hint(2)
        && let Some(hint) = keybind(westplay_shared::Keybind::Phone, Action::Phone)
    {
        hints.push(hint);
    }
    if show_hint(3)
        && enabled()
        && let Some(hint) = keybind(westplay_shared::Keybind::Character, Action::Character)
    {
        hints.push(hint);
    }
    if show_hint(4)
        && let Some(hint) = keybind(westplay_shared::Keybind::Backpack, Action::Backpack)
    {
        hints.push(hint);
    }
    if state.walking.is_some()
        && enabled()
        && crate::needs::shops()
        && !crate::truckersmp::loaded()
        && let Some(hint) = keybind(westplay_shared::Keybind::Shop, Action::MarkShop)
    {
        hints.push(hint);
    }
    if super::hotel::may_mark(state)
        && enabled()
        && let Some(hint) = keybind(westplay_shared::Keybind::Hotel, Action::MarkHotel)
    {
        hints.push(hint);
    }
    if state.walking.is_some()
        && refuel::at_a_pump()
        && !refuel::hands_full()
        && let Some(hint) = keybind(westplay_shared::Keybind::Pump, Action::MarkPump)
    {
        hints.push(hint);
    }
    if show_hint(5)
        && let Some(hint) = keybind(westplay_shared::Keybind::Hints, Action::HideBar)
    {
        hints.push(hint);
    }
    crate::hints::set(hints);
}


/// In the convenience store's room (`room`): nothing of the station's is offered there.
fn walking_in_shop(state: &super::State) -> bool {
    state.walking.as_ref().is_some_and(|walking| walking.indoors())
}
