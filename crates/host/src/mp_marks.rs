//! The stores and hotels a player marked, seen by the others of the multiplayer (owner 2026-12-31: "when I put a shop's icon,
//! they had to see it too"): each player says the ones by them, and those heard are kept a while, their player gone on.

use std::time::{Duration, Instant};

use westplay_shared::Marked;

/// A player says those this near them (`Marked`, the plugin's); one of theirs not said this near them was taken away.
const TAKEN_WITHIN: f64 = 350.0;
/// Nothing true is said of a place farther than this from who says it.
const SAID_WITHIN: f64 = 600.0;
const KEPT_FOR: Duration = Duration::from_secs(30 * 60);
const MOST: usize = 64;
/// Two players' marks this near each other are one.
const SAME: f64 = 12.0;

fn apart(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum::<f64>().sqrt()
}

/// `M`, where who says it is (3 f64), which kinds follow (a bit each), and the first of each (3 f64). A version before it
/// doesn't read it.
pub fn datagram(from: [f64; 3], mine: &Marked) -> Vec<u8> {
    let mut out = vec![b'M'];
    let put = |out: &mut Vec<u8>, place: [f64; 3]| place.iter().for_each(|v| out.extend_from_slice(&v.to_le_bytes()));
    put(&mut out, from);
    let said: Vec<Option<[f64; 3]>> = (0..Marked::KINDS).map(|kind| mine.of(kind).first().copied()).collect();
    out.push(said.iter().enumerate().fold(0, |bits, (kind, place)| bits | u8::from(place.is_some()) << kind));
    said.into_iter().flatten().for_each(|place| put(&mut out, place));
    out
}

type Said = ([f64; 3], [Option<[f64; 3]>; Marked::KINDS]);

pub fn read(datagram: &[u8]) -> Option<Said> {
    let mut rest = datagram.strip_prefix(b"M")?;
    let place = |rest: &mut &[u8]| -> Option<[f64; 3]> {
        let (bytes, after) = rest.split_at_checked(24)?;
        *rest = after;
        let place = std::array::from_fn(|i| f64::from_le_bytes(bytes[i * 8..i * 8 + 8].try_into().unwrap_or_default()));
        place.iter().all(|v: &f64| v.abs() < 1.0e7).then_some(place)
    };
    let from = place(&mut rest)?;
    let (&bits, after) = rest.split_first()?;
    rest = after;
    let mut said = [None; Marked::KINDS];
    for (kind, said) in said.iter_mut().enumerate() {
        if bits & 1 << kind != 0 {
            *said = Some(place(&mut rest).filter(|place| apart(*place, from) < SAID_WITHIN)?);
        }
    }
    Some((from, said))
}

/// Those heard of: whose, of which kind, where, and when last.
#[derive(Default)]
pub struct Friends(Vec<(u64, usize, [f64; 3], Instant)>);

impl Friends {
    pub fn heard(&mut self, who: u64, (from, said): Said, now: Instant) {
        self.0.retain(|(whose, kind, place, when)| {
            let taken = *whose == who && said[*kind] != Some(*place) && apart(*place, from) < TAKEN_WITHIN;
            !taken && now.duration_since(*when) < KEPT_FOR
        });
        for (kind, place) in said.into_iter().enumerate().filter_map(|(kind, place)| Some((kind, place?))) {
            match self.0.iter_mut().find(|(whose, k, p, _)| (*whose, *k, *p) == (who, kind, place)) {
                Some(kept) => kept.3 = now,
                None => {
                    if self.0.len() >= MOST {
                        self.0.remove(0);
                    }
                    self.0.push((who, kind, place, now));
                }
            }
        }
    }

    /// The nearest to `here` of each kind.
    pub fn near(&self, here: [f64; 3], now: Instant) -> Marked {
        let mut kept: Vec<_> = self.0.iter().filter(|(.., when)| now.duration_since(*when) < KEPT_FOR).collect();
        kept.sort_by(|a, b| apart(a.2, here).total_cmp(&apart(b.2, here)));
        let mut out = Marked::default();
        for (_, kind, place, _) in kept {
            if out.of(*kind).iter().all(|other| apart(*other, *place) >= SAME) {
                out.put(*kind, *place);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_friend_marks_is_seen_until_they_take_it_away() {
        let (now, from, shop, hotel) = (Instant::now(), [1000.0, 5.0, -2000.0], [1010.5, 3.25, -2004.0], [1200.0, 3.0, -2000.0]);
        let mut mine = Marked::default();
        mine.put(0, shop);
        let sent = datagram(from, &mine);
        assert_eq!(read(&sent), Some((from, [Some(shop), None])));
        assert!(read(&sent[..sent.len() - 1]).is_none() && read(b"P").is_none());
        mine.put(1, hotel);
        let mut friends = Friends::default();
        friends.heard(1, read(&datagram(from, &mine)).unwrap(), now);
        // Another who marked the same door: one icon.
        friends.heard(2, (from, [Some([1012.0, 3.25, -2004.0]), None]), now);
        assert_eq!((friends.near(from, now).of(0), friends.near(from, now).of(1)), (&[shop][..], &[hotel][..]));
        // Gone on, it stays; back by it with none, it was taken away.
        friends.heard(1, ([9000.0, 5.0, 0.0], [None, None]), now);
        assert_eq!(friends.near(from, now).of(1), [hotel]);
        friends.heard(1, (from, [Some(shop), None]), now);
        assert!(friends.near(from, now).of(1).is_empty() && friends.near(from, now).of(0) == [shop]);
        assert!(friends.near(from, now + KEPT_FOR).of(0).is_empty());
        // A place nowhere near who says it isn't theirs.
        let mut far = Marked::default();
        far.put(0, [50_000.0, 0.0, 0.0]);
        assert!(read(&datagram(from, &far)).is_none());
    }
}
