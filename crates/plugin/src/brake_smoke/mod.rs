//! 3D brake smoke rising naturally from overheated truck and trailer wheels (owner 2026-11-23).
//!
//! - Completely independent between tractor (`brake_temp_truck`) and trailer(s) (`brake_temp_trailer`):
//!   - Below orange (blue/green/yellow): no smoke (0% GPU/CPU cost).
//!   - Orange (`290..360 °C` in Realistic; `+100 °C` in Light; `-50 °C` in Hard): light airy pale-grey wisps.
//!   - Red (`360..400 °C` in Realistic): fuller medium-dark grey smoke.
//!   - Very hot (`400..425+ °C` in Realistic): dense dark charcoal smoke (both solo tractor and trailer).
//! - Emits from the SDK's exact 3D wheel hub coordinates (`reversing::VEHICLES` for tractor & trailer 0, plus
//!   `telemetry::extra_trailers` for bitrem/rodotrem/triple combinations).
//! - Simulates in vehicle-local space with subtle speed-proportional backward wind drift, locked directly to each
//!   rendered vehicle's GPU `MV` matrix (`UNIT_MV_VOTES`) for zero wobble/lag when orbiting the camera.
//! - Snapshots the main 3D G-buffer depth buffer on G-buffer exit (`CopyResource` only — never mutating D3D state
//!   mid-frame so mirrors and dashboards are completely untouched) and performs read-only hardware depth testing at
//!   `Present` so smoke never bleeds through the truck cab, trailer bodywork, or AI traffic (with analytical OBB
//!   occlusion as fallback when ETS2 resolution scaling != 100%).


pub(crate) mod math;
pub(crate) mod renderer;
pub(crate) mod scene_capture;
pub(crate) mod sim;

pub use scene_capture::{after_set_render_targets, on_set_render_targets, on_vs_constant_buffers1};
pub use sim::{level_shift, smoke_intensity};

use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D11::ID3D11Device;
use windows::Win32::Graphics::Dxgi::IDXGISwapChain;
use windows::core::Interface;

use crate::{bridge, log};

use math::{analytical_mv, cab_inv_matrix, camera_inside_cab, parked_trailer_frame};

/// The dirt drawn with the camera in the cab (`false`: as before, only from outside).
const DIRT_FROM_CAB: bool = false;
/// How far out from the truck's middle the camera is past the cab's side (m): the head out of the window.
const LEANING_OUT_X: f32 = 1.22;
use renderer::{DRAWING, Drawing, FAILURES, ParticleConstants, classify_depth_mode, depth_mode_name};
use scene_capture::{
    ACTIVE, ACTIVE_GBUFFER_DSV, BOXES_SNAPSHOT, CAM_AT_GBUFFER, DIAG_START, FRAME_CAM_IMP, FRAME_VIEW_ROT,
    GBUFFER_CAM_FROZEN, GBUFFER_POSES_REFRESHED, LAST_CAMERA, LAST_PHASE_DT, MAIN_GBUFFER_DSV_RAW, NEEDS_VS_CB,
    PENDING_DEPTH_COPY, POSES_SNAPSHOT, PRESENTS, READS, SAVED_ALBEDO, SAVED_CAB_DEPTH, SAVED_DEPTH,
    SAVED_GBUF_NORMAL, SAVED_GBUF_SPEC, SPEED_MPS, SavedAlbedo, VEHICLE_VOTES, WHEELS_SNAPSHOT, WORLD_VOTES, clear_unit_mvs, deactivate,
    take_camera, take_unit_mvs, update_vehicle_axes,
};
use sim::{MAX_PARTICLES, SIM, collect_vehicles, project_particles};

