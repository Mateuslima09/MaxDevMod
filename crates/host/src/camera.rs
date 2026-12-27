//! Whether the game's camera is outside the cab, for YouTube's sound to come muffled through it.
//!
//! The SDK doesn't say which camera is on. But with the camera in the cab, the game draws its screen's
//! picture every frame, wherever the player looks (even back to the bed): the plugin sees WestPlay's screen
//! texture used ([`westplay_shared::PluginBlock::screen_frame`] moving on with the game's frames). From
//! outside, it isn't drawn: a few frames without it, and the camera is out (as quick as the game's cut from
//! one camera to another). Probed in the game 2026-10-14.
//!
//! WestPlay's tablet isn't such a screen: the game draws it with the cab's models, and leaves it out as the
//! player looks away from it, the camera still in the cab (owner 2026-10-25: the music muffled as the head turned
//! in the interior). So the cab's dashboard is drawn with a mark of WestPlay's in it too
//! (`westplay_shared::CAB_MARK_WIDTH`), drawn as the GPS screens are: the cab is drawn when either was, last.
//!
//! How far out it is: the plugin reads the camera's world position from the game; its distance from the
//! driver's head, where the SDK puts it in the truck (where the cab turns, plus the head in the cab), the
//! truck turned and moved as it is now. (Not learnt from the camera while it's in the cab: the screen is
//! drawn now and then with the camera outside too, from some angles through the windows.)

/// How many game frames in a row the cab's screen goes undrawn before the camera counts as outside (a frame
/// or two may pass without it in the cab as well).
pub const OUTSIDE_AFTER_FRAMES: u64 = 4;

/// Distance (metres) from the driver's head past which the camera is physically outside the cab regardless of whether
/// a screen or floating screen drew a frame (e.g. seen through the cab windows or an outside-camera false positive).
pub const OUTSIDE_DISTANCE_M: f64 = 1.4;

/// How long one sign alone of the camera outside (the cab undrawn, or the camera far from the head) must last to count,
/// when the other says it's in. As the game hitches, the truck's place and the camera's are read a frame or more
/// apart (over a metre, driving) or the cab goes a few frames undrawn: the camera was out and back in dozens of times
/// in seconds, and the music fell at once and rose slowly each time (owner 2026-12-25: "ele dá uma baixada").
pub const ONE_SIGN_LASTS: std::time::Duration = std::time::Duration::from_millis(600);

/// How long the cab's screen goes undrawn, the game running, before WestPlay's screen counts as out of view
/// ([`Unseen`]).
pub const UNSEEN_AFTER: std::time::Duration = std::time::Duration::from_secs(1);

/// Whether WestPlay's screen is out of view: the game running and the cab not drawn for [`UNSEEN_AFTER`] (the
/// camera outside the cab, the player on foot, the game's menu). Its page then holds its map and animations still
/// and nothing is sent to the game: the game's own frames go short on a laptop's GPU (owner 2026-11-06, an
/// RTX 2050 at 100%, 45 W and 87 °C, the game from 60 to 40 fps; the screen sent 30 frames a second, unseen).
/// In view again at once, as soon as it's drawn. In the cab it's always in view: the game draws the screen every
/// frame there, wherever the player looks.
#[derive(Default)]
pub struct Unseen {
    undrawn_since: Option<std::time::Instant>,
}

impl Unseen {
    /// Whether the screen is out of view now: `running`, the game connected; `drawn`, the cab drawn in its
    /// last frames ([`drawn`]).
    pub fn update(&mut self, running: bool, drawn: bool, now: std::time::Instant) -> bool {
        if !running || drawn {
            self.undrawn_since = None;
            return false;
        }
        let since = *self.undrawn_since.get_or_insert(now);
        now.duration_since(since) >= UNSEEN_AFTER
    }
}

#[derive(Default)]
pub struct Camera {
    truck: String,
    frame: u64,
    /// Whether the screen has been seen drawn in this truck.
    seen: bool,
    /// The answer last given: kept while the game is paused.
    outside: bool,
    /// Since when one sign alone says it's outside ([`ONE_SIGN_LASTS`]).
    one_sign_since: Option<std::time::Instant>,
}

