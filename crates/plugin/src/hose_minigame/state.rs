//! State machine and data model for the 3D Hose Coupling/Uncoupling Minigame (`hose_minigame`).

use std::time::Instant;

/// The three individual trailer lines modeled in the minigame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum HoseKind {
    /// Red pneumatic emergency / supply line.
    Red = 0,
    /// Yellow pneumatic service / brake line.
    Yellow = 1,
    /// Black 7-pin electrical power & signalling cable.
    Electric = 2,
}

impl HoseKind {
    pub const ALL: [HoseKind; 3] = [HoseKind::Red, HoseKind::Yellow, HoseKind::Electric];

    /// Display label in Portuguese or English for the minimalist HUD.
    pub fn label(self, language: &str) -> &'static str {
        match (self, language) {
            (HoseKind::Red, "pt") => "Linha Vermelha · Emergência",
            (HoseKind::Yellow, "pt") => "Linha Amarela · Freio de Serviço",
            (HoseKind::Electric, "pt") => "Cabo Elétrico · Sinalização",
            (HoseKind::Red, _) => "Red Line · Emergency Air",
            (HoseKind::Yellow, _) => "Yellow Line · Service Brake",
            (HoseKind::Electric, _) => "Electric Cable · Power & Lights",
        }
    }

    /// Base RGB color of the spiral hose body (sRGB 0..1).
    pub fn hose_rgb(self) -> [f32; 3] {
        match self {
            HoseKind::Red => [0.78, 0.11, 0.13],
            HoseKind::Yellow => [0.88, 0.72, 0.08],
            HoseKind::Electric => [0.11, 0.12, 0.14],
        }
    }

    /// Connector/gladhand accent RGB color (sRGB 0..1).
    pub fn connector_rgb(self) -> [f32; 3] {
        match self {
            HoseKind::Red => [0.90, 0.16, 0.18],
            HoseKind::Yellow => [0.96, 0.80, 0.14],
            HoseKind::Electric => [0.22, 0.24, 0.28],
        }
    }
}

/// Whether the player is coupling (connecting) or uncoupling (disconnecting) the hoses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoseMode {
    Connect,
    Disconnect,
}

/// High-level phase of the minigame session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HosePhase {
    Idle,
    CameraIn,
    Playing,
    CameraOut,
}

/// Result reported back to `character::freight` once a session ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoseOutcome {
    Pending,
    Completed(HoseMode),
    Cancelled,
}

/// Visual/interactive status of one individual hose line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineStatus {
    /// Resting on the cab's dummy holder (disconnected).
    Resting,
    /// Being dragged by the player's mouse.
    Dragging,
    /// Returning smoothly via spring animation after a missed drop or disconnect.
    Returning,
    /// Snapping into the trailer socket with locking & settling animation.
    Locking,
    /// Firmly connected to the trailer socket.
    Connected,
    /// Being pulled back by the player to unlock from the trailer socket.
    Unlocking,
}

/// Transient visual feedback banner / pulse on alignment hit or mismatch.
#[derive(Clone, Copy, Debug)]
pub struct Feedback {
    pub kind: FeedbackKind,
    pub target_socket: Option<HoseKind>,
    pub until: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedbackKind {
    Connected(HoseKind),
    Disconnected(HoseKind),
    WrongSocket,
    NotAligned,
}

/// Runtime state of a single hose line in world space.
#[derive(Clone, Debug)]
pub struct HoseLineState {
    pub kind: HoseKind,
    pub status: LineStatus,
    /// Current 3D world position of the movable tip/connector.
    pub tip_world: [f64; 3],
    /// Spring velocity (m/s) when returning or settling.
    pub tip_vel: [f64; 3],
    /// Animation timer (0..1) for locking / settling / unlocking transitions.
    pub anim_t: f32,
    /// Extra sag bounce amplitude after snapping into place (decays to 0).
    pub settle_bounce: f32,
    /// Current alignment quality (0..1) while dragging near its matching socket.
    pub alignment: f32,
    /// Pull-out progress (0..1) while holding & pulling a connected hose in Disconnect mode.
    pub unlock_progress: f32,
}

impl HoseLineState {
    pub fn new(kind: HoseKind, connected: bool, initial_tip: [f64; 3]) -> Self {
        Self {
            kind,
            status: if connected { LineStatus::Connected } else { LineStatus::Resting },
            tip_world: initial_tip,
            tip_vel: [0.0; 3],
            anim_t: 0.0,
            settle_bounce: 0.0,
            alignment: 0.0,
            unlock_progress: 0.0,
        }
    }

    pub fn is_connected(&self) -> bool {
        matches!(self.status, LineStatus::Connected | LineStatus::Locking | LineStatus::Unlocking)
    }
}

/// Complete state of an active or idle `HoseMiniGame` session.
pub struct HoseGameState {
    pub phase: HosePhase,
    pub mode: HoseMode,
    pub outcome: HoseOutcome,
    /// Side of the truck the camera is viewing from (`-1.0` = left/driver side, `+1.0` = right).
    pub view_side: f64,
    /// Camera blend progress (`0.0` = player camera, `1.0` = lateral hose closeup).
    pub cam_blend: f32,
    /// Saved player camera placement `[x, y, z, yaw, pitch]` for smooth entry & return.
    pub saved_cam: Option<([f64; 3], f32, f32)>,
    /// Currently hovered hose tip (or connected socket in Disconnect mode).
    pub hovered: Option<HoseKind>,
    /// Currently dragged/held hose.
    pub active_hose: Option<HoseKind>,
    /// The three lines (Red, Yellow, Electric).
    pub lines: [HoseLineState; 3],
    /// Short-lived hit/error feedback.
    pub feedback: Option<Feedback>,
    /// Moment when all 3 lines reached the goal (brief pause before exiting camera).
    pub completed_at: Option<Instant>,
    /// Last tick timestamp.
    pub last_tick: Option<Instant>,
    /// Normalized mouse coordinates `(0..1, 0..1)` and left button state.
    pub mouse_uv: [f32; 2],
    pub mouse_down: bool,
    pub mouse_was_down: bool,
}

impl Default for HoseGameState {
    fn default() -> Self {
        Self {
            phase: HosePhase::Idle,
            mode: HoseMode::Connect,
            outcome: HoseOutcome::Pending,
            view_side: -1.0,
            cam_blend: 0.0,
            saved_cam: None,
            hovered: None,
            active_hose: None,
            lines: [
                HoseLineState::new(HoseKind::Red, false, [0.0; 3]),
                HoseLineState::new(HoseKind::Yellow, false, [0.0; 3]),
                HoseLineState::new(HoseKind::Electric, false, [0.0; 3]),
            ],
            feedback: None,
            completed_at: None,
            last_tick: None,
            mouse_uv: [0.5, 0.5],
            mouse_down: false,
            mouse_was_down: false,
        }
    }
}