/// Called each `Present` before UI overlays: updates smoke particles and renders them into exterior 3D views.
///
/// # Safety
/// Live swapchain on the game's render thread.
pub unsafe fn on_present(swapchain: *mut c_void) {
    struct DirtFrameGuard;
    impl Drop for DirtFrameGuard {
        fn drop(&mut self) {
            crate::dirt_render::end_frame();
        }
    }
    let _dirt_guard = DirtFrameGuard;
    crate::dirt_probe::on_present();
    crate::dirt_cost::frame();
    let presents = PRESENTS.fetch_add(1, Ordering::Relaxed) + 1;
    MAIN_GBUFFER_DSV_RAW.store(0, Ordering::Relaxed);
    GBUFFER_POSES_REFRESHED.store(false, Ordering::Release);
    GBUFFER_CAM_FROZEN.store(false, Ordering::Release);
    *FRAME_VIEW_ROT.lock().unwrap_or_else(|e| e.into_inner()) = None;
    scene_capture::learn_cam_lag();
    // SAFETY: on the render thread, inside Present (this function's contract).
    unsafe { crate::depth_probe::on_present() };
    *FRAME_CAM_IMP.lock().unwrap_or_else(|e| e.into_inner()) = None;
    ACTIVE_GBUFFER_DSV.lock().unwrap_or_else(|e| e.into_inner()).0 = None;
    PENDING_DEPTH_COPY.lock().unwrap_or_else(|e| e.into_inner()).0 = None;

    let Some(bridge) = bridge::get().filter(|_| bridge::host_alive()) else {
        deactivate();
        return;
    };
    let flags = bridge.host.brake_hud.load(Ordering::Acquire);
    let smoke_enabled = (flags & 0x100) != 0 && (flags & 0x40) != 0;
    let paused = crate::telemetry::paused();
    let dirt_active = crate::dirt::frame_begins() && !paused;
    // The wheels' marks on earth, pressed whatever the view; drawn from outside.
    let tracks_on = !paused && crate::dirt_cost::timed(crate::dirt_cost::Part::Tracks, crate::tire_tracks::frame);
    let wap_active = !paused && crate::wash_mode::is_active();
    let flashlight_active = !paused && crate::flashlight_mode::is_active();
    // Warm indoor fill light for underground rooms (hotel & convenience store) when it is dark outside.
    let indoor_light = !paused && crate::rain::is_indoors() && daylight_now(bridge) < 0.92;
    // The cab's ceiling light: the depth and the G-buffer kept while it's on (it's drawn in the cab view below).
    let cab_light_on = !paused && crate::cab_light::is_on();
    // What's drawn in the cab goes behind the steering wheel (`cab_depth`): the depth kept, nothing else.
    let cab_depth_on = !paused && crate::cab_depth::wanted();
    // The fuel hose, over the finished picture behind what's nearer (`hose_draw`).
    // (And the pump looked for in the same picture, `pump_eye`.)
    let hose_on = !paused && (crate::hose_draw::is_on() || crate::pump_eye::wanted());
    if !smoke_enabled
        && !dirt_active
        && !tracks_on
        && !wap_active
        && !flashlight_active
        && !indoor_light
        && !cab_light_on
        && !cab_depth_on
        && !hose_on
    {
        deactivate();
        return;
    }

    let shift = level_shift(flags);
    let truck_temp = f32::from_bits(bridge.host.brake_temp_truck.load(Ordering::Acquire));
    let trailer_temp = f32::from_bits(bridge.host.brake_temp_trailer.load(Ordering::Acquire));
    let truck_intensity = if smoke_enabled { smoke_intensity(truck_temp - shift) } else { 0.0 };
    let trailer_intensity = if smoke_enabled { smoke_intensity(trailer_temp - shift) } else { 0.0 };

    let mut sim = SIM.lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    let dt = sim
        .last_tick
        .replace(now)
        .map_or(1.0 / 60.0, |prev| now.saturating_duration_since(prev).as_secs_f32().clamp(0.001, 0.05));

    let truck = crate::telemetry::truck();
    let trailer = crate::telemetry::trailer();
    let extras = crate::telemetry::extra_trailers();

    let (poses, boxes, truck_wheels, trailer_wheels, trailer_unit_count) =
        collect_vehicles(&truck, &trailer, &extras, truck_intensity, trailer_intensity);
    let truck_wheel_count = truck_wheels.len();
    let trailer_wheel_count = trailer_wheels.len();

    if !paused && (truck_intensity > 0.0 || trailer_intensity > 0.0 || !sim.particles.is_empty()) {
        sim.step(dt, truck_intensity, trailer_intensity, &truck_wheels, &trailer_wheels, truck.speed);
    }

    let still_active = !paused
        && (dirt_active
            || tracks_on
            || wap_active
            || flashlight_active
            || indoor_light
            || cab_light_on
            || cab_depth_on
            || hose_on
            || truck_intensity > 0.0
            || trailer_intensity > 0.0
            || !sim.particles.is_empty());
    ACTIVE.store(still_active, Ordering::Relaxed);

    if still_active {
        SPEED_MPS.store(truck.speed.to_bits(), Ordering::Relaxed);
        update_vehicle_axes(&truck, &trailer, &extras);
        *POSES_SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner()) = poses;
        let mut bsnap = [None; 5];
        for (i, b) in boxes.iter().enumerate().take(5) {
            bsnap[i] = Some((b.min, b.max));
        }
        *BOXES_SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner()) = bsnap;
        {
            let vehicles = crate::reversing::VEHICLES.lock().unwrap_or_else(|e| e.into_inner());
            let mut wsnap = WHEELS_SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner());
            for v in wsnap.iter_mut() {
                v.clear();
            }
            let tn = vehicles.truck_wheels.min(crate::reversing::MOST_WHEELS);
            wsnap[0].extend_from_slice(&vehicles.truck_wheel_at[..tn]);
            let trn = vehicles.trailer_wheels.min(crate::reversing::MOST_WHEELS);
            wsnap[1].extend_from_slice(&vehicles.trailer_wheel_at[..trn]);
            for (i, ex) in extras.iter().enumerate().take(3) {
                if ex.connected && ex.placed {
                    let en = ex.wheel_count.min(crate::reversing::MOST_WHEELS);
                    wsnap[i + 2].extend_from_slice(&ex.wheel_at[..en]);
                }
            }
        }
    } else {
        *SAVED_DEPTH.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *SAVED_CAB_DEPTH.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    if paused
        || (sim.particles.is_empty()
            && !dirt_active
            && !tracks_on
            && !wap_active
            && !flashlight_active
            && !indoor_light
            && !cab_light_on
            && !hose_on)
    {
        WORLD_VOTES.lock().unwrap_or_else(|e| e.into_inner()).clear();
        VEHICLE_VOTES.lock().unwrap_or_else(|e| e.into_inner()).clear();
        clear_unit_mvs();
        READS.store(0, Ordering::Relaxed);
        // No blocks to read next frame (the depth alone is kept by counting: `wants_pass_count`).
        NEEDS_VS_CB.store(false, Ordering::Relaxed);
        return;
    }

    let cam_now = crate::camera::position().map(|c| [f64::from(c[0]), f64::from(c[1]), f64::from(c[2])]);
    let cam_gb = *CAM_AT_GBUFFER.lock().unwrap_or_else(|e| e.into_inner());
    let particle_count = sim.particles.len();

    // Never draw main-view smoke/dirt/raindrops inside the cab over the steering wheel, dash, or windshield —
    // EXCEPT when walking on foot (`character::walking()`), where standing right beside the driver's door
    // in 1st person puts the eyes within 1.75 m of `truck.head` even though the player is outside!
    let screen_frame = bridge.plugin.screen_frame.load(Ordering::Acquire);
    let cab_frame = bridge.plugin.cab_frame.load(Ordering::Acquire);
    let heartbeat = bridge.plugin.heartbeat.load(Ordering::Acquire);
    let cab_drawn_now =
        (screen_frame > 0 || cab_frame > 0) && heartbeat.saturating_sub(screen_frame.max(cab_frame)) <= 2;
    // The head out of the window (owner, 2026-12-06: the cab clean leaning out, muddy only from outside) is outside:
    // the dirt is drawn. Inside, not (drawn there it fell on the dash, the wheel and the mirror's glass: the inside
    // camera's interior isn't where the shader's cab hollow is).
    let leaning_out = cam_now.is_some_and(|c| {
        truck.position != [0.0; 3]
            && math::VehiclePose::new(truck.position, truck.heading, truck.pitch, truck.roll).world_to_local(c)[0].abs()
                > LEANING_OUT_X
    });
    let cab_view = !crate::character::walking()
        && !leaning_out
        && (cab_drawn_now || cam_now.is_some_and(|c| camera_inside_cab(c, &truck)));
    if cab_view && !(dirt_active && DIRT_FROM_CAB) {
        NEEDS_VS_CB.store(false, Ordering::Relaxed);
        drop(sim);
        if crate::cab_light::is_on() {
            // SAFETY: the game's live swap chain, on its render thread inside Present (this function's contract).
            unsafe { draw_cab_light(swapchain, presents, bridge) };
        }
        WORLD_VOTES.lock().unwrap_or_else(|e| e.into_inner()).clear();
        VEHICLE_VOTES.lock().unwrap_or_else(|e| e.into_inner()).clear();
        clear_unit_mvs();
        READS.store(0, Ordering::Relaxed);
        *LAST_CAMERA.lock().unwrap_or_else(|e| e.into_inner()) = None;
        crate::dirt_render::end_frame();
        return;
    }
    // Only the depth wanted: no blocks read for it.
    let only_depth = cab_depth_on
        && !(dirt_active || tracks_on || wap_active || flashlight_active || indoor_light || cab_light_on || hose_on)
        && truck_intensity <= 0.0
        && trailer_intensity <= 0.0
        && sim.particles.is_empty();
    NEEDS_VS_CB.store(still_active && !only_depth, Ordering::Relaxed);

    let Some(pick) = take_camera(presents) else {
        drop(sim);
        clear_unit_mvs();
        if hose_on {
            // SAFETY: the game's live swap chain, on its render thread inside Present (this function's contract).
            unsafe { draw_hose(swapchain, presents, None, daylight_now(bridge)) };
        }
        if indoor_light {
            // SAFETY: live swapchain on the game's render thread inside Present (this function's contract).
            unsafe { draw_indoor_light(swapchain, presents, bridge, None) };
        }
        if flashlight_active {
            // Keep the 1st-person flashlight beam & 3D torch alive even if camera voting missed this frame
            // (e.g., walking far from the truck or looking away at a gas station / workshop).
            let saved_depth = {
                let saved = SAVED_DEPTH.lock().unwrap_or_else(|e| e.into_inner());
                saved
                    .as_ref()
                    .filter(|s| s.captured_present == presents)
                    .map(|s| (s.srv.clone(), s.width, s.height, s.min_depth, s.max_depth))
            };
            if let Some((ref depth_srv, depth_w, depth_h, z_min, z_max)) = saved_depth {
                let grab = |slot: &Mutex<Option<SavedAlbedo>>| {
                    slot.lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .as_ref()
                        .filter(|s| s.captured_present == presents)
                        .map(|s| (s.srv.clone(), s.width, s.height, s.is_linear))
                };
                let saved_albedo = grab(&SAVED_ALBEDO);
                let saved_normal = grab(&SAVED_GBUF_NORMAL);
                let saved_spec = grab(&SAVED_GBUF_SPEC);
                let fallback_proj = LAST_CAMERA
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .map(|(_, p, _)| p)
                    .unwrap_or_else(|| {
                        let aspect = (depth_w as f32 / depth_h.max(1) as f32).max(0.5);
                        let fy = 1.0 / (60.0f32.to_radians() * 0.5).tan();
                        [[fy / aspect, 0.0, 0.0, 0.0], [0.0, fy, 0.0, 0.0], [0.0, 0.0, 0.0, 0.1], [0.0, 0.0, -1.0, 0.0]]
                    });
                let game_min = bridge.plugin.telemetry.read().map_or(720u32, |t| t.game_time % 1440);
                let hour = game_min as f32 / 60.0;
                let daylight = if (8.0..=18.0).contains(&hour) {
                    1.0
                } else if (5.0..8.0).contains(&hour) {
                    0.20 + 0.80 * ((hour - 5.0) / 3.0)
                } else if (18.0..21.0).contains(&hour) {
                    1.0 - 0.80 * ((hour - 18.0) / 3.0)
                } else {
                    0.20
                };
                let rain_mist = crate::dirt::rain_drops_state().active_rain;
                // SAFETY: live swapchain on the game's render thread inside Present.
                unsafe {
                    if let Some(sc) = IDXGISwapChain::from_raw_borrowed(&swapchain) {
                        let frame = crate::flashlight_mode::FlashlightRenderFrame {
                            proj: fallback_proj,
                            depth_srv,
                            depth_w,
                            depth_h,
                            albedo_srv: saved_albedo.as_ref().map(|(s, _, _, _)| s),
                            albedo_w: saved_albedo.as_ref().map_or(0, |(_, w, _, _)| *w),
                            albedo_h: saved_albedo.as_ref().map_or(0, |(_, _, h, _)| *h),
                            albedo_linear: saved_albedo.as_ref().is_some_and(|(_, _, _, lin)| *lin),
                            normal_srv: saved_normal.as_ref().map(|(s, _, _, _)| s),
                            spec_srv: saved_spec.as_ref().map(|(s, _, _, _)| s),
                            z_min,
                            z_max,
                            daylight,
                            rain_mist,
                        };
                        crate::flashlight_mode::render_beam_on_present(sc, &frame);
                        crate::flashlight_mode::render_torch_on_present(sc, &frame);
                    }
                }
            }
        }
        let mut diag = DIAG_START.lock().unwrap_or_else(|e| e.into_inner());
        diag.2 += 1;
        if diag.0.elapsed() >= Duration::from_secs(3) {
            let (hits, misses) = (diag.1, diag.2);
            *diag = (Instant::now(), 0, 0, u32::MAX, 0, usize::MAX);
            drop(diag);
            // In the log only with its switch (the Launcher's admin screen, off by default).
            if crate::probes::on(crate::probes::Probe::Brakes) { log!(
                "brake smoke: camera miss (hits={hits}, miss={misses}, cam={}) | truck {truck_temp:.0}C ({truck_intensity:.2}, {truck_wheel_count}w) trailer {trailer_temp:.0}C ({trailer_intensity:.2}, {trailer_wheel_count}w/{trailer_unit_count}t) | p={particle_count}",
                cam_now.is_some()
            ); }
        }
        return;
    };
    let (rot, proj) = (pick.rot, pick.proj);
    if crate::cab_light::is_on() && presents % 600 == 0 && crate::probes::on(crate::probes::Probe::CabLight) {
        // Against the cab's (`draw_cab_light`'s log): the world's projection, from outside the cab.
        log!("luz da cabine: world projection {proj:.4?}");
    }
    let (unit_mvs, cam_gpu, truck_phase) = take_unit_mvs(&rot, truck.speed.abs());
    // Smoothly track the exact SDK-vs-GPU longitudinal phase offset (seconds) from the verified tractor chassis lock,
    // so Draw #0 of the next moving frame already knows the exact GPU vehicle position within a few centimetres!
    {
        let prev_dt = f32::from_bits(LAST_PHASE_DT.load(Ordering::Relaxed));
        let next_dt = if truck.speed.abs() >= 1.5 {
            if let Some((ez_raw, votes)) = truck_phase
                && votes >= 2
            {
                let obs_dt = (ez_raw / f64::from(truck.speed)).clamp(-0.08, 0.08) as f32;
                prev_dt * 0.65 + obs_dt * 0.35
            } else {
                prev_dt * 0.90
            }
        } else {
            prev_dt * 0.50
        };
        LAST_PHASE_DT.store(next_dt.to_bits(), Ordering::Relaxed);
    }
    let locked_units = unit_mvs.iter().filter(|m| m.is_some()).count();
    let Some(cam) = cam_gpu.or(cam_gb).or(cam_now) else { return };

    // Use the SRV snapshot of the main 3D G-buffer depth copied right after G-buffer exit this frame.
    let saved_depth = {
        let saved = SAVED_DEPTH.lock().unwrap_or_else(|e| e.into_inner());
        saved.as_ref().filter(|s| s.captured_present == presents).map(|s| {
            (s.srv.clone(), s.width, s.height, s.src_format, s.copies_this_frame, s.min_depth, s.max_depth)
        })
    };

    // Determine active depth mode from our zero-stall 4×1 depth probe (falls back to OBB if probe detects empty/constant depth).
    let (probe_samples, depth_mode) = {
        let drawing = DRAWING.lock().unwrap_or_else(|e| e.into_inner());
        let samples = match drawing.as_ref() {
            Some(Ok(made)) => made.probe_samples,
            _ => None,
        };
        let mode = if saved_depth.is_some() {
            match samples {
                Some(s) => classify_depth_mode(s, proj[2][3]),
                None => if proj[2][3] > 0.0 { 1 } else { 3 },
            }
        } else {
            0
        };
        (samples, mode)
    };

    let mut projected = project_particles(&sim.particles, &poses, &unit_mvs, &boxes, cam, &rot, depth_mode == 0);
    drop(sim);
    if cab_view {
        projected.clear();
    }

    // Smooth day/night illumination multiplier from in-game clock (`0.20` night .. `1.0` daylight).
    let game_min = bridge.plugin.telemetry.read().map_or(720u32, |t| t.game_time % 1440);
    let hour = game_min as f32 / 60.0;
    let daylight = if (8.0..=18.0).contains(&hour) {
        1.0
    } else if (5.0..8.0).contains(&hour) {
        0.20 + 0.80 * ((hour - 5.0) / 3.0)
    } else if (18.0..21.0).contains(&hour) {
        1.0 - 0.80 * ((hour - 18.0) / 3.0)
    } else {
        0.20
    };

    if indoor_light {
        // SAFETY: live swapchain on the game's render thread inside Present (this function's contract).
        unsafe { draw_indoor_light(swapchain, presents, bridge, Some(proj)) };
    }

    // 1st-person tactical LED flashlight — Pass 1 (Deferred PBR Spotlight): runs BEFORE `dirt_render` so the
    // flashlight illuminates the clean paint with full RT0 normals + RT1 clearcoat/metallic specular + RT2 albedo,
    // and then `dirt_render` composites mud/dust/grime right on top, naturally lit by the flashlight beam!
    let flashlight_saved = if flashlight_active {
        let grab = |slot: &Mutex<Option<SavedAlbedo>>| {
            slot.lock()
                .unwrap_or_else(|e| e.into_inner())
                .as_ref()
                .filter(|s| s.captured_present == presents)
                .map(|s| (s.srv.clone(), s.width, s.height, s.is_linear))
        };
        Some((grab(&SAVED_ALBEDO), grab(&SAVED_GBUF_NORMAL), grab(&SAVED_GBUF_SPEC), crate::dirt::rain_drops_state().active_rain))
    } else {
        None
    };
    if let Some((ref saved_albedo, ref saved_normal, ref saved_spec, rain_mist)) = flashlight_saved
        && let Some((ref depth_srv, depth_w, depth_h, _, _, z_min, z_max)) = saved_depth
    {
        // SAFETY: live swapchain on the game's render thread inside Present.
        unsafe {
            if let Some(sc) = IDXGISwapChain::from_raw_borrowed(&swapchain) {
                let frame = crate::flashlight_mode::FlashlightRenderFrame {
                    proj,
                    depth_srv,
                    depth_w,
                    depth_h,
                    albedo_srv: saved_albedo.as_ref().map(|(s, _, _, _)| s),
                    albedo_w: saved_albedo.as_ref().map_or(0, |(_, w, _, _)| *w),
                    albedo_h: saved_albedo.as_ref().map_or(0, |(_, _, h, _)| *h),
                    albedo_linear: saved_albedo.as_ref().is_some_and(|(_, _, _, lin)| *lin),
                    normal_srv: saved_normal.as_ref().map(|(s, _, _, _)| s),
                    spec_srv: saved_spec.as_ref().map(|(s, _, _, _)| s),
                    z_min,
                    z_max,
                    daylight,
                    rain_mist,
                };
                crate::flashlight_mode::render_beam_on_present(sc, &frame);
            }
        }
    }

    // The tyre tracks on the ground, under the dirt.
    if tracks_on && let Some((ref depth_srv, depth_w, depth_h, _, _, z_min, z_max)) = saved_depth {
        let scene = crate::tire_tracks::Scene {
            proj,
            rot,
            cam,
            depth: depth_srv,
            depth_size: (depth_w, depth_h),
            z: (z_min, z_max),
            daylight,
        };
        // SAFETY: the game's live swap chain, on its render thread inside Present (this function's contract).
        unsafe {
            if let Some(sc) = IDXGISwapChain::from_raw_borrowed(&swapchain) {
                crate::dirt_cost::timed(crate::dirt_cost::Part::Tracks, || crate::tire_tracks::render(sc, &scene));
            }
        }
    }

    // Per-piece GPU dirt composite: renders dirt ONLY onto tagged vehicle pieces (zero curb/road bleed, glued to each piece!).
    // Runs AFTER flashlight spotlight pass so mud, dust, and grime appear vividly illuminated inside the flashlight cone!
    let dirt_tags = crate::dirt_render::tagged_draws_this_frame();
    if dirt_active
        && (dirt_tags > 0 || locked_units > 0)
        && let Some((ref depth_srv, depth_w, depth_h, _, _, z_min, z_max)) = saved_depth
    {
        let dirt_units = crate::dirt::all_units();
        let rain_state = crate::dirt::rain_drops_state();
        let rain_on = rain_state.is_visible();
        let layouts = crate::dirt_render::WheelLayout::of_units();
        let mut units: [Option<crate::dirt_render::DirtUnitInfo>; crate::dirt_render::MAX_UNITS] =
            [None; crate::dirt_render::MAX_UNITS];
        let mut any_unit = false;
        for (idx, body) in boxes.iter().enumerate().take(crate::dirt_render::MAX_UNITS) {
            let dirt = dirt_units[idx];
            if !rain_on && dirt.total() <= 0.015 && !crate::dirt::unit_has_foam(idx) {
                continue;
            }
            let mv = unit_mvs[idx].or_else(|| {
                let pose = poses.get(idx).and_then(|o| *o)?;
                Some(analytical_mv(&pose, cam, &rot))
            });
            let Some(mv) = mv else { continue };
            let z_min = body.min[2] - 1.20;
            let z_max = if idx == 0 { body.max[2] + 0.80 } else { body.max[2] + 1.20 };
            // Track live ground height in chassis space using grounded wheel hubs + live air-suspension deflection.
            let ground_y = layouts[idx].map_or(body.min[1] - 0.35, |l| l.hub_y - l.radius);
            units[idx] = Some(crate::dirt_render::DirtUnitInfo {
                mv,
                ground_y,
                bounds: [body.min[0] - 0.85, body.max[0] + 0.85, z_min, z_max],
                rear_z: real_rear(idx, layouts[idx].as_ref(), body.max[2]),
                dirt,
            });
            any_unit = true;
        }
        if any_unit {
            // SAFETY: live swapchain on the game's render thread inside Present.
            unsafe {
                if let Some(sc) = IDXGISwapChain::from_raw_borrowed(&swapchain) {
                    let walker_local = if crate::character::body_visible() {
                        crate::character::world_position()
                            .and_then(|cpos| poses[0].map(|p| p.world_to_local(cpos)))
                            .map_or([999.0, 999.0], |l| [l[0], l[2]])
                    } else {
                        [999.0, 999.0]
                    };
                    let in_cab = !crate::character::walking()
                        && poses[0].is_some_and(|p| {
                            let cl = p.world_to_local(cam);
                            cl[0].abs() < 1.35 && (0.4..=2.9).contains(&cl[1]) && (-2.8..=1.6).contains(&cl[2])
                        });
                    let (cab_pivot, cab_off, cab_rot) = crate::telemetry::cabin_suspension();
                    let scene = crate::dirt_render::DirtScene {
                        proj,
                        depth_srv,
                        depth_w,
                        depth_h,
                        z_min,
                        z_max,
                        daylight,
                        road_dust: crate::dirt::active_road_dust(),
                        walker_local,
                        rain: rain_state,
                        in_cab,
                        cab_inv: cab_inv_matrix(cab_pivot, cab_off, cab_rot),
                        units,
                        layouts,
                        parked_trailer: parked_trailer_frame(poses[0]),
                        albedo: SAVED_ALBEDO
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .as_ref()
                            .filter(|s| s.captured_present == presents)
                            .map(|s| (s.srv.clone(), s.width, s.height, s.is_linear)),
                    };
                    crate::dirt_cost::timed(crate::dirt_cost::Part::Composite, || crate::dirt_render::render_into(sc, &scene));
                }
            }
        }
    }
    crate::dirt_render::end_frame();
    if hose_on {
        // SAFETY: the game's live swap chain, on its render thread inside Present (this function's contract).
        // (On foot without the truck in the picture: the walking camera's place, the game's own trails it as it turns.)
        let walked = || crate::name_tags::walked_at(&rot).filter(|_| crate::character::walking());
        let from = pick.at.or(cam_gpu).or_else(walked).unwrap_or(cam);
        unsafe { draw_hose(swapchain, presents, Some((rot, from, proj)), daylight) };
    }

    // 1st-person tactical LED flashlight — Pass 2 (Sculpted 3D handheld torch on top of the lit & dirtied world).
    if let Some((ref saved_albedo, ref saved_normal, ref saved_spec, rain_mist)) = flashlight_saved
        && let Some((ref depth_srv, depth_w, depth_h, _, _, z_min, z_max)) = saved_depth
    {
        // SAFETY: live swapchain on the game's render thread inside Present.
        unsafe {
            if let Some(sc) = IDXGISwapChain::from_raw_borrowed(&swapchain) {
                let frame = crate::flashlight_mode::FlashlightRenderFrame {
                    proj,
                    depth_srv,
                    depth_w,
                    depth_h,
                    albedo_srv: saved_albedo.as_ref().map(|(s, _, _, _)| s),
                    albedo_w: saved_albedo.as_ref().map_or(0, |(_, w, _, _)| *w),
                    albedo_h: saved_albedo.as_ref().map_or(0, |(_, _, h, _)| *h),
                    albedo_linear: saved_albedo.as_ref().is_some_and(|(_, _, _, lin)| *lin),
                    normal_srv: saved_normal.as_ref().map(|(s, _, _, _)| s),
                    spec_srv: saved_spec.as_ref().map(|(s, _, _, _)| s),
                    z_min,
                    z_max,
                    daylight,
                    rain_mist,
                };
                crate::flashlight_mode::render_torch_on_present(sc, &frame);
            }
        }
    }

    // 1st-person WAP pressure-washer overlay (3D lance, high-pressure water jet, impact spray & HUD progress).
    if wap_active
        && let Some((ref depth_srv, depth_w, depth_h, _, _, z_min, z_max)) = saved_depth
    {
        let mut wap_units: [Option<crate::wash_mode::WapUnit>; crate::dirt_render::MAX_UNITS] =
            [None; crate::dirt_render::MAX_UNITS];
        for (idx, body) in boxes.iter().enumerate().take(crate::dirt_render::MAX_UNITS) {
            let mv = unit_mvs[idx].or_else(|| {
                let pose = poses.get(idx).and_then(|o| *o)?;
                Some(analytical_mv(&pose, cam, &rot))
            });
            let Some(mv) = mv else { continue };
            let z_lo = body.min[2] - 1.20;
            let z_hi = if idx == 0 { body.max[2] + 0.60 } else { body.max[2] + 0.80 };
            wap_units[idx] = Some(crate::wash_mode::WapUnit {
                mv,
                ground_y: body.min[1] - 0.35,
                bounds: [body.min[0] - 0.60, body.max[0] + 0.60, z_lo, z_hi],
            });
        }
        // SAFETY: live swapchain on the game's render thread inside Present.
        unsafe {
            if let Some(sc) = IDXGISwapChain::from_raw_borrowed(&swapchain) {
                let frame = crate::wash_mode::WapRenderFrame {
                    proj,
                    depth_srv,
                    depth_w,
                    depth_h,
                    z_min,
                    z_max,
                    trailer_connected: trailer.connected && trailer.placed,
                    units: wap_units,
                };
                crate::wash_mode::render_on_present(sc, &frame);
            }
        }
    }

    let first_view = projected.first().map(|(pr, _)| [pr[0], pr[1], pr[2]]);
    let projected_count = projected.len();

    if !projected.is_empty() {
        projected.sort_by(|a, b| a.0[2].total_cmp(&b.0[2]));
        let count = projected.len().min(MAX_PARTICLES);
        let mut constants = ParticleConstants { pos_radius: [[0.0; 4]; MAX_PARTICLES], meta: [[0.0; 4]; MAX_PARTICLES] };
        for (i, (pr, m)) in projected.into_iter().take(count).enumerate() {
            constants.pos_radius[i] = pr;
            constants.meta[i] = m;
        }
        let srv_arg = saved_depth.as_ref().map(|(srv, w, h, _, _, zmin, zmax)| (srv, *w, *h, *zmin, *zmax));

        // SAFETY: live swapchain on the game's render thread.
        unsafe {
            let Some(swapchain) = IDXGISwapChain::from_raw_borrowed(&swapchain) else { return };
            let Ok(device) = swapchain.GetDevice::<ID3D11Device>() else { return };
            let mut drawing = DRAWING.lock().unwrap_or_else(|e| e.into_inner());
            if matches!(&*drawing, Some(Ok(made)) if made.device != device) {
                *drawing = None;
            }
            if drawing.is_none() {
                *drawing = Some(Drawing::new(&device).map_err(|e| log!("brake smoke: can't be drawn: {e}")));
            }
            if let Some(Ok(made)) = drawing.as_mut()
                && let Err(e) =
                    made.draw(swapchain, &proj, &constants, count as u32, srv_arg, depth_mode, first_view, presents)
            {
                let n = FAILURES.fetch_add(1, Ordering::Relaxed) + 1;
                if n <= 3 {
                    log!("brake smoke: draw failed ({n}): {e}");
                }
            }
        }
    }

    let mut diag = DIAG_START.lock().unwrap_or_else(|e| e.into_inner());
    diag.1 += 1;
    diag.3 = diag.3.min(dirt_tags);
    diag.4 = diag.4.max(dirt_tags);
    diag.5 = diag.5.min(locked_units);
    if diag.0.elapsed() >= Duration::from_secs(3) {
        let (hits, misses, min_tags, max_tags, min_locked) = (diag.1, diag.2, diag.3, diag.4, diag.5);
        *diag = (Instant::now(), 0, 0, u32::MAX, 0, usize::MAX);
        drop(diag);
        // In the log only with its switch (the Launcher's admin screen, off by default).
        if !crate::probes::on(crate::probes::Probe::Brakes) {
            return;
        }
        let depth_desc = match saved_depth.as_ref() {
            Some((_, w, h, fmt, copies, zmin, zmax)) => format!("{w}x{h}f{fmt}x{copies}[{zmin:.3}..{zmax:.2}]"),
            None => String::from("none"),
        };
        let probe_desc = match probe_samples {
            Some([a, b, c, d]) => format!("[{a:.4},{b:.4},{c:.4},{d:.4}]"),
            None => String::from("pending"),
        };
        let cam_d = match (cam_gb, cam_now) {
            (Some(a), Some(b)) => ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt(),
            _ => -1.0,
        };
        let phase_ms = f32::from_bits(LAST_PHASE_DT.load(Ordering::Relaxed)) * 1000.0;
        log!(
            "brake smoke: truck {truck_temp:.0}C ({truck_intensity:.2}, {truck_wheel_count}w) trailer {trailer_temp:.0}C ({trailer_intensity:.2}, {trailer_wheel_count}w/{trailer_unit_count}t) | p={particle_count} vis={projected_count} locked={locked_units}(min={min_locked}) tags={dirt_tags}({min_tags}..{max_tags}) ph={phase_ms:.1}ms cam_d={cam_d:.2} jit=({:.4},{:.4}) | cam={hits}/{} src={} depth={depth_desc}({}) probe={probe_desc} p0={first_view:.1?}",
            proj[0][2],
            proj[1][2],
            hits + misses,
            pick.source,
            depth_mode_name(depth_mode),
        );
    }
}