impl Camera {
    /// Whether the camera is outside the cab now: in this truck (its SDK id) the cab was drawn before but not in
    /// the last frames (`screen_frame`: the game frame its screen or its mark was last drawn in, [`drawn_frame`];
    /// `game_frame`: the game's frame now), while it would be (the electrics on). A truck with neither never
    /// counts as outside. While the game is paused, what it draws says nothing of the camera: its menu hides the
    /// cab, and switching between its menus can draw the cab with the camera outside (a player's video,
    /// 2026-10-28: the music came clear for a moment, as if in the cab). So the camera stays where it was as the
    /// game paused (owner 2026-10-26: outside, the music came clear as it paused) until the game runs again.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn outside(&mut self, truck: &str, screen_frame: u64, game_frame: u64, electrics: bool, paused: bool) -> bool {
        self.outside_or_far(truck, screen_frame, game_frame, electrics, paused, None, std::time::Instant::now())
    }

    /// Same as [`Self::outside`], also treating the camera as outside when `far_from_head` is true (camera world
    /// position farther than [`OUTSIDE_DISTANCE_M`] from the driver's head; `None`: not known), while still preserving
    /// the pre-pause state while `paused` is true. Out at once when both signs say so (or the camera's place isn't
    /// known); by one alone, once it has lasted [`ONE_SIGN_LASTS`]. In at once.
    pub fn outside_or_far(
        &mut self,
        truck: &str,
        screen_frame: u64,
        game_frame: u64,
        electrics: bool,
        paused: bool,
        far_from_head: Option<bool>,
        now: std::time::Instant,
    ) -> bool {
        if self.truck != truck {
            self.truck = truck.to_owned();
            self.seen = false;
            self.frame = screen_frame;
            self.outside = false;
            self.one_sign_since = None;
        }
        if screen_frame != self.frame {
            self.frame = screen_frame;
            self.seen = true;
        }
        let undrawn = game_frame.saturating_sub(screen_frame) > OUTSIDE_AFTER_FRAMES;
        if !paused {
            let undrawn = self.seen && electrics && undrawn;
            let one_sign = far_from_head.is_some_and(|far| far != undrawn);
            self.outside = if one_sign && !self.outside {
                now.duration_since(*self.one_sign_since.get_or_insert(now)) >= ONE_SIGN_LASTS
            } else {
                undrawn || far_from_head == Some(true)
            };
            if !one_sign {
                self.one_sign_since = None;
            }
        }
        self.outside
    }

    /// Whether the camera's known world position is farther than [`OUTSIDE_DISTANCE_M`] from the head on the seat sat
    /// on: the driver's, moved by `seat` (metres, cab space, `PluginBlock::seat_offset`: 0 at the wheel). Measured
    /// from the driver's head alone, the passenger's seat in a wide cab (some 1.5 m across) counted as outside, the
    /// cab's music muffled there (owner 2026-12-20). A `seat` that isn't of a cab's size is left out.
    pub fn is_far_from_head(telemetry: &westplay_shared::Telemetry, seat: [f32; 3]) -> bool {
        if !telemetry.camera_known || (telemetry.x == 0.0 && telemetry.y == 0.0 && telemetry.z == 0.0) {
            return false;
        }
        let seat = if seat.iter().all(|v| v.is_finite() && v.abs() <= 3.0) { seat } else { [0.0; 3] };
        Self::distance_from(telemetry, seat).is_some_and(|d| d > OUTSIDE_DISTANCE_M)
    }

    /// With the camera outside, how far it is from the driver's head (metres); `None` with it inside, or the
    /// camera not known (the plugin couldn't find it in the game).
    pub fn distance(telemetry: &westplay_shared::Telemetry, outside: bool) -> Option<f64> {
        if !outside {
            return None;
        }
        Self::distance_from(telemetry, [0.0; 3])
    }

    /// The camera's distance from the driver's head moved by `seat` (metres, cab space), if the camera is known.
    fn distance_from(telemetry: &westplay_shared::Telemetry, seat: [f32; 3]) -> Option<f64> {
        if !telemetry.camera_known {
            return None;
        }
        let truck = Pose::of(telemetry);
        let camera = [telemetry.camera_x as f64, telemetry.camera_y as f64, telemetry.camera_z as f64];
        let head = [
            telemetry.cabin_x as f64 + telemetry.head_x as f64 + seat[0] as f64,
            telemetry.cabin_y as f64 + telemetry.head_y as f64 + seat[1] as f64,
            telemetry.cabin_z as f64 + telemetry.head_z as f64 + seat[2] as f64,
        ];
        let seat = truck.to_world(head);
        Some(camera.iter().zip(seat).map(|(c, s)| (c - s).powi(2)).sum::<f64>().sqrt())
    }

    /// Camera's lateral position in the truck's local space (metres; negative = left/driver side, positive = right
    /// side), or `None` when camera world position is unavailable.
    pub fn local_x(telemetry: &westplay_shared::Telemetry) -> Option<f64> {
        if !telemetry.camera_known {
            return None;
        }
        let truck = Pose::of(telemetry);
        let camera = [telemetry.camera_x as f64, telemetry.camera_y as f64, telemetry.camera_z as f64];
        let local = truck.to_truck(camera);
        local[0].is_finite().then_some(local[0])
    }

    /// The camera in the cab's space (metres, from the cab's pivot, as the driver's head is told), if it's known:
    /// where the cab's music is heard from outside it.
    pub fn in_cab(telemetry: &westplay_shared::Telemetry) -> Option<[f64; 3]> {
        if !telemetry.camera_known {
            return None;
        }
        let camera = [telemetry.camera_x as f64, telemetry.camera_y as f64, telemetry.camera_z as f64];
        let local = Pose::of(telemetry).to_truck(camera);
        let at = [
            local[0] - telemetry.cabin_x as f64,
            local[1] - telemetry.cabin_y as f64,
            local[2] - telemetry.cabin_z as f64,
        ];
        at.iter().all(|v| v.is_finite()).then_some(at)
    }
}

