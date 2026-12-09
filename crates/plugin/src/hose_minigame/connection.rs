//! Connection manager (`HoseConnectionManager`) for the three individual trailer lines.

use std::time::{Duration, Instant};

use super::state::{Feedback, FeedbackKind, HoseGameState, HoseKind, HoseMode, LineStatus};

const FEEDBACK_TTL: Duration = Duration::from_millis(1200);

/// Counts how many of the 3 hoses have reached the session's goal
/// (connected in `Connect` mode, resting/disconnected in `Disconnect` mode).
pub fn completed_count(state: &HoseGameState) -> usize {
    state
        .lines
        .iter()
        .filter(|line| match state.mode {
            HoseMode::Connect => line.is_connected(),
            HoseMode::Disconnect => matches!(line.status, LineStatus::Resting | LineStatus::Returning),
        })
        .count()
}

/// True once all 3 lines are in their target state (all connected, or all disconnected).
pub fn all_done(state: &HoseGameState) -> bool {
    completed_count(state) == HoseKind::ALL.len()
}

/// Locks a hose into its matching trailer socket and triggers locking + settle animation.
pub fn lock_hose(state: &mut HoseGameState, kind: HoseKind, socket_world: [f64; 3], now: Instant) {
    let line = &mut state.lines[kind as usize];
    line.status = LineStatus::Locking;
    line.tip_world = socket_world;
    line.tip_vel = [0.0; 3];
    line.anim_t = 0.0;
    line.settle_bounce = 1.0;
    line.alignment = 1.0;
    state.active_hose = None;
    state.feedback = Some(Feedback {
        kind: FeedbackKind::Connected(kind),
        target_socket: Some(kind),
        until: now + FEEDBACK_TTL,
    });
}

/// Releases a hose back to its cab resting holder (used both on missed drop and on disconnect).
pub fn release_to_rest(state: &mut HoseGameState, kind: HoseKind, feedback: Option<FeedbackKind>, now: Instant) {
    let line = &mut state.lines[kind as usize];
    line.status = LineStatus::Returning;
    line.anim_t = 0.0;
    line.alignment = 0.0;
    line.unlock_progress = 0.0;
    state.active_hose = None;
    if let Some(fk) = feedback {
        state.feedback = Some(Feedback { kind: fk, target_socket: None, until: now + FEEDBACK_TTL });
    }
}

/// Clears expired feedback messages.
pub fn expire_feedback(state: &mut HoseGameState, now: Instant) {
    if state.feedback.is_some_and(|f| now >= f.until) {
        state.feedback = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracks_connect_and_disconnect_completion() {
        let mut st = HoseGameState::default();
        st.mode = HoseMode::Connect;
        assert_eq!(completed_count(&st), 0);
        assert!(!all_done(&st));

        let now = Instant::now();
        for kind in HoseKind::ALL {
            lock_hose(&mut st, kind, [0.0, 1.5, 1.2], now);
        }
        assert_eq!(completed_count(&st), 3);
        assert!(all_done(&st));

        st.mode = HoseMode::Disconnect;
        assert_eq!(completed_count(&st), 0);
        for kind in HoseKind::ALL {
            release_to_rest(&mut st, kind, Some(FeedbackKind::Disconnected(kind)), now);
        }
        assert_eq!(completed_count(&st), 3);
        assert!(all_done(&st));
    }
}