/// How light it is outside from the game's clock: `0.20` at night .. `1.0` in the day (as the flashlight's).
pub fn daylight_now(bridge: &westplay_shared::Bridge) -> f32 {
    let game_min = bridge.plugin.telemetry.read().map_or(720u32, |t| t.game_time % 1440);
    let hour = game_min as f32 / 60.0;
    if (8.0..=18.0).contains(&hour) {
        1.0
    } else if (5.0..8.0).contains(&hour) {
        0.20 + 0.80 * ((hour - 5.0) / 3.0)
    } else if (18.0..21.0).contains(&hour) {
        1.0 - 0.80 * ((hour - 18.0) / 3.0)
    } else {
        0.20
    }
}

/// The walking camera's vertical field of view (radians), for what's drawn over people's heads: the game's own, read
/// from what it draws with while anything here follows the camera; the last one read, or its usual, otherwise. (Taken
/// as 55° it put the names beside the heads, more the farther from the middle: owner's pictures, 2026-12-22.)
pub fn walking_fov_y() -> f64 {
    static READ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let presents = PRESENTS.load(Ordering::Relaxed);
    let now = LAST_CAMERA
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .filter(|(_, _, at)| presents.saturating_sub(*at) <= 6)
        .and_then(|(_, proj, _)| fov_y_of(&proj))
        .filter(|_| crate::character::walking());
    let before = f32::from_bits(READ.load(Ordering::Relaxed));
    if let Some(fov) = now {
        if (fov - before).abs() > 0.02 {
            log!("walking camera: field of view {:.1}°", fov.to_degrees());
        }
        READ.store(fov.to_bits(), Ordering::Relaxed);
        return f64::from(fov);
    }
    if before > 0.0 { f64::from(before) } else { WALKING_FOV_USUAL.to_radians() }
}