/// Computes the effective exterior acoustic window openness (`0.0` = closed .. `1.0` = fully open) from the truck's
/// left and right window positions (`0.0..=1.0`) and the listener's lateral side relative to the cab (`cam_local_x`:
/// `< 0` left side, `> 0` right side, `None` = centered).
///
/// Standing on the same side as an open window transmits 100% of its openness; standing on the opposite side still
/// lets ~45% leak around the cab; opening both windows increases openness smoothly from front, rear, and sides.
pub fn effective_window_open(left: f32, right: f32, cam_local_x: Option<f64>) -> f32 {
    let l = if left.is_finite() { left.clamp(0.0, 1.0) } else { 0.0 };
    let r = if right.is_finite() { right.clamp(0.0, 1.0) } else { 0.0 };
    if l <= 0.001 && r <= 0.001 {
        return 0.0;
    }
    let side = cam_local_x.map_or(0.0f32, |x| (x / 1.5).clamp(-1.0, 1.0) as f32);
    let w_left = 0.725 - 0.275 * side; // 1.0 on left side, 0.725 center, 0.45 on right side
    let w_right = 0.725 + 0.275 * side; // 0.45 on left side, 0.725 center, 1.0 on right side
    let a = l * w_left;
    let b = r * w_right;
    let primary = a.max(b);
    let secondary = a.min(b);
    (primary + secondary * 0.35).clamp(0.0, 1.0)
}

/// While the game is paused: whether its menu has gone, the still picture shown before the truck moves on.
/// The game says it runs again only some 1.5 s after its menu goes (measured 2026-10-21: Esc, the cab drawn
/// again half a second later, the game running 1.5 s after that); the music should be back as the picture is
/// (owner 2026-10-21). With the camera in the cab, the menu hides the cab (its screen not drawn for a few
/// frames) and its going shows it again; drawn again after being hidden in this pause, the menu has gone.
/// Opened again, it hasn't. With the camera outside, never: the music then waits for the game to run again
/// (the cab can be drawn with it outside, switching between the game's menus: a player's video, 2026-10-28).
#[derive(Default)]
pub struct MenuGone {
    hidden: bool,
    gone: bool,
}

