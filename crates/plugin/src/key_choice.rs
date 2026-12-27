//! A key chosen in one of the phone's apps by pressing it (the PX radio's, the air hose's): the first one pressed after
//! asking. Never Alt (held to use the mouse on the phone, it was taken for the choice: owner 2026-12-22), nor a key
//! already held when it was asked, until it's let go.

#[derive(Default)]
pub struct Choice {
    held: Vec<u32>,
}

const ESC: u32 = 0x1B;
const CTRL: u32 = 0x11;
const ALT: u32 = 0x12;

impl Choice {
    /// Asked now: what's held is remembered.
    pub fn asked(down: impl Fn(u32) -> bool) -> Self {
        Self { held: (0x01..=0xFE).filter(|key| down(*key)).collect() }
    }

    /// The key pressed since, from `first` on.
    pub fn pressed(&mut self, first: u32, down: impl Fn(u32) -> bool) -> Option<u32> {
        self.held.retain(|key| down(*key));
        // The right Alt comes with a Ctrl on many keyboards.
        let alt = down(ALT);
        (first..=0xFE).find(|key| {
            !matches!(*key, ESC | ALT | 0xA0..=0xA5) && !(*key == CTRL && alt) && !self.held.contains(key) && down(*key)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alt_and_what_was_held_are_never_chosen() {
        let keys = |list: &'static [u32]| move |key: u32| list.contains(&key);
        let mut choice = Choice::asked(keys(&[0x01, ALT, 0xA4, 0x46]));
        assert_eq!(choice.pressed(0x01, keys(&[0x01, ALT, 0xA4, 0x46])), None);
        assert_eq!(choice.pressed(0x01, keys(&[ALT, CTRL, 0xA2, 0xA5])), None, "the right Alt");
        assert_eq!(choice.pressed(0x01, keys(&[ALT, 0xA4, 0x47])), Some(0x47), "with Alt still held");
        assert_eq!(choice.pressed(0x01, keys(&[0x46])), Some(0x46), "let go and pressed again");
        assert_eq!(Choice::default().pressed(0x03, keys(&[0x02])), None);
    }
}