/// The walking camera's usual vertical field of view (degrees), measured on the owner's pictures.
const WALKING_FOV_USUAL: f64 = 46.5;

/// A projection's vertical field of view (radians), if a sensible one.
fn fov_y_of(proj: &[[f32; 4]; 4]) -> Option<f32> {
    let fov = 2.0f32 * (1.0 / proj[1][1].abs()).atan();
    (20f32.to_radians()..=110f32.to_radians()).contains(&fov).then_some(fov)
}

/// The way the picture's own camera is turned (world -> view), if it was found in the last frames.
pub fn picture_turn() -> Option<[[f32; 3]; 3]> {
    let presents = PRESENTS.load(Ordering::Relaxed);
    let last = *LAST_CAMERA.lock().unwrap_or_else(|e| e.into_inner());
    last.filter(|(_, _, at)| presents.saturating_sub(*at) <= 1).map(|(rot, _, _)| rot)
}

/// This frame's depth copy, the interior whole (its size, and where the world's range ends and the interior's starts): `cab_depth`.
pub fn cab_depth_view() -> Option<(windows::Win32::Graphics::Direct3D11::ID3D11ShaderResourceView, u32, u32, f32)> {
    let presents = PRESENTS.load(Ordering::Relaxed);
    SAVED_CAB_DEPTH
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .filter(|s| s.captured_present == presents)
        .map(|s| (s.srv.clone(), s.width, s.height, s.max_depth))
}