impl MenuGone {
    /// Whether the menu has gone now (`paused`: the game's; `drawn`: the cab's screen drawn in the last frames;
    /// `outside`: the camera, as [`Camera::outside`] holds it through the pause).
    pub fn update(&mut self, paused: bool, drawn: bool, outside: bool) -> bool {
        if !paused {
            *self = Self::default();
        } else if outside {
            self.gone = false;
        } else if !drawn {
            (self.hidden, self.gone) = (true, false);
        } else if self.hidden {
            self.gone = true;
        }
        self.gone
    }
}

/// The game frame the cab was last drawn in: WestPlay's screen's (`screen_frame`) or its mark's (`cab_frame`),
/// whichever was later.
pub fn drawn_frame(screen_frame: u64, cab_frame: u64) -> u64 {
    screen_frame.max(cab_frame)
}

/// Whether the cab's screen was drawn in the last frames (see [`OUTSIDE_AFTER_FRAMES`]).
pub fn drawn(screen_frame: u64, game_frame: u64) -> bool {
    game_frame.saturating_sub(screen_frame) <= OUTSIDE_AFTER_FRAMES
}

/// The truck's place and turn in the world (the SDK's: heading round the up axis, counterclockwise seen from
/// above, 0 forward, which is -z; pitch up; roll counterclockwise looking forward; all in turns).
struct Pose {
    at: [f64; 3],
    heading: f64,
    pitch: f64,
    roll: f64,
}

impl Pose {
    fn of(telemetry: &westplay_shared::Telemetry) -> Self {
        let turn = |t: f32| t as f64 * std::f64::consts::TAU;
        Self {
            at: [telemetry.x, telemetry.y, telemetry.z],
            heading: turn(telemetry.heading),
            pitch: turn(telemetry.pitch),
            roll: turn(telemetry.roll),
        }
    }

    /// A point of the truck (its own space: x right, y up, z back) in the world: rolled, pitched, headed,
    /// moved to it.
    fn to_world(&self, [x, y, z]: [f64; 3]) -> [f64; 3] {
        let (x, y) = (x * self.roll.cos() - y * self.roll.sin(), x * self.roll.sin() + y * self.roll.cos());
        let (y, z) = (y * self.pitch.cos() - z * self.pitch.sin(), y * self.pitch.sin() + z * self.pitch.cos());
        let (x, z) =
            (x * self.heading.cos() + z * self.heading.sin(), -x * self.heading.sin() + z * self.heading.cos());
        [x + self.at[0], y + self.at[1], z + self.at[2]]
    }