/// The fuel hose (`hose_draw`) over the finished picture, with this frame's depth: seen by `seen` (the world's turn, the
/// camera's place, the lens), or, the camera not found this frame, by the walking camera as the hose's frame left it.
///
/// # Safety
/// The game's live swap chain, on its render thread inside `Present`.
unsafe fn draw_hose(
    swapchain: *mut c_void,
    presents: u64,
    seen: Option<([[f32; 3]; 3], [f64; 3], [[f32; 4]; 4])>,
    daylight: f32,
) {
    let saved = SAVED_DEPTH
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .filter(|s| s.captured_present == presents)
        .map(|s| (s.srv.clone(), s.width, s.height, s.min_depth, s.max_depth, s.texture.clone()));
    let Some((depth, width, height, z_min, z_max, texture)) = saved else { return };
    let proj = seen.map(|(_, _, proj)| proj).unwrap_or_else(|| {
        LAST_CAMERA.lock().unwrap_or_else(|e| e.into_inner()).map(|(_, proj, _)| proj).unwrap_or_else(|| {
            let fy = 1.0 / (walking_fov_y() as f32 * 0.5).tan();
            let aspect = (width as f32 / height.max(1) as f32).max(0.5);
            [[fy / aspect, 0.0, 0.0, 0.0], [0.0, fy, 0.0, 0.0], [0.0, 0.0, 0.0, 0.1], [0.0, 0.0, -1.0, 0.0]]
        })
    });
    // Where the pump (or aimed tank cap) is, from the same depth; when aiming the nozzle, fall back to the live
    // walking camera so the 1x1 center depth sample updates continuously while moving the mouse.
    let eye_cam = seen
        .map(|(rot, cam, _)| (rot, cam))
        .or_else(crate::name_tags::still_camera)
        .or_else(|| {
            if !crate::hose_draw::is_aiming() {
                return None;
            }
            let (at, dir) = crate::name_tags::looking()?;
            let yaw = (-dir[0]).atan2(-dir[2]) as f32;
            let pitch = dir[1].clamp(-1.0, 1.0).asin() as f32;
            Some((crate::hose_draw::view_of(yaw, pitch), at))
        });
    if crate::pump_eye::wanted()
        && let Some((rot, cam)) = eye_cam
    {
        let sight = crate::pump_eye::Sight { rot, cam, proj, z: (z_min, z_max) };
        // SAFETY: this function's contract; the plugin's own copy of the frame's depth.
        unsafe {
            if let Some(sc) = IDXGISwapChain::from_raw_borrowed(&swapchain)
                && let Ok(device) = sc.GetDevice::<windows::Win32::Graphics::Direct3D11::ID3D11Device>()
                && let Ok(context) = device.GetImmediateContext()
            {
                crate::pump_eye::on_depth(&context, &texture, sight);
            }
        }
    }
    let scene = crate::hose_draw::Scene {
        proj,
        camera: seen.map(|(rot, cam, _)| (rot, cam)),
        depth: &depth,
        depth_size: (width, height),
        z: (z_min, z_max),
        daylight,
    };
    // SAFETY: this function's contract.
    unsafe {
        if let Some(sc) = IDXGISwapChain::from_raw_borrowed(&swapchain) {
            crate::hose_draw::render(sc, &scene);
        }
    }
}

/// Warm overhead indoor fill light for underground rooms (hotel & convenience store) at night so dynamic characters
/// (player, receptionist, shop clerk) are never black silhouettes when it is nighttime outside.
///
/// # Safety
/// The game's live swap chain, on its render thread inside `Present`.
unsafe fn draw_indoor_light(
    swapchain: *mut c_void,
    presents: u64,
    bridge: &westplay_shared::Bridge,
    proj: Option<[[f32; 4]; 4]>,
) {
    let saved_depth = {
        let saved = SAVED_DEPTH.lock().unwrap_or_else(|e| e.into_inner());
        saved
            .as_ref()
            .filter(|s| s.captured_present == presents)
            .map(|s| (s.srv.clone(), s.width, s.height, s.min_depth, s.max_depth))
    };
    let Some((ref depth_srv, depth_w, depth_h, z_min, z_max)) = saved_depth else { return };
    let grab = |slot: &Mutex<Option<SavedAlbedo>>| {
        slot.lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .filter(|s| s.captured_present == presents)
            .map(|s| (s.srv.clone(), s.width, s.height, s.is_linear))
    };
    let saved_albedo = grab(&SAVED_ALBEDO);
    let saved_normal = grab(&SAVED_GBUF_NORMAL);
    let saved_spec = grab(&SAVED_GBUF_SPEC);
    let proj = proj
        .or_else(|| LAST_CAMERA.lock().unwrap_or_else(|e| e.into_inner()).map(|(_, p, _)| p))
        .unwrap_or_else(|| {
            let aspect = (depth_w as f32 / depth_h.max(1) as f32).max(0.5);
            let fy = 1.0 / (50.0f32.to_radians() * 0.5).tan();
            [[fy / aspect, 0.0, 0.0, 0.0], [0.0, fy, 0.0, 0.0], [0.0, 0.0, 0.0, 0.1], [0.0, 0.0, -1.0, 0.0]]
        });
    let frame = crate::flashlight_mode::FlashlightRenderFrame {
        proj,
        depth_srv,
        depth_w,
        depth_h,
        albedo_srv: saved_albedo.as_ref().map(|(s, _, _, _)| s),
        albedo_w: saved_albedo.as_ref().map_or(0, |(_, w, _, _)| *w),
        albedo_h: saved_albedo.as_ref().map_or(0, |(_, _, h, _)| *h),
        albedo_linear: saved_albedo.as_ref().is_some_and(|(_, _, _, lin)| *lin),
        normal_srv: saved_normal.as_ref().map(|(s, _, _, _)| s),
        spec_srv: saved_spec.as_ref().map(|(s, _, _, _)| s),
        z_min,
        z_max,
        daylight: daylight_now(bridge),
        rain_mist: 0.0,
    };
    // SAFETY: live swapchain on the game's render thread inside Present.
    unsafe {
        if let Some(sc) = IDXGISwapChain::from_raw_borrowed(&swapchain) {
            crate::flashlight_mode::render_indoor_on_present(sc, &frame);
        }
    }
}

/// The cab's ceiling light (`cab_light`), in the cab view: over this frame's picture, from this frame's depth and
/// G-buffer, where the cab was found. Nothing without them (the first frames, a menu).
///
/// # Safety
/// The game's live swap chain, on its render thread inside `Present`.
unsafe fn draw_cab_light(swapchain: *mut c_void, presents: u64, bridge: &westplay_shared::Bridge) {
    // Every 10 s, for the log: frames tried, the cab found, the depth there too (why it doesn't show, if it doesn't).
    static SAID: Mutex<(u32, u32, u32)> = Mutex::new((0, 0, 0));
    let lamp = crate::cab_light::this_frame();
    let saved_depth = SAVED_CAB_DEPTH
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .filter(|s| s.captured_present == presents)
        .map(|s| (s.srv.clone(), s.width, s.height, s.min_depth, s.max_depth));
    {
        let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
        said.0 += 1;
        said.1 += u32::from(lamp.is_some());
        said.2 += u32::from(lamp.is_some() && saved_depth.is_some());
        if said.0 >= 600 && !crate::probes::on(crate::probes::Probe::CabLight) {
            *said = (0, 0, 0);
        } else if said.0 >= 600 {
            log!(
                "luz da cabine: 10 s: {} frames in the cab, cab found in {}, drawn in {}; lamp at {:.2?}; cab projection {:.4?}; depth range {:.4?}",
                said.0,
                said.1,
                said.2,
                lamp.map(|(l, _)| l.at),
                lamp.map(|(_, p)| p),
                saved_depth.as_ref().map(|s| (s.3, s.4, s.1, s.2))
            );
            *said = (0, 0, 0);
        }
    }
    let Some((lamp, proj)) = lamp else { return };
    let Some((depth_srv, depth_w, depth_h, z_min, z_max)) = saved_depth else { return };
    let grab = |slot: &Mutex<Option<SavedAlbedo>>| {
        slot.lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .filter(|s| s.captured_present == presents)
            .map(|s| (s.srv.clone(), s.width, s.height, s.is_linear))
    };
    let albedo = grab(&SAVED_ALBEDO);
    let normal = grab(&SAVED_GBUF_NORMAL);
    let spec = grab(&SAVED_GBUF_SPEC);
    let frame = crate::flashlight_mode::FlashlightRenderFrame {
        proj,
        depth_srv: &depth_srv,
        depth_w,
        depth_h,
        albedo_srv: albedo.as_ref().map(|(s, _, _, _)| s),
        albedo_w: albedo.as_ref().map_or(0, |(_, w, _, _)| *w),
        albedo_h: albedo.as_ref().map_or(0, |(_, _, h, _)| *h),
        albedo_linear: albedo.as_ref().is_some_and(|(_, _, _, lin)| *lin),
        normal_srv: normal.as_ref().map(|(s, _, _, _)| s),
        spec_srv: spec.as_ref().map(|(s, _, _, _)| s),
        z_min,
        z_max,
        daylight: daylight_now(bridge),
        rain_mist: 0.0,
    };
    // SAFETY: as the caller says.
    unsafe {
        if let Some(sc) = IDXGISwapChain::from_raw_borrowed(&swapchain) {
            crate::flashlight_mode::render_lamp_on_present(sc, &frame, &lamp);
        }
    }
}

/// Where a trailer's body ends at the back (its frame): as the rays measured it (the first, on its own), or a little
/// past its last axle, never past the guess.
fn real_rear(unit: usize, layout: Option<&crate::dirt_render::WheelLayout>, guess: f32) -> f32 {
    let axle = layout.map(|l| l.last_axle() + 1.5).unwrap_or(guess - 0.8);
    let measured = (unit == 1).then(crate::ray::trailer_behind).flatten().map(|behind| {
        crate::reversing::VEHICLES.lock().unwrap_or_else(|e| e.into_inner()).trailer.rear_z + behind + 0.10
    });
    measured.unwrap_or(axle).min(guess)
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::math::*;
    use super::renderer::*;
    use super::scene_capture::*;
    use super::sim::*;
    use windows::Win32::Graphics::Direct3D::D3D11_SRV_DIMENSION_TEXTURE2D;
    use windows::Win32::Graphics::Direct3D11::{
        D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_CPU_ACCESS_READ, D3D11_MAP_READ,
        D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION, D3D11_SHADER_RESOURCE_VIEW_DESC,
        D3D11_SHADER_RESOURCE_VIEW_DESC_0, D3D11_TEX2D_SRV, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
        D3D11_USAGE_STAGING, ID3D11DeviceContext,
    };
    use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_D32_FLOAT_S8X24_UINT, DXGI_SAMPLE_DESC};
    use windows::core::s;

    #[test]
    fn its_shaders_compile() {
        compile_src(SHADERS, s!("vs"), s!("vs_4_0")).expect("vertex shader compiles");
        compile_src(SHADERS, s!("ps"), s!("ps_4_0")).expect("pixel shader compiles");
        compile_src(PROBE_SHADER, s!("probe_vs"), s!("vs_4_0")).expect("probe vertex shader compiles");
        compile_src(PROBE_SHADER, s!("probe_ps"), s!("ps_4_0")).expect("probe pixel shader compiles");
    }

    #[test]
    fn classifies_reversed_standard_and_empty_depth_modes() {
        // Reversed-Z (0 = far sky, >0 = closer road/truck)
        assert_eq!(classify_depth_mode([0.0, 0.0, 0.04, 0.015], 0.20), 1);
        // Inverted/Standard-Z with reversed-Z proj (1 = far sky, <1 = closer road/truck)
        assert_eq!(classify_depth_mode([1.0, 1.0, 0.96, 0.985], 0.20), 2);
        // Standard-Z with standard-Z proj
        assert_eq!(classify_depth_mode([1.0, 1.0, 0.96, 0.985], -0.20), 3);
        // Constant/empty depth buffer -> disable depth test (fall back to OBB)
        assert_eq!(classify_depth_mode([0.0, 0.0, 0.0, 0.0], 0.20), 0);
        assert_eq!(classify_depth_mode([1.0, 1.0, 1.0, 1.0], 0.20), 0);
    }

    #[test]
    fn smoke_intensity_follows_orange_and_red_thresholds() {
        assert_eq!(smoke_intensity(f32::NAN), 0.0);
        assert_eq!(smoke_intensity(25.0), 0.0);
        assert_eq!(smoke_intensity(289.9), 0.0);
        let orange_start = smoke_intensity(290.0);
        let orange_mid = smoke_intensity(325.0);
        let red_start = smoke_intensity(360.0);
        let red_full = smoke_intensity(425.0);
        assert!(orange_start > 0.0 && orange_start < 0.15, "orange_start={orange_start}");
        assert!(orange_mid > orange_start && orange_mid < red_start, "orange_mid={orange_mid}");
        assert!(red_start > 0.38 && red_start < 0.45, "red_start={red_start}");
        assert!((red_full - 1.0).abs() < 1e-4, "red_full={red_full}");
        assert_eq!(smoke_intensity(350.0 - level_shift(1 << 9)), 0.0);
        assert!(smoke_intensity(395.0 - level_shift(1 << 9)) > 0.0);
        assert_eq!(smoke_intensity(235.0 - level_shift(2 << 9)), 0.0);
        assert!(smoke_intensity(245.0 - level_shift(2 << 9)) > 0.0);
        assert!(smoke_intensity(320.0 - level_shift(2 << 9)) > 0.40);
    }

    #[test]
    fn trailer_smoke_stays_close_with_gentle_wind_drift() {
        let mut sim = Sim::default();
        let truck_wheels = [Emitter { unit: UnitId(0), local: [1.1, 0.5, 2.0], side: 1.0 }];
        let trailer_wheels = [
            Emitter { unit: UnitId(1), local: [1.1, 0.5, 3.0], side: 1.0 },
            Emitter { unit: UnitId(1), local: [-1.1, 0.5, 3.0], side: -1.0 },
        ];
        for _ in 0..40 {
            sim.step(0.05, 0.0, smoke_intensity(380.0), &truck_wheels, &trailer_wheels, 15.0);
        }
        assert!(!sim.particles.is_empty(), "trailer in red should emit smoke");
        assert!(sim.particles.iter().all(|p| p.unit == UnitId(1)), "only trailer wheels should emit");
        let avg_z = sim.particles.iter().map(|p| p.local_pos[2]).sum::<f32>() / sim.particles.len() as f32;
        assert!(avg_z > 3.1 && avg_z < 5.5, "gentle backward wind drift expected around wheel (avg_z={avg_z})");
    }

    #[test]
    fn obb_occludes_far_side_wheels_while_keeping_near_side_visible() {
        let pose = VehiclePose::new([0.0, 0.0, 0.0], 0.0, 0.0, 0.0);
        let body = BodyBox { pose, min: [-0.85, 0.3, -4.0], max: [0.85, 3.5, 5.0] };
        let cam_left = [-5.0, 1.5, 0.0];
        let near_left_wheel = [-1.25, 0.6, 2.5];
        let far_right_wheel = [1.25, 0.6, 2.5];
        assert!(body.visibility(cam_left, near_left_wheel) > 0.9, "near-side left wheel must be clearly visible");
        assert_eq!(body.visibility(cam_left, far_right_wheel), 0.0, "far-side right wheel must be occluded behind trailer");
    }

    #[test]
    fn extracts_world_camera_and_rejects_short_range_cab_projection() {
        let c = std::f32::consts::FRAC_1_SQRT_2;
        let mv: M4 = [[c, 0.0, c, 5.0], [0.0, 1.0, 0.0, -1.0], [-c, 0.0, c, -12.0], [0.0, 0.0, 0.0, 1.0]];
        let p_world: M4 = [[1.2, 0.0, 0.0, 0.0], [0.0, 2.1, 0.0, 0.0], [0.0, 0.0, 0.000125, 0.25], [0.0, 0.0, -1.0, 0.0]];
        let pmv = product(&p_world, &mv);
        let mut buf = [0.0f32; 32];
        for r in 0..4 {
            for col in 0..4 {
                buf[r * 4 + col] = mv[r][col];
                buf[(r + 4) * 4 + col] = pmv[r][col];
            }
        }
        let (rot, proj, is_unit) = extract_view_and_proj(&buf).expect("valid world camera block");
        assert!(is_unit);
        assert!((rot[0][0] - c).abs() < 1e-4);
        assert!((proj[0][0] - 1.2).abs() < 1e-4);

        let p_cab: M4 = [[1.2, 0.0, 0.0, 0.0], [0.0, 2.1, 0.0, 0.0], [0.0, 0.0, 0.00673, 0.1006], [0.0, 0.0, -1.0, 0.0]];
        let pmv_cab = product(&p_cab, &mv);
        for r in 0..4 {
            for col in 0..4 {
                buf[(r + 4) * 4 + col] = pmv_cab[r][col];
            }
        }
        assert!(extract_view_and_proj(&buf).is_none(), "cab-interior projection should be rejected");
    }

    /// The camera votes are process-wide statics: the tests that fill them and pick a camera take turns, or one
    /// clears or adds votes while the other picks (the pick failed now and then on CI).
    static CAMERA_VOTES_TEST: Mutex<()> = Mutex::new(());

    #[test]
    fn truck_submeshes_cannot_hijack_world_view_rotation() {
        let _turn = CAMERA_VOTES_TEST.lock().unwrap_or_else(|e| e.into_inner());
        WORLD_VOTES.lock().unwrap_or_else(|e| e.into_inner()).clear();
        VEHICLE_VOTES.lock().unwrap_or_else(|e| e.into_inner()).clear();
        clear_unit_mvs();
        *LAST_CAMERA.lock().unwrap_or_else(|e| e.into_inner()) = None;

        let a = 30.0f32.to_radians();
        let r_view: M3 = [[a.cos(), 0.0, a.sin()], [0.0, 1.0, 0.0], [-a.sin(), 0.0, a.cos()]];
        let axes = tilted_axes(110.0 / 360.0, 0.0, 0.0);
        let r_truck: M3 = std::array::from_fn(|r| std::array::from_fn(|c| axes[c][r]));
        let r_mv_truck = mul3(&r_view, &r_truck);
        let proj: M4 = [[1.2, 0.0, 0.0, 0.0], [0.0, 2.1, 0.0, 0.0], [0.0, 0.0, 0.000125, 0.25], [0.0, 0.0, -1.0, 0.0]];

        {
            let mut wv = WORLD_VOTES.lock().unwrap_or_else(|e| e.into_inner());
            let mut vv = VEHICLE_VOTES.lock().unwrap_or_else(|e| e.into_inner());
            wv.insert(rot_key(&r_mv_truck, 200.0), (100, r_mv_truck, proj));
            wv.insert(rot_key(&r_view, 200.0), (12, r_view, proj));
            let undone = mul3(&r_mv_truck, &axes);
            vv.insert(rot_key(&undone, 100.0), (100, undone, proj));
        }

        let pick = take_camera(10).expect("camera resolved");
        assert_eq!(pick.source, "agreed");
        assert!(rot_close(&pick.rot, &r_view, 1e-3), "must pick true R_view, not truck's R_view*R_truck");
    }

    #[test]
    fn it_renders_and_depth_occludes_smoke_on_warp() {
        use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
        use windows::Win32::Graphics::Direct3D11::{
            D3D11_BIND_DEPTH_STENCIL, D3D11_CLEAR_DEPTH, D3D11_CREATE_DEVICE_FLAG, D3D11CreateDevice,
        };
        use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;

        // SAFETY: self-contained WARP software D3D11 device & offscreen textures for unit testing.
        unsafe {
            let mut device = None;
            let mut context = None;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_WARP,
                windows::Win32::Foundation::HMODULE::default(),
                D3D11_CREATE_DEVICE_FLAG(0),
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )
            .expect("WARP device created");
            let (device, context): (ID3D11Device, ID3D11DeviceContext) = (device.unwrap(), context.unwrap());
            let mut drawing = Drawing::new(&device).expect("Drawing initialized");

            let color_size = 128u32;
            let depth_size = 256u32; // Different size from color target to verify ETS2 resolution scaling works!
            let mut color_tex = None;
            device
                .CreateTexture2D(
                    &D3D11_TEXTURE2D_DESC {
                        Width: color_size,
                        Height: color_size,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                        Usage: D3D11_USAGE_DEFAULT,
                        BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
                        ..Default::default()
                    },
                    None,
                    Some(&mut color_tex),
                )
                .unwrap();
            let color_tex = color_tex.unwrap();
            let mut rtv = None;
            device.CreateRenderTargetView(&color_tex, None, Some(&mut rtv)).unwrap();
            let rtv = rtv.unwrap();

            // ETS2's real G-buffer depth format: D32_FLOAT_S8X24_UINT with BIND_DEPTH_STENCIL only.
            let mut depth_tex = None;
            device
                .CreateTexture2D(
                    &D3D11_TEXTURE2D_DESC {
                        Width: depth_size,
                        Height: depth_size,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: DXGI_FORMAT_D32_FLOAT_S8X24_UINT,
                        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                        Usage: D3D11_USAGE_DEFAULT,
                        BindFlags: D3D11_BIND_DEPTH_STENCIL.0 as u32,
                        ..Default::default()
                    },
                    None,
                    Some(&mut depth_tex),
                )
                .unwrap();
            let depth_tex = depth_tex.unwrap();
            let mut dsv = None;
            device.CreateDepthStencilView(&depth_tex, None, Some(&mut dsv)).unwrap();
            let dsv = dsv.unwrap();

            // Copy into typeless SRV texture using the exact same format mapping as `snapshot_gbuffer_depth`.
            let (tex_fmt, srv_fmt) = depth_srv_formats(DXGI_FORMAT_D32_FLOAT_S8X24_UINT).unwrap();
            let mut depth_copy = None;
            device
                .CreateTexture2D(
                    &D3D11_TEXTURE2D_DESC {
                        Width: depth_size,
                        Height: depth_size,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: tex_fmt,
                        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                        Usage: D3D11_USAGE_DEFAULT,
                        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                        ..Default::default()
                    },
                    None,
                    Some(&mut depth_copy),
                )
                .unwrap();
            let depth_copy = depth_copy.unwrap();
            let mut depth_srv = None;
            device
                .CreateShaderResourceView(
                    &depth_copy,
                    Some(&D3D11_SHADER_RESOURCE_VIEW_DESC {
                        Format: srv_fmt,
                        ViewDimension: D3D11_SRV_DIMENSION_TEXTURE2D,
                        Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                            Texture2D: D3D11_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1 },
                        },
                    }),
                    Some(&mut depth_srv),
                )
                .unwrap();
            let depth_srv = depth_srv.unwrap();

            let mut staging = None;
            device
                .CreateTexture2D(
                    &D3D11_TEXTURE2D_DESC {
                        Width: color_size,
                        Height: color_size,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                        Usage: D3D11_USAGE_STAGING,
                        CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                        ..Default::default()
                    },
                    None,
                    Some(&mut staging),
                )
                .unwrap();
            let staging = staging.unwrap();

            let proj: M4 = [[1.5, 0.0, 0.0, 0.0], [0.0, 1.5, 0.0, 0.0], [0.0, 0.0, 0.00012, 0.20], [0.0, 0.0, -1.0, 0.0]];
            let mut constants =
                ParticleConstants { pos_radius: [[0.0; 4]; MAX_PARTICLES], meta: [[0.0; 4]; MAX_PARTICLES] };
            constants.pos_radius[0] = [0.0, 0.0, -10.0, 1.2];
            constants.meta[0] = [0.25, 0.5, 0.44, 0.9];

            let read_center_alpha = |ctx: &ID3D11DeviceContext| -> u8 {
                ctx.CopyResource(&staging, &color_tex);
                let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
                ctx.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped)).unwrap();
                let row = (color_size / 2) as usize * mapped.RowPitch as usize;
                let px = std::slice::from_raw_parts(
                    (mapped.pData as *const u8).add(row + (color_size / 2) as usize * 4),
                    4,
                );
                let alpha = px[3];
                ctx.Unmap(&staging, 0);
                alpha
            };

            let probe = ProbeCoords {
                coords: [[128, 4, 0, 0], [4, 4, 0, 0], [128, 250, 0, 0], [128, 128, 0, 0]],
            };

            // Case 1: ETS2 real MinDepth=0.01..MaxDepth=1.0!
            // Smoke at 24.3 m: wheel depth = 0.01 + 0.99 * ((0.20 - 0.00012*24.3)/24.3) = 0.01803 -> VISIBLE!
            constants.pos_radius[0] = [0.0, 0.0, -24.3, 1.2];
            context.ClearRenderTargetView(&rtv, &[0.0, 0.0, 0.0, 0.0]);
            context.ClearDepthStencilView(&dsv, D3D11_CLEAR_DEPTH.0 as u32, 0.01803, 0);
            context.CopyResource(&depth_copy, &depth_tex);
            drawing
                .render_into(
                    &context,
                    &rtv,
                    color_size,
                    color_size,
                    &proj,
                    &constants,
                    1,
                    Some((&depth_srv, depth_size, depth_size, 0.01, 1.0)),
                    1,
                    Some(probe),
                    1,
                )
                .unwrap();
            drawing.poll_probe(&context, 1, true);
            assert!((drawing.probe_samples.unwrap()[0] - 0.01803).abs() < 1e-4);
            let wheel_alpha = read_center_alpha(&context);
            assert!(wheel_alpha > 20, "smoke at 24.3 m must be visible at wheel depth 0.01803 with MinDepth=0.01 (got {wheel_alpha})");

            // Case 2: Sky cleared to 0.0 (< MinDepth 0.01) -> smoke MUST be visible!
            context.ClearRenderTargetView(&rtv, &[0.0, 0.0, 0.0, 0.0]);
            context.ClearDepthStencilView(&dsv, D3D11_CLEAR_DEPTH.0 as u32, 0.0, 0);
            context.CopyResource(&depth_copy, &depth_tex);
            drawing
                .render_into(
                    &context,
                    &rtv,
                    color_size,
                    color_size,
                    &proj,
                    &constants,
                    1,
                    Some((&depth_srv, depth_size, depth_size, 0.01, 1.0)),
                    1,
                    None,
                    2,
                )
                .unwrap();
            assert!(read_center_alpha(&context) > 20, "smoke must draw visibly against 0.0 sky");

            // Case 3: Closer truck cab / rear tailgate / AI traffic at 20.3 m (depth = 0.01963) -> 100% OCCLUDED!
            context.ClearRenderTargetView(&rtv, &[0.0, 0.0, 0.0, 0.0]);
            context.ClearDepthStencilView(&dsv, D3D11_CLEAR_DEPTH.0 as u32, 0.01963, 0);
            context.CopyResource(&depth_copy, &depth_tex);
            drawing
                .render_into(
                    &context,
                    &rtv,
                    color_size,
                    color_size,
                    &proj,
                    &constants,
                    1,
                    Some((&depth_srv, depth_size, depth_size, 0.01, 1.0)),
                    1,
                    None,
                    3,
                )
                .unwrap();
            assert_eq!(read_center_alpha(&context), 0, "smoke at 24.3 m behind cab/traffic at 20.3 m must be occluded");

            // Case 4: Distant hill at 200 m (depth = 0.01087) -> smoke at 24.3 m MUST be visible!
            context.ClearRenderTargetView(&rtv, &[0.0, 0.0, 0.0, 0.0]);
            context.ClearDepthStencilView(&dsv, D3D11_CLEAR_DEPTH.0 as u32, 0.01087, 0);
            context.CopyResource(&depth_copy, &depth_tex);
            drawing
                .render_into(
                    &context,
                    &rtv,
                    color_size,
                    color_size,
                    &proj,
                    &constants,
                    1,
                    Some((&depth_srv, depth_size, depth_size, 0.01, 1.0)),
                    1,
                    None,
                    4,
                )
                .unwrap();
            assert!(read_center_alpha(&context) > 20, "smoke at 24.3 m must be visible in front of 200 m hill");
        }
    }

    #[test]
    fn cab_inv_matrix_inverts_cab_suspension_displacement_and_rotation() {
        let pivot = [0.0f32, 1.15, -1.35];
        let offset = [0.04f32, -0.08, 0.03];
        let rot = [0.005f32, -0.025, 0.018]; // heading, pitch, roll in SCS turns
        let p_rest = [1.18f32, 2.25, -2.10];

        // Forward: p_chassis = pivot + offset + R_cab * (p_rest - pivot)
        let rel = [p_rest[0] - pivot[0], p_rest[1] - pivot[1], p_rest[2] - pivot[2]];
        let rotated = rotate_to_world(rot[0], rot[1], rot[2], rel);
        let p_chassis = [
            pivot[0] + offset[0] + rotated[0] as f32,
            pivot[1] + offset[1] + rotated[1] as f32,
            pivot[2] + offset[2] + rotated[2] as f32,
        ];

        // Inverse via cab_inv_matrix must recover p_rest identically!
        let m = cab_inv_matrix(pivot, offset, rot);
        let recovered: [f32; 3] = std::array::from_fn(|r| {
            m[r][0] * p_chassis[0] + m[r][1] * p_chassis[1] + m[r][2] * p_chassis[2] + m[r][3]
        });
        for i in 0..3 {
            assert!(
                (recovered[i] - p_rest[i]).abs() < 1e-4,
                "axis {i}: expected {}, got {}",
                p_rest[i],
                recovered[i]
            );
        }
    }

    #[test]
    fn unit_mv_cost_prefers_high_vote_chassis_origin_over_stray_subpivot_at_speed() {
        let id_m4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
        let id_m3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        // True chassis origin: 36 draws, 0.35 m residual longitudinal lag during hard braking at 90 km/h (25 m/s).
        let chassis = UnitMvEntry {
            votes: 36,
            mv: id_m4,
            view_rot: id_m3,
            proj: id_m4,
            cam_imp: [0.0; 3],
            lat_vert_sq: 0.002,
            ez_raw: 0.35,
            ez_pred: 0.35,
            rank_sq: 0.002 + 0.20 * 0.35 * 0.35,
        };
        // Stray 1-vote bumper/fifth-wheel sub-pivot that happens to cancel the exact 0.35 m lag on this frame.
        let stray_subpivot = UnitMvEntry {
            votes: 1,
            mv: id_m4,
            view_rot: id_m3,
            proj: id_m4,
            cam_imp: [0.0; 3],
            lat_vert_sq: 0.0,
            ez_raw: 0.0,
            ez_pred: 0.0,
            rank_sq: 0.0,
        };
        assert!(
            unit_mv_cost(&chassis, 25.0) < unit_mv_cost(&stray_subpivot, 25.0),
            "36-vote chassis origin ({:.4}) must beat 1-vote stray sub-pivot ({:.4}) at highway speed",
            unit_mv_cost(&chassis, 25.0),
            unit_mv_cost(&stray_subpivot, 25.0),
        );
    }

    #[test]
    fn unit_lock_beats_rotated_gas_station_prefab_in_take_camera() {
        let proj = [[1.5, 0.0, 0.0, 0.0], [0.0, 2.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.1], [0.0, 0.0, -1.0, 0.0]];
        let id_m4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
        let true_rot = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        // Rotated city gas station prefab (90° yaw).
        let prefab_rot = [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]];

        let _turn = CAMERA_VOTES_TEST.lock().unwrap_or_else(|e| e.into_inner());
        WORLD_VOTES.lock().unwrap().clear();
        VEHICLE_VOTES.lock().unwrap().clear();
        clear_unit_mvs();
        *LAST_CAMERA.lock().unwrap() = None;

        // 300 prefab meshes flood both WORLD_VOTES and VEHICLE_VOTES at 90° yaw.
        WORLD_VOTES.lock().unwrap().insert(rot_key(&prefab_rot, 200.0), (300, prefab_rot, proj));
        VEHICLE_VOTES.lock().unwrap().insert(rot_key(&prefab_rot, 100.0), (80, prefab_rot, proj));
        // Only 10 verified truck chassis draws match both 3D position and orientation in UNIT_MV_VOTES.
        UNIT_MV_VOTES.lock().unwrap()[0].insert(
            [0, 0, -100],
            UnitMvEntry {
                votes: 10,
                mv: id_m4,
                view_rot: true_rot,
                proj,
                cam_imp: [0.0; 3],
                lat_vert_sq: 0.001,
                ez_raw: 0.0,
                ez_pred: 0.0,
                rank_sq: 0.001,
            },
        );

        let pick = take_camera(100).expect("camera picked");
        assert_eq!(pick.source, "unit_lock");
        assert!(rot_close(&pick.rot, &true_rot, 1e-3), "must pick true truck camera, not rotated prefab");
        let (mvs, _, _) = take_unit_mvs(&pick.rot, 0.0);
        assert!(mvs[0].is_some(), "truck unit must lock cleanly inside rotated gas station prefab");
    }

    /// In the shop's room the camera is the very one its models are drawn with.
    #[test]
    fn the_room_tells_the_pictures_own_camera() {
        let (room, cam) = ([-273_388.9, 80.0, -21_067.3], [-273_386.4, 81.62, -21_068.1]);
        let rot = crate::hose_draw::view_of(2.1, -0.3);
        let t: [f32; 3] = std::array::from_fn(|r| (0..3).map(|i| f64::from(rot[r][i]) * (room[i] - cam[i])).sum::<f64>() as f32);
        let at = scene_capture::seen_from(room, &rot, t);
        assert!((0..3).all(|i| (at[i] - cam[i]).abs() < 1e-4), "{at:?}");
        let proj = [[1.5, 0.0, 0.0, 0.0], [0.0, 2.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.1], [0.0, 0.0, -1.0, 0.0]];
        let _turn = CAMERA_VOTES_TEST.lock().unwrap_or_else(|e| e.into_inner());
        *scene_capture::ROOM_SEEN.lock().unwrap() = Some((0.0, rot, proj, at));
        let pick = take_camera(100).expect("camera picked");
        assert!(pick.source == "room" && pick.at == Some(at) && rot_close(&pick.rot, &rot, 1e-6));
        assert!(take_camera(200).is_none_or(|pick| pick.at.is_none()));
        *LAST_CAMERA.lock().unwrap() = None;
    }

    /// On foot with the truck out of the picture, a building askew isn't the camera, however many its meshes, even
    /// after it was once; and none near the walking one leaves the walking one's.
    #[test]
    fn on_foot_a_building_askew_is_not_the_camera() {
        let proj = [[1.5, 0.0, 0.0, 0.0], [0.0, 2.0, 0.0, 0.0], [0.0, 0.0, 0.0, 0.1], [0.0, 0.0, -1.0, 0.0]];
        let [walking, seen, askew] = [0.50, 0.53, 1.4].map(|yaw| crate::hose_draw::view_of(yaw, -0.1));
        let _turn = CAMERA_VOTES_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let vote = |count, rot: M3| WORLD_VOTES.lock().unwrap().insert(rot_key(&rot, 200.0), (count, rot, proj));
        WORLD_VOTES.lock().unwrap().clear();
        VEHICLE_VOTES.lock().unwrap().clear();
        clear_unit_mvs();
        *LAST_CAMERA.lock().unwrap() = Some((askew, proj, 99));
        vote(300, askew);
        vote(4, seen);
        let pick = take_camera_near(100, Some(walking)).expect("camera picked");
        assert!(pick.source == "walking" && rot_close(&pick.rot, &seen, 1e-4));
        *LAST_CAMERA.lock().unwrap() = Some((askew, proj, 100));
        vote(300, askew);
        assert!(take_camera_near(101, Some(walking)).is_none());
        // (As it went before.)
        vote(300, askew);
        assert!(rot_close(&take_camera_near(102, None).unwrap().rot, &askew, 1e-4));
        *LAST_CAMERA.lock().unwrap() = None;
    }
}