    /// A point in the world in the truck's own space: [`Pose::to_world`] undone.
    fn to_truck(&self, point: [f64; 3]) -> [f64; 3] {
        let [x, y, z] = [point[0] - self.at[0], point[1] - self.at[1], point[2] - self.at[2]];
        let (x, z) = (x * self.heading.cos() - z * self.heading.sin(), x * self.heading.sin() + z * self.heading.cos());
        let (y, z) = (y * self.pitch.cos() + z * self.pitch.sin(), -y * self.pitch.sin() + z * self.pitch.cos());
        let (x, y) = (x * self.roll.cos() + y * self.roll.sin(), -x * self.roll.sin() + y * self.roll.cos());
        [x, y, z]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_screen_is_out_of_view_a_second_after_the_cab_stops_being_drawn() {
        let start = std::time::Instant::now();
        let at = |ms: u64| start + std::time::Duration::from_millis(ms);
        let mut unseen = Unseen::default();
        // In the cab: in view.
        assert!(!unseen.update(true, true, at(0)));
        // Out of the cab: still in view for a second (a cut between cameras, a frame or two without it).
        assert!(!unseen.update(true, false, at(10)));
        assert!(!unseen.update(true, false, at(900)));
        assert!(unseen.update(true, false, at(1010)));
        assert!(unseen.update(true, false, at(5000)));
        // Back in the cab: in view at once, and the second counted again from the next time.
        assert!(!unseen.update(true, true, at(5010)));
        assert!(!unseen.update(true, false, at(5020)));
        assert!(!unseen.update(true, false, at(5900)));
        // No game: always in view (the page as it is, nothing held).
        assert!(!unseen.update(false, false, at(9000)));
        assert!(!unseen.update(false, false, at(20000)));
    }

    #[test]
    fn the_menu_has_gone_once_the_cab_shows_again_in_its_pause() {
        let mut menu = MenuGone::default();
        // Paused: the cab still drawn a moment, then hidden by the menu.
        assert!(!menu.update(true, true, false));
        assert!(!menu.update(true, false, false));
        // The menu goes: the cab drawn again, the game still paused.
        assert!(menu.update(true, true, false));
        // Opened again before the game ran: not gone.
        assert!(!menu.update(true, false, false));
        assert!(menu.update(true, true, false));
        // The game runs: over.
        assert!(!menu.update(false, true, false));
        // Paused with the camera outside: the cab undrawn, and drawn again as the game switches between its
        // menus (a player's video, 2026-10-28): never gone.
        assert!(!menu.update(true, false, true));
        assert!(!menu.update(true, true, true));
        assert!(!menu.update(true, false, true));
        assert!(!menu.update(true, true, true));
    }

    fn close(a: [f64; 3], b: [f64; 3]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6)
    }

    #[test]
    fn turns_a_trucks_point_into_the_world_as_the_sdk_turns_it_and_back() {
        // Heading a quarter turn: forward (-z) is to the left (-x), as the SDK says.
        let left = Pose { at: [0.0; 3], heading: std::f64::consts::FRAC_PI_2, pitch: 0.0, roll: 0.0 };
        assert!(close(left.to_world([0.0, 0.0, -1.0]), [-1.0, 0.0, 0.0]));
        // Pitched up: forward rises.
        let up = Pose { at: [0.0; 3], heading: 0.0, pitch: 0.3, roll: 0.0 };
        let forward = up.to_world([0.0, 0.0, -1.0]);
        assert!(forward[1] > 0.29 && forward[2] < -0.9);
        // Any pose: there and back is where it started.
        let pose = Pose { at: [25825.7, 19.5, 57950.0], heading: 2.1, pitch: -0.05, roll: 0.02 };
        let point = [-0.7, 2.6, -1.9];
        assert!(close(pose.to_truck(pose.to_world(point)), point));
    }

    #[test]
    fn finds_the_camera_in_the_cabs_space_whichever_way_the_truck_faces() {
        // The cab's pivot 1.02 m up and 2.59 m ahead; the player 3 m to the truck's left, 1.5 m behind the pivot.
        let mut telemetry = westplay_shared::Telemetry {
            x: 1000.0,
            z: 2000.0,
            heading: 0.687,
            camera_known: true,
            cabin_y: 1.02,
            cabin_z: -2.59,
            ..Default::default()
        };
        let world = Pose::of(&telemetry).to_world([-3.0, 1.72, -1.09]).map(|v| v as f32);
        [telemetry.camera_x, telemetry.camera_y, telemetry.camera_z] = world;
        let at = Camera::in_cab(&telemetry).unwrap();
        // The camera's place comes as the game's f32 (a few hundredths of a millimetre off, a thousand metres out).
        assert!(at.iter().zip([-3.0, 0.7, 1.5]).all(|(a, b)| (a - b).abs() < 1e-4), "{at:?}");
        telemetry.camera_known = false;
        assert_eq!(Camera::in_cab(&telemetry), None);
    }

    #[test]
    fn the_passengers_seat_of_a_wide_cab_is_in_the_cab_from_either_side() {
        // A wide cab (owner 2026-12-20: on the passenger's seat the music came as from outside): the driver's head
        // 0.8 m left of the middle, the passenger's 0.8 m right, 1.6 m across.
        for driver_x in [-0.8f32, 0.8] {
            let mut telemetry = westplay_shared::Telemetry {
                x: 1000.0,
                z: 2000.0,
                heading: 0.31,
                camera_known: true,
                cabin_y: 1.02,
                cabin_z: -2.59,
                head_x: driver_x,
                head_y: 1.66,
                head_z: 0.78,
                ..Default::default()
            };
            let place = |telemetry: &mut westplay_shared::Telemetry, cab: [f64; 3]| {
                let truck = [cab[0], cab[1] + 1.02, cab[2] - 2.59];
                let world = Pose::of(telemetry).to_world(truck).map(|v| v as f32);
                [telemetry.camera_x, telemetry.camera_y, telemetry.camera_z] = world;
            };
            let passenger = [-2.0 * driver_x, 0.0, 0.0];
            place(&mut telemetry, [-driver_x as f64, 1.66, 0.78]);
            // Measured from the wheel it's too far: from the seat sat on, it's in.
            assert!(Camera::is_far_from_head(&telemetry, [0.0; 3]));
            assert!(!Camera::is_far_from_head(&telemetry, passenger));
            // At the wheel, nothing changes.
            place(&mut telemetry, [driver_x as f64, 1.66, 0.78]);
            assert!(!Camera::is_far_from_head(&telemetry, [0.0; 3]));
            // A camera really outside is still out, whichever seat was sat on; a seat not of a cab's size is the
            // wheel's.
            place(&mut telemetry, [-driver_x as f64 * 3.0, 1.66, 4.0]);
            assert!(Camera::is_far_from_head(&telemetry, passenger));
            place(&mut telemetry, [-driver_x as f64, 1.66, 0.78]);
            assert!(Camera::is_far_from_head(&telemetry, [f32::NAN, 0.0, 0.0]));
            assert!(Camera::is_far_from_head(&telemetry, [50.0, 0.0, 0.0]));
        }
    }

    #[test]
    fn measures_the_cameras_distance_from_the_drivers_head_as_the_truck_turns() {
        // The DAF, as the game had it: the cab turning at (0, 1.02, -2.59), the head at (-0.72, 1.66, 0.78)
        // in the cab: in the truck, 0.72 m left, 2.68 m up, 1.81 m forward (where the camera was, in the cab).
        let mut telemetry = westplay_shared::Telemetry {
            x: 1000.0,
            z: 2000.0,
            heading: 0.687,
            camera_known: true,
            cabin_y: 1.02,
            cabin_z: -2.59,
            head_x: -0.72,
            head_y: 1.66,
            head_z: 0.78,
            ..Default::default()
        };
        // The chase camera 15 m behind and up, as probed: about 15 m from the head.
        let at = |telemetry: &westplay_shared::Telemetry, point: [f64; 3]| {
            Pose::of(telemetry).to_world(point).map(|v| v as f32)
        };
        [telemetry.camera_x, telemetry.camera_y, telemetry.camera_z] = at(&telemetry, [0.0, 6.13, 12.77]);
        let far = Camera::distance(&telemetry, true).unwrap();
        assert!((far - 15.0).abs() < 0.1, "{far}");
        // Zoomed in: nearer.
        [telemetry.camera_x, telemetry.camera_y, telemetry.camera_z] = at(&telemetry, [0.0, 3.66, 5.16]);
        let near = Camera::distance(&telemetry, true).unwrap();
        assert!(near < far && (near - 7.1).abs() < 0.1, "{near}");
        // The truck turned a quarter and moved on, the camera in front of the cab, as near: as near.
        telemetry.heading += 0.25;
        telemetry.x += 30.0;
        [telemetry.camera_x, telemetry.camera_y, telemetry.camera_z] = at(&telemetry, [-0.72, 2.68, -8.91]);
        let front = Camera::distance(&telemetry, true).unwrap();
        assert!((front - 7.1).abs() < 0.1, "{front}");
        // The camera in the cab, or not known: no distance.
        assert_eq!(Camera::distance(&telemetry, false), None);
        telemetry.camera_known = false;
        assert_eq!(Camera::distance(&telemetry, true), None);
    }

    const S: &str = "vehicle.scania.s_2016";

    /// The camera seen every game frame for `frames` frames, the screen drawn in each (or not); whether it
    /// ended outside.
    fn watch(camera: &mut Camera, game: &mut u64, screen: &mut u64, frames: u64, drawn: bool) -> bool {
        let mut outside = false;
        for _ in 0..frames {
            *game += 1;
            if drawn {
                *screen = *game;
            }
            outside = camera.outside(S, *screen, *game, true, false);
        }
        outside
    }

    #[test]
    fn is_outside_a_few_frames_after_the_cabs_screen_goes_undrawn_and_inside_as_soon_as_its_drawn() {
        let (mut camera, mut game, mut screen) = (Camera::default(), 100, 0);
        assert!(!watch(&mut camera, &mut game, &mut screen, 120, true));
        // Out: not on the first frames, then for as long as it lasts.
        assert!(!watch(&mut camera, &mut game, &mut screen, OUTSIDE_AFTER_FRAMES, false));
        assert!(watch(&mut camera, &mut game, &mut screen, 1, false));
        assert!(watch(&mut camera, &mut game, &mut screen, 300, false));
        // Back in: the first frame drawn.
        assert!(!watch(&mut camera, &mut game, &mut screen, 1, true));
        // A frame or two without it, in the cab: still in.
        assert!(!watch(&mut camera, &mut game, &mut screen, 2, false));
    }

    #[test]
    fn is_in_the_cab_while_its_mark_is_drawn_with_the_tablet_looked_away_from() {
        let (mut camera, mut game, mut screen, mut mark) = (Camera::default(), 100, 0, 0);
        // The tablet and the dashboard drawn: in.
        for _ in 0..60 {
            game += 1;
            (screen, mark) = (game, game);
            assert!(!camera.outside(S, drawn_frame(screen, mark), game, true, false));
        }
        // The head turned away from the tablet: the dashboard still drawn every frame, in.
        for _ in 0..300 {
            game += 1;
            mark = game;
            assert!(!camera.outside(S, drawn_frame(screen, mark), game, true, false));
        }
        // An outside camera: neither drawn, out after a few frames.
        game += OUTSIDE_AFTER_FRAMES + 1;
        assert!(camera.outside(S, drawn_frame(screen, mark), game, true, false));
    }

    #[test]
    fn stays_where_it_was_while_the_game_is_paused() {
        let (mut camera, mut game, mut screen) = (Camera::default(), 100, 0);
        // Outside, then paused: the menu up (the cab undrawn either way), still outside, however long.
        watch(&mut camera, &mut game, &mut screen, 60, true);
        assert!(watch(&mut camera, &mut game, &mut screen, 10, false));
        for _ in 0..300 {
            game += 1;
            assert!(camera.outside(S, screen, game, true, true));
        }
        // Run again: still outside.
        assert!(watch(&mut camera, &mut game, &mut screen, 1, false));
        // In the cab, then paused: the menu hides the cab, still in.
        assert!(!watch(&mut camera, &mut game, &mut screen, 60, true));
        for _ in 0..300 {
            game += 1;
            assert!(!camera.outside(S, screen, game, true, true));
        }
        // Paused outside, the cab drawn as the game switches between its menus (a player's video, 2026-10-28):
        // still outside, the whole pause.
        assert!(watch(&mut camera, &mut game, &mut screen, 10, false));
        for drawn in [true, true, false, true, false, false, true] {
            game += 1;
            if drawn {
                screen = game;
            }
            assert!(camera.outside(S, screen, game, true, true));
        }
        // Run again, the cab drawn: in, at once.
        assert!(!watch(&mut camera, &mut game, &mut screen, 1, true));
    }

    #[test]
    fn never_outside_without_the_screen_to_go_by() {
        let mut camera = Camera::default();
        // A truck with no WestPlay screen: never drawn, never outside.
        camera.outside("vehicle.man.tgx", 0, 10, true, false);
        assert!(!camera.outside("vehicle.man.tgx", 0, 500, true, false));
        // The electrics off or the game paused: the screen isn't drawn for those.
        camera.outside(S, 1, 1, true, false);
        camera.outside(S, 2, 2, true, false);
        assert!(!camera.outside(S, 2, 500, false, false));
        assert!(!camera.outside(S, 2, 500, true, true));
        assert!(camera.outside(S, 2, 500, true, false));
        // Another truck starts over: inside until its screen has been seen.
        assert!(!camera.outside("vehicle.daf.2021", 2, 900, true, false));
    }

    #[test]
    fn stays_outside_when_camera_is_far_from_head_even_if_cab_frame_bumps() {
        let mut camera = Camera::default();
        let start = std::time::Instant::now();
        // Inside the cab: not far, cab drawn -> inside.
        assert!(!camera.outside_or_far(S, 9, 9, true, false, Some(false), start));
        assert!(!camera.outside_or_far(S, 10, 10, true, false, Some(false), start));
        // Outside camera: far from the head and the cab undrawn -> outside at once.
        assert!(camera.outside_or_far(S, 10, 20, true, false, Some(true), start));
        // A floating screen or a draw through the window bumps screen_frame -> still outside.
        assert!(camera.outside_or_far(S, 21, 21, true, false, Some(true), start));
        // Back inside the cab: near head, cab drawn -> inside again.
        assert!(!camera.outside_or_far(S, 22, 22, true, false, Some(false), start));
        // Paused while inside: stays inside even if pause menu moves the camera far away.
        assert!(!camera.outside_or_far(S, 22, 50, true, true, Some(true), start));
    }

    #[test]
    fn a_hitch_of_the_games_is_not_leaving_the_cab_but_one_sign_that_lasts_is() {
        let mut camera = Camera::default();
        let start = std::time::Instant::now();
        let at = |ms: u64| start + std::time::Duration::from_millis(ms);
        // Driving at 25 fps, the camera's place read late now and then (owner's log, 2026-12-25: out and in for
        // 50 to 300 ms, dozens of times): never out.
        for (frame, ms) in (0..200u64).map(|i| (i + 10, i * 40)) {
            let far = frame % 10 < 7;
            assert!(!camera.outside_or_far(S, frame, frame, true, false, Some(far), at(ms)), "at {ms} ms");
        }
        // Undrawn for a moment, the camera at the head: in.
        assert!(!camera.outside_or_far(S, 209, 220, true, false, Some(false), at(8000)));
        assert!(!camera.outside_or_far(S, 209, 224, true, false, Some(false), at(8300)));
        assert!(!camera.outside_or_far(S, 225, 225, true, false, Some(false), at(8340)));
        // Far for good, the cab still drawn (seen through its windows): out once it has lasted.
        assert!(!camera.outside_or_far(S, 226, 226, true, false, Some(true), at(9000)));
        assert!(camera.outside_or_far(S, 240, 240, true, false, Some(true), at(9000) + ONE_SIGN_LASTS));
        assert!(!camera.outside_or_far(S, 241, 241, true, false, Some(false), at(9700)));
        // The camera's place not known: by the cab undrawn alone, at once.
        assert!(camera.outside_or_far(S, 241, 250, true, false, None, at(9800)));
    }

    #[test]
    fn open_windows_increase_exterior_acoustics_directionally() {
        // Both closed: 0 everywhere.
        assert_eq!(effective_window_open(0.0, 0.0, Some(-2.0)), 0.0);
        assert_eq!(effective_window_open(0.0, 0.0, Some(2.0)), 0.0);
        // Standing beside the open left window: full openness (1.0); opposite side still leaks (~0.45).
        assert!((effective_window_open(1.0, 0.0, Some(-2.0)) - 1.0).abs() < 0.01);
        assert!((effective_window_open(1.0, 0.0, Some(2.0)) - 0.45).abs() < 0.01);
        // Half-open left window on left side = 0.50 (smoothly proportional).
        assert!((effective_window_open(0.5, 0.0, Some(-2.0)) - 0.5).abs() < 0.01);
        // Both windows fully open at front/rear center -> near 1.0.
        assert!(effective_window_open(1.0, 1.0, Some(0.0)) > 0.95);
    }
}
