//! Road lines before they become tile features: lane-change tapers, split hand-overs, tunnels and the
//! levels a road is drawn on over the roads it passes.

use super::*;

/// A road's centre line, or a junction's piece of one, before they're joined into longer lines.
pub(super) struct RoadLine {
    pub(super) points: Vec<Point>,
    /// How high each point is, metres (the game's y).
    pub(super) heights: Vec<f32>,
    pub(super) class: RoadClass,
    pub(super) width: f32,
    pub(super) minzoom: u8,
    /// The level it's drawn on: 0 on the ground, one above any road it passes over ([`road_levels`]).
    pub(super) level: u8,
    /// In a tunnel ([`mark_tunnels`]).
    pub(super) tunnel: bool,
}

/// How much wider than a road the line it runs on into may be for the road to taper into it, metres: a
/// lane or two added or dropped (more is a junction, not a lane change).
pub(super) const TAPER_MAX: f32 = 2.0 * LANE_WIDTH;
/// A tapering road's width steps, metres, and the most ground one step covers (its line is cut finer
/// where its points are further apart).
pub(super) const TAPER_STEP: f32 = 0.25;
pub(super) const TAPER_SPACING: f32 = 2.0;
/// Ends this close along the road are at the same node, metres (a junction's piece ends on its node, give
/// or take rounding; side by side across it, they're on their own lanes there).
pub(super) const SAME_END: f32 = 0.05;
/// How far a narrower line may stick out past the wider one it runs on into, at their shared node, and
/// still be taken to be on its lanes, metres: the game's lanes are half a metre wider than the map's, and
/// lanes' middles are measured to a quarter metre (lanes.rs).
pub(super) const WITHIN_SLACK: f32 = 0.75;
/// How far apart across the road a line and the one beside it it runs on into may be, metres (edge to
/// edge): lanes side by side, the game's a little wider than the map's. A motorway's other carriageway lies
/// further, past its central reservation (lanes.rs's `RESERVATION`).
pub(super) const BESIDE: f32 = 1.5;
/// How far apart along the road lines' ends may be and still be level across their node, metres.
pub(super) const LEVEL: f32 = 0.2;
/// Lines carrying a road on from its end this close across it start from the same place, metres (less than
/// half a lane): a junction's pieces fanning out, not lanes going their own ways side by side.
pub(super) const SAME_START: f32 = 1.0;
/// A line carries a road straight on where they leave their shared end within about 37° of opposite ways
/// (the cosine; measured a few metres in, so a curving piece reads a little sharper than it is): a lane
/// branching off there (a filling station's forecourt) doesn't.
pub(super) const STRAIGHT_ON: f32 = 0.8;

/// Lanes added and dropped gradually, as in the game: where a road runs on from a wider one (a motorway's
/// extra lane after a filling station's slip road joins it, ending in the game's lane-closing prefab; a
/// dual carriageway's two lanes each way merging into one before a roundabout), the lanes it doesn't have
/// carry on into it and narrow away by its other end, rather than stopping dead at the node. And the same
/// where a lane opens: the road widens towards the wider one ahead.
///
/// The two meet at their node, but each is drawn on its own lanes' middle (lanes.rs), so where the lane
/// comes or goes on one side, their ends lie apart across the node: the road then also moves over to the
/// wider one's middle as it widens, keeping the edge that carries on straight. Roads and junctions' pieces
/// alike, but only where the wider one is the one line carrying the road straight on, within its width,
/// and nothing carries the wider one on beside the road (a junction's crossing roads, a lane branching
/// off, or a road forking into two side by side are no lane change).
///
/// And lanes joining a road from beside it, or leaving it: a line running straight on into one line it
/// lies beside or sticks out of (a slip road's lane closing into the motorway; three lanes, drawn as two
/// lines, closing into two lanes between them) moves over gradually to lie within it by the node, rather
/// than ending beside it; but only where lanes do close there (more lanes on its side of the node than
/// the line carrying them on has: not a motorway's carriageways meeting a junction's piece drawn as one,
/// where the motorway runs on straight).
pub(super) fn taper_lane_changes(roads: Vec<RoadLine>, count: &mut usize) -> Vec<RoadLine> {
    // Each line's ends: whether it's its start, and the end and the way the line leaves it.
    let ends_of = |road: &RoadLine| {
        let reversed: Vec<Point> = road.points.iter().rev().copied().collect();
        [(true, line_end(&road.points)), (false, line_end(&reversed))]
    };
    let cell = |p: Point| ((p[0] / TAPER_CELL).floor() as i32, (p[1] / TAPER_CELL).floor() as i32);
    type Ends = HashMap<(i32, i32), Vec<(usize, bool, Point, Point)>>;
    let mut ends: Ends = HashMap::new();
    for (index, road) in roads.iter().enumerate() {
        for (start, end) in ends_of(road) {
            if let Some((at, away)) = end {
                ends.entry(cell(at)).or_default().push((index, start, at, away));
            }
        }
    }
    // The lines carrying a line's end `at` (leaving along `away`) straight on: level with it along the
    // road, and over it or beside it across it. Each with whether it's its start, how far its end lies to
    // the right of `at` facing `away`, and whether one lies within the other.
    let carrying = |index: usize, at: Point, away: Point| -> Vec<(usize, bool, f32, bool)> {
        let (x, z) = cell(at);
        let own = roads[index].width;
        let mut on: Vec<(usize, bool, f32, bool)> = (x - 1..=x + 1)
            .flat_map(|x| (z - 1..=z + 1).map(move |z| (x, z)))
            .filter_map(|key| ends.get(&key))
            .flatten()
            .filter_map(|&(other, other_start, other_at, other_away)| {
                let offset = [other_at[0] - at[0], other_at[1] - at[1]];
                let along = offset[0] * away[0] + offset[1] * away[1];
                let right = offset[1] * away[0] - offset[0] * away[1];
                let width = roads[other].width;
                let (narrow, wide) = (own.min(width), own.max(width));
                (other != index
                    && along.abs() < LEVEL
                    && right.abs() - (own + width) / 2.0 <= BESIDE
                    && other_away[0] * away[0] + other_away[1] * away[1] < -STRAIGHT_ON)
                    .then_some((other, other_start, right, right.abs() + narrow / 2.0 <= wide / 2.0 + WITHIN_SLACK))
            })
            .collect();
        on.sort_by_key(|&(other, other_start, _, _)| (other, other_start));
        on.dedup_by_key(|&mut (other, other_start, _, _)| (other, other_start));
        on
    };
    // What a line meets at an end, as a width and how far right of the line's own way its middle lies: the
    // line carrying it on there (the one it's within, or else the one beside it).
    // - Wider by a lane or two, and carried on by nothing else beside it: its width and middle (a lane
    //   added or dropped).
    // - Otherwise its own width, but moved over to lie within it (lanes merging into it from beside it, or
    //   branching off it; a motorway's carriageways meeting a road drawn as one).
    // Its own width and middle where nothing, or more than one line, carries it on.
    let met = |index: usize, start: bool, end: Option<(Point, Point)>| -> (f32, f32) {
        let own = roads[index].width;
        let Some((at, away)) = end else { return (own, 0.0) };
        let on = carrying(index, at, away);
        let within: Vec<(usize, bool, f32, bool)> = on.iter().copied().filter(|line| line.3).collect();
        let (other, other_start, right, is_within) = match (&within[..], &on[..]) {
            ([only], _) | ([], [only]) => *only,
            _ => return (own, 0.0),
        };
        let wider = roads[other].width;
        if wider < own {
            return (own, 0.0);
        }
        // `away` runs into the line from its end: along it from its start, against it from its end.
        let towards = |shift: f32| {
            let shift = if start { shift } else { -shift };
            if shift.abs() < SAME_END { 0.0 } else { shift }
        };
        // The lines carrying the other one on, this one's side of their node.
        let Some((other_at, other_away)) = ends_of(&roads[other])[if other_start { 0 } else { 1 }].1 else {
            return (own, 0.0);
        };
        let back = carrying(other, other_at, other_away);
        let Some(&(_, _, here, _)) = back.iter().find(|line| line.0 == index) else { return (own, 0.0) };
        // Lines carrying the wider one on side by side (a road forking into two, each on its own lanes),
        // not just this one where it is (a junction's pieces fanning out from one point, all of them
        // tapering), make it no lane change.
        let side_by_side = back.iter().any(|&(_, _, right, _)| (right - here).abs() > SAME_START);
        if wider > own && wider - own <= TAPER_MAX && !side_by_side {
            return (wider, towards(right));
        }
        // Already on its lanes within it; or beside it with no lane closing (a motorway's carriageways on
        // either side of a junction's piece drawn as one: the motorway runs on straight, the piece is
        // where it's off); or where it lies from its middle, and the nearest place it would lie within it.
        let lanes: f32 = back.iter().map(|line| roads[line.0].width).sum();
        if is_within || lanes <= wider + WITHIN_SLACK {
            return (own, 0.0);
        }
        let room = (wider - own) / 2.0;
        let inside = (-right).clamp(-room, room);
        (own, towards(right + inside))
    };
    // Each line's width and shift at its start and end, where it changes.
    type Change = Option<((f32, f32), (f32, f32))>;
    let changes: Vec<Change> = roads
        .iter()
        .enumerate()
        .map(|(index, road)| {
            let [(_, first), (_, last)] = ends_of(road);
            let (start, end) = (met(index, true, first), met(index, false, last));
            (start != (road.width, 0.0) || end != (road.width, 0.0)).then_some((start, end))
        })
        .collect();
    *count += changes.iter().flatten().count();
    roads
        .into_iter()
        .zip(changes)
        .flat_map(|(road, change)| match change {
            Some((start, end)) => tapered(road, start, end),
            None => vec![road],
        })
        .collect()
}

/// The cells line ends are looked up in for [`taper_lane_changes`], metres: about as far as a line's middle
/// may lie from one beside it.
pub(super) const TAPER_CELL: f32 = 16.0;

/// Where a road splits (a dual carriageway into a roundabout's way in and way out: a junction's pieces
/// starting side by side across the road's end, [`prefab_roads`]), the road hands over to them cleanly:
/// it stops half its width short of its end and they start that far back, side by side inside it. Drawn
/// with round ends, the road would otherwise bulge out between them, as a blob where the road divides.
pub(super) fn hand_over_splits(mut roads: Vec<RoadLine>, count: &mut usize) -> Vec<RoadLine> {
    let cell = |p: Point| ((p[0] / SPLIT_CELL).floor() as i32, (p[1] / SPLIT_CELL).floor() as i32);
    // Each line's ends, by the cell they're in: the line, whether it's its start, the end and the way the
    // line leaves it.
    type Ends = HashMap<(i32, i32), Vec<(usize, bool, Point, Point)>>;
    let mut ends: Ends = HashMap::new();
    for (index, road) in roads.iter().enumerate() {
        let reversed: Vec<Point> = road.points.iter().rev().copied().collect();
        for (start, end) in [(true, line_end(&road.points)), (false, line_end(&reversed))] {
            if let Some((at, away)) = end {
                ends.entry(cell(at)).or_default().push((index, start, at, away));
            }
        }
    }
    // For each road end that splits (the road, and whether it's its start): how far the road stops short,
    // and the pieces carrying it on (each, and whether it's its start that's there).
    type Handover = (usize, bool, f32, Vec<(usize, bool)>);
    let mut handovers: Vec<Handover> = Vec::new();
    for (index, road) in roads.iter().enumerate() {
        let reversed: Vec<Point> = road.points.iter().rev().copied().collect();
        for (start, end) in [(true, line_end(&road.points)), (false, line_end(&reversed))] {
            let Some((at, into)) = end else { continue };
            let half = road.width / 2.0;
            let (x, z) = cell(at);
            // Lines starting across this end (along it, within the road's width), carrying it straight on.
            let mut on: Vec<(usize, bool, f32)> = (x - 1..=x + 1)
                .flat_map(|x| (z - 1..=z + 1).map(move |z| (x, z)))
                .filter_map(|key| ends.get(&key))
                .flatten()
                .filter(|&&(other, _, other_at, away)| {
                    let offset = [other_at[0] - at[0], other_at[1] - at[1]];
                    let along = offset[0] * into[0] + offset[1] * into[1];
                    let across = offset[0] * into[1] - offset[1] * into[0];
                    other != index
                        && along.abs() < SPLIT_ALONG
                        && across.abs() <= half
                        && away[0] * into[0] + away[1] * into[1] < -SPLIT_ONWARD
                })
                .map(|&(other, other_start, _, _)| (other, other_start, roads[other].width))
                .collect();
            on.sort_by_key(|&(other, other_start, _)| (other, other_start));
            on.dedup_by_key(|&mut (other, other_start, _)| (other, other_start));
            let shared: f32 = on.iter().map(|&(_, _, width)| width).sum();
            if on.len() < 2 || shared > road.width + SHARED_ROAD_SLACK {
                continue;
            }
            // Never more than a third of a short road.
            let back = half.min(line_length(&road.points) / 3.0);
            handovers.push((
                index,
                start,
                back,
                on.iter().map(|&(other, other_start, _)| (other, other_start)).collect(),
            ));
        }
    }
    for (index, start, back, pieces) in handovers {
        let (end, into) = {
            let points = &roads[index].points;
            let reversed: Vec<Point> = points.iter().rev().copied().collect();
            let end = if start { line_end(points) } else { line_end(&reversed) };
            let Some(end) = end else { continue };
            end
        };
        let half = roads[index].width / 2.0;
        // Each piece starts `back` further into the road, along it. And inside it: where its lanes lie
        // wider than the road is drawn (a two-way road dividing into a motorway's carriageways, its
        // halves on their lanes past its edges), it starts within the road's edge and eases out onto its
        // lanes, over as far again past the node (no further than half its length), without a corner.
        for (piece, piece_start) in pieces {
            let room = (half - roads[piece].width / 2.0).max(0.0);
            let line = &mut roads[piece];
            if !piece_start {
                line.points.reverse();
                line.heights.reverse();
            }
            let at = line.points[0];
            let lies = (at[0] - end[0]) * into[1] - (at[1] - end[1]) * into[0];
            let inside = lies.clamp(-room, room);
            line.points.insert(0, [at[0] + into[0] * back, at[1] + into[1] * back]);
            line.heights.insert(0, line.heights[0]);
            if inside != lies {
                let length = (2.0 * back).min(back + line_length(&line.points[1..]) / 2.0);
                (line.points, line.heights) = eased_out(&line.points, &line.heights, inside - lies, length);
            }
            if !piece_start {
                line.points.reverse();
                line.heights.reverse();
            }
        }
        let road = &mut roads[index];
        if !start {
            road.points.reverse();
            road.heights.reverse();
        }
        (road.points, road.heights) = cut_start(&road.points, &road.heights, back);
        if !start {
            road.points.reverse();
            road.heights.reverse();
        }
        *count += 1;
    }
    roads
}

/// `points` (with their `heights`) with their first `length` metres moved `shift` metres to the right of
/// the way they run: all of it at their start, easing smoothly to none by `length` (no corner at either
/// end), cut finer along there.
pub(super) fn eased_out(points: &[Point], heights: &[f32], shift: f32, length: f32) -> (Vec<Point>, Vec<f32>) {
    // A point at least every metre over the eased stretch.
    let (line, heights, along) =
        cut_finer(points, heights, |from, step| if from < length { step.ceil() as usize } else { 1 });
    let shifts: Vec<f32> = along
        .iter()
        .map(|&at| {
            let t = (at / length.max(f32::EPSILON)).min(1.0);
            shift * (1.0 - t * t * (3.0 - 2.0 * t))
        })
        .collect();
    (geometry::offset_line_by(&line, &shifts), heights)
}

/// `points` and their `heights` cut finer: each segment into `cuts(from, length)` equal steps (at least one;
/// `from` is how far along the line it starts). With how far along the line each point lies.
pub(super) fn cut_finer(
    points: &[Point],
    heights: &[f32],
    cuts: impl Fn(f32, f32) -> usize,
) -> (Vec<Point>, Vec<f32>, Vec<f32>) {
    let (mut line, mut high, mut along) = (vec![points[0]], vec![heights[0]], vec![0.0]);
    for (index, pair) in points.windows(2).enumerate() {
        let step = distance(pair[0], pair[1]);
        let from = *along.last().unwrap();
        let count = cuts(from, step).max(1);
        for cut in 1..=count {
            let t = cut as f32 / count as f32;
            line.push([pair[0][0] + (pair[1][0] - pair[0][0]) * t, pair[0][1] + (pair[1][1] - pair[0][1]) * t]);
            high.push(heights[index] + (heights[index + 1] - heights[index]) * t);
            along.push(from + step * t);
        }
    }
    (line, high, along)
}

/// The cells line ends are looked up in, metres: about the widest road's half width.
pub(super) const SPLIT_CELL: f32 = 16.0;
/// How far along the road the pieces splitting it may start from its end, metres.
pub(super) const SPLIT_ALONG: f32 = 0.5;
/// The pieces splitting a road head on from it within about 60° (the cosine): they part ways there.
pub(super) const SPLIT_ONWARD: f32 = 0.5;

pub(super) fn line_length(points: &[Point]) -> f32 {
    points.windows(2).map(|pair| distance(pair[0], pair[1])).sum()
}

/// `points` (with their `heights`) without their first `length` metres.
pub(super) fn cut_start(points: &[Point], heights: &[f32], length: f32) -> (Vec<Point>, Vec<f32>) {
    let mut left = length;
    for (index, pair) in points.windows(2).enumerate() {
        let step = distance(pair[0], pair[1]);
        if step > left {
            let t = left / step;
            let cut = [pair[0][0] + (pair[1][0] - pair[0][0]) * t, pair[0][1] + (pair[1][1] - pair[0][1]) * t];
            let height = heights[index] + (heights[index + 1] - heights[index]) * t;
            return (
                std::iter::once(cut).chain(points[index + 1..].iter().copied()).collect(),
                std::iter::once(height).chain(heights[index + 1..].iter().copied()).collect(),
            );
        }
        left -= step;
    }
    match (points.last(), heights.last()) {
        (Some(&last), Some(&height)) => (vec![last, last], vec![height, height]),
        _ => (Vec::new(), Vec::new()),
    }
}

/// A line's first point and the way it leaves it (towards a point a few metres in, past any kink at the
/// very end).
pub(super) fn line_end(points: &[Point]) -> Option<(Point, Point)> {
    let first = *points.first()?;
    let further = points.iter().find(|&&p| distance(first, p) >= 3.0).or(points.last())?;
    Some((first, direction(first, *further)?))
}

/// `road` cut into pieces narrowing (or widening) evenly along it from `start` to `end`: each a width,
/// metres (in steps of [`TAPER_STEP`]), and how far right of the road's line it's drawn there, metres (the
/// road moving over evenly too).
pub(super) fn tapered(road: RoadLine, start: (f32, f32), end: (f32, f32)) -> Vec<RoadLine> {
    let (mut points, heights, along) =
        cut_finer(&road.points, &road.heights, |_, step| (step / TAPER_SPACING).ceil() as usize);
    let total = *along.last().unwrap();
    if total <= 0.0 {
        return vec![road];
    }
    let ((start, start_shift), (end, end_shift)) = (start, end);
    if start_shift != 0.0 || end_shift != 0.0 {
        let shifts: Vec<f32> = along.iter().map(|&at| start_shift + (end_shift - start_shift) * at / total).collect();
        points = geometry::offset_line_by(&points, &shifts);
    }
    let mut pieces: Vec<RoadLine> = Vec::new();
    for (segment, pair) in points.windows(2).enumerate() {
        let t = (along[segment] + along[segment + 1]) / 2.0 / total;
        let width = ((start + (end - start) * t) / TAPER_STEP).round() * TAPER_STEP;
        match pieces.last_mut() {
            Some(piece) if piece.width == width => {
                piece.points.push(pair[1]);
                piece.heights.push(heights[segment + 1]);
            }
            _ => pieces.push(RoadLine {
                points: pair.to_vec(),
                heights: heights[segment..=segment + 1].to_vec(),
                class: road.class,
                width,
                minzoom: road.minzoom,
                level: road.level,
                tunnel: road.tunnel,
            }),
        }
    }
    pieces
}

/// A tunnel's tube, or what the game lays along its inside (its lights, its kerbs), as a curve item lays it
/// ([`world::tunnel_curve`]): its line, and how high each point is.
pub(super) struct Tube {
    pub(super) points: Vec<Point>,
    pub(super) heights: Vec<f32>,
}

/// A segment of a tube: its ends, and how high each is.
pub(super) type TubeSegment = (Point, Point, f32, f32);

/// How far a tube's line may lie from a road's beyond the road's half width and still be its tunnel, metres:
/// the tube runs along the road's middle, its lights along its walls.
pub(super) const TUBE_REACH: f32 = 4.0;
/// How much higher or lower than a road a tube may lie and still be its tunnel, metres: its lights under its
/// roof. A road over the tunnel lies far higher, or crosses it.
pub(super) const TUBE_HEIGHT: f32 = 8.0;
/// How nearly along a road a tube must run to be its tunnel: the cosine of the angle between them (a road
/// crossing over a tunnel's mouth runs across it).
pub(super) const TUBE_ALONG: f32 = 0.9;
/// How finely a road is tested for its tunnel, metres; and the shortest stretch in a tunnel or out of one
/// within a road (a gap between a tube's pieces, a road brushing a tube's end), metres: shorter, it's taken as
/// the stretches either side.
pub(super) const TUBE_STEP: f32 = 4.0;
pub(super) const TUBE_GAP: f32 = 20.0;
/// How far past a tube segment's end a road's step may lie and still be beside it, metres (where its pieces
/// meet at an angle).
pub(super) const TUBE_END: f32 = 0.5;
/// The grid the tubes are found in, metres a cell: wider than any road's reach to its tube.
pub(super) const TUBE_CELL: f32 = 64.0;

/// The roads cut where they run into and out of a tunnel, their stretches in one marked: in a tunnel's tube
/// (along it, at its height: [`TUBE_REACH`], [`TUBE_HEIGHT`], [`TUBE_ALONG`]), as the newer maps build their
/// tunnels; the roads carrying a tunnel's railing are tunnels already, all along. A road no tube runs along is
/// left as it was. `found` counts the stretches found in tubes.
pub(super) fn mark_tunnels(roads: Vec<RoadLine>, tubes: &[Tube], found: &mut usize) -> Vec<RoadLine> {
    if tubes.is_empty() {
        return roads;
    }
    let cell = |p: Point| ((p[0] / TUBE_CELL).floor() as i32, (p[1] / TUBE_CELL).floor() as i32);
    // Each tube's segments, by the cells they cross.
    let mut grid: HashMap<(i32, i32), Vec<TubeSegment>> = HashMap::new();
    for tube in tubes {
        for (i, pair) in tube.points.windows(2).enumerate() {
            let (a, b) = (pair[0], pair[1]);
            let (Some(&ha), Some(&hb)) = (tube.heights.get(i), tube.heights.get(i + 1)) else { continue };
            let ((x0, z0), (x1, z1)) = (cell([a[0].min(b[0]), a[1].min(b[1])]), cell([a[0].max(b[0]), a[1].max(b[1])]));
            for x in x0..=x1 {
                for z in z0..=z1 {
                    grid.entry((x, z)).or_default().push((a, b, ha, hb));
                }
            }
        }
    }
    let in_tube = |at: Point, height: f32, way: Point, width: f32| {
        let (x, z) = cell(at);
        (x - 1..=x + 1).flat_map(|x| (z - 1..=z + 1).map(move |z| (x, z))).any(|key| {
            grid.get(&key).into_iter().flatten().any(|&(a, b, ha, hb)| {
                let Some(along) = direction(a, b) else { return false };
                if (along[0] * way[0] + along[1] * way[1]).abs() < TUBE_ALONG {
                    return false;
                }
                // Beside the segment, not past its ends (where the tube stops, the tunnel does).
                let (length, onto) = (distance(a, b), (at[0] - a[0]) * along[0] + (at[1] - a[1]) * along[1]);
                if onto < -TUBE_END || onto > length + TUBE_END {
                    return false;
                }
                let t = (onto / length).clamp(0.0, 1.0);
                let on = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                distance(at, on) <= width / 2.0 + TUBE_REACH && (height - (ha + (hb - ha) * t)).abs() <= TUBE_HEIGHT
            })
        })
    };
    let mut out = Vec::with_capacity(roads.len());
    for road in roads {
        if road.tunnel || road.points.len() < 2 {
            out.push(road);
            continue;
        }
        let (points, heights, along) =
            cut_finer(&road.points, &road.heights, |_, length| (length / TUBE_STEP).ceil() as usize);
        // Each step in a tube or not, by its middle.
        let mut inside: Vec<bool> = points
            .windows(2)
            .zip(heights.windows(2))
            .map(|(pair, high)| {
                let middle = [(pair[0][0] + pair[1][0]) / 2.0, (pair[0][1] + pair[1][1]) / 2.0];
                direction(pair[0], pair[1])
                    .is_some_and(|way| in_tube(middle, (high[0] + high[1]) / 2.0, way, road.width))
            })
            .collect();
        if !inside.contains(&true) {
            out.push(road);
            continue;
        }
        // Short stretches within the road, in or out, taken as those either side (not at its ends: the road
        // before or after it goes on in or out).
        let mut runs: Vec<(usize, usize)> = Vec::new();
        for step in 0..inside.len() {
            match runs.last_mut() {
                Some((_, end)) if inside[*end - 1] == inside[step] => *end = step + 1,
                _ => runs.push((step, step + 1)),
            }
        }
        for &(start, end) in runs.iter().skip(1).take(runs.len().saturating_sub(2)) {
            if along[end] - along[start] < TUBE_GAP {
                let flipped = !inside[start];
                inside[start..end].iter_mut().for_each(|step| *step = flipped);
            }
        }
        if !inside.contains(&true) {
            out.push(road);
            continue;
        }
        let mut start = 0;
        for step in 1..=inside.len() {
            if step == inside.len() || inside[step] != inside[start] {
                if inside[start] {
                    *found += 1;
                }
                out.push(RoadLine {
                    points: points[start..=step].to_vec(),
                    heights: heights[start..=step].to_vec(),
                    tunnel: inside[start],
                    ..road
                });
                start = step;
            }
        }
    }
    out
}

/// How many levels roads are drawn on: the ground and three above it (the page draws as many: style.ts
/// ROAD_LEVELS). A stretch over more is drawn on the highest.
pub const ROAD_LEVELS: u8 = 4;
/// How much higher than a road another must be, where they lie over one another, to pass over it, metres:
/// the game's bridges clear the roads beneath by 5.5 m or more, while roads meeting at a junction lie level,
/// give or take a metre where the ground slopes, and a slip road still climbing where its drawn line first
/// meets the road it joins (drawn lines run wider than their lanes) lies 3 to 4 m off it.
pub(super) const CLEARANCE: f32 = 4.5;
/// Lines are compared in steps this long at most, metres: a raised stretch starts and ends at one.
pub(super) const LEVEL_STEP: f32 = 4.0;
/// The cells steps are looked up in, metres.
pub(super) const LEVEL_CELL: f32 = 32.0;
/// Metres a pixel covers at zoom 15 (512-pixel tiles round the world's 360 degrees).
pub(super) const METRES_PER_PIXEL_15: f32 = 40_075_016.7 / (512.0 * 32768.0);
/// How far past its edge a road's casing shows, metres: a pixel at zoom 15, and a little more.
pub(super) const CASING_REACH: f32 = 2.5;

/// How far from its line a road shows on the map, metres: half its drawn width (its true width, or wider
/// as the page draws it by its class: style.ts roadWidth, which is widest at zoom 15 of the zooms the cab
/// drives at) and its casing.
pub(super) fn drawn_reach(class: RoadClass, width: f32) -> f32 {
    // style.ts CLASS_WIDTHS at zoom 15, pixels.
    let pixels = match class {
        RoadClass::Motorway => 7.0,
        RoadClass::Trunk => 6.0,
        RoadClass::Local => 4.5,
        RoadClass::Minor => 3.0,
        RoadClass::Rail => 0.0,
    };
    let lanes = (width / class.typical_width()).sqrt().clamp(0.55, 1.2);
    width.max(pixels * lanes * METRES_PER_PIXEL_15) / 2.0 + CASING_REACH
}

/// Roads over roads where the game has them over (a bridge over the motorway beneath it), not by their class
/// (a motorway over everything). Wherever a road passes over another (lies over it, as wide as they are,
/// more than [`CLEARANCE`] higher), the stretch of it that shows on top of the other is drawn raised, a level
/// above the highest it passes over; the rest of it stays on the ground. So a raised stretch is no longer than its crossing, and
/// never reaches a junction beyond (whose other roads would show under it). Rail lines stay under every road,
/// as before. `raised` counts the raised stretches by level.
pub(super) fn road_levels(roads: Vec<RoadLine>, raised: &mut [usize; ROAD_LEVELS as usize - 1]) -> Vec<RoadLine> {
    struct Step {
        a: Point,
        b: Point,
        heights: [f32; 2],
        line: usize,
    }
    let finer =
        |road: &RoadLine| cut_finer(&road.points, &road.heights, |_, length| (length / LEVEL_STEP).ceil() as usize);
    // Every line in steps, line by line (a line's are `first_step[line]..first_step[line + 1]`).
    let mut steps: Vec<Step> = Vec::new();
    let mut first_step = Vec::with_capacity(roads.len() + 1);
    for (line, road) in roads.iter().enumerate() {
        first_step.push(steps.len());
        if road.class == RoadClass::Rail || road.points.len() < 2 {
            continue;
        }
        let (points, heights, _) = finer(road);
        steps.extend((0..points.len() - 1).map(|at| Step {
            a: points[at],
            b: points[at + 1],
            heights: [heights[at], heights[at + 1]],
            line,
        }));
    }
    first_step.push(steps.len());
    // Each step in every cell it shows in.
    let reach: Vec<f32> = roads.iter().map(|road| drawn_reach(road.class, road.width)).collect();
    let cell = |v: f32| (v / LEVEL_CELL).floor() as i32;
    let mut cells: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
    for (index, step) in steps.iter().enumerate() {
        let r = reach[step.line];
        for x in cell(step.a[0].min(step.b[0]) - r)..=cell(step.a[0].max(step.b[0]) + r) {
            for z in cell(step.a[1].min(step.b[1]) - r)..=cell(step.a[1].max(step.b[1]) + r) {
                cells.entry((x, z)).or_default().push(index as u32);
            }
        }
    }
    // Which steps pass over which: where they'd show on top of one another, more than CLEARANCE higher. And
    // which lines truly pass over which: where they lie over one another as wide as they are.
    let mut over: HashSet<(u32, u32)> = HashSet::new();
    let mut crossing: HashSet<(usize, usize)> = HashSet::new();
    for members in cells.values() {
        for (i, &s) in members.iter().enumerate() {
            let one = &steps[s as usize];
            let (one_low, one_high) = (one.heights[0].min(one.heights[1]), one.heights[0].max(one.heights[1]));
            for &t in &members[i + 1..] {
                let other = &steps[t as usize];
                let (other_low, other_high) =
                    (other.heights[0].min(other.heights[1]), other.heights[0].max(other.heights[1]));
                if one_high - other_low <= CLEARANCE && other_high - one_low <= CLEARANCE {
                    continue;
                }
                let (gap, along_one, along_other) = closest_between(one.a, one.b, other.a, other.b);
                if gap >= reach[one.line] + reach[other.line] {
                    continue;
                }
                let height_one = one.heights[0] + (one.heights[1] - one.heights[0]) * along_one;
                let height_other = other.heights[0] + (other.heights[1] - other.heights[0]) * along_other;
                let ((upper, upper_line), (lower, lower_line)) = if height_one > height_other + CLEARANCE {
                    ((s, one.line), (t, other.line))
                } else if height_other > height_one + CLEARANCE {
                    ((t, other.line), (s, one.line))
                } else {
                    continue;
                };
                over.insert((upper, lower));
                if gap < (roads[one.line].width + roads[other.line].width) / 2.0 {
                    crossing.insert((upper_line, lower_line));
                }
            }
        }
    }
    // Only between lines one truly over the other somewhere (a motorway's carriageways on a hillside, one a
    // few metres above the other, never are), but there as far as they show on top of one another.
    over.retain(|&(upper, lower)| crossing.contains(&(steps[upper as usize].line, steps[lower as usize].line)));
    // The raised stretches: each line's runs of steps over others.
    let mut is_over = vec![false; steps.len()];
    for &(upper, _) in &over {
        is_over[upper as usize] = true;
    }
    const NONE: u32 = u32::MAX;
    let mut run_of = vec![NONE; steps.len()];
    let mut runs = 0;
    for line in 0..roads.len() {
        for step in first_step[line]..first_step[line + 1] {
            if is_over[step] {
                if step == first_step[line] || !is_over[step - 1] {
                    runs += 1;
                }
                run_of[step] = runs - 1;
            }
        }
    }
    // Each a level above the highest it passes over (the ground's 0), up to the top level.
    let mut levels = vec![1u8; runs as usize];
    let mut beneath: Vec<(u32, u32)> = over
        .iter()
        .filter(|&&(_, lower)| run_of[lower as usize] != NONE)
        .map(|&(upper, lower)| (run_of[upper as usize], run_of[lower as usize]))
        .collect();
    beneath.sort_unstable();
    beneath.dedup();
    for _ in 0..ROAD_LEVELS {
        let mut changed = false;
        for &(upper, lower) in &beneath {
            let level = (levels[lower as usize] + 1).min(ROAD_LEVELS - 1);
            if levels[upper as usize] < level {
                levels[upper as usize] = level;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    for &level in &levels {
        raised[level as usize - 1] += 1;
    }
    // Lines with raised stretches cut where their level changes.
    let mut out = Vec::with_capacity(roads.len() + 2 * runs as usize);
    for (line, road) in roads.into_iter().enumerate() {
        let (from, to) = (first_step[line], first_step[line + 1]);
        if run_of[from..to].iter().all(|&run| run == NONE) {
            out.push(road);
            continue;
        }
        let (points, heights, _) = finer(&road);
        let level_of = |step: usize| match run_of[from + step] {
            NONE => 0,
            run => levels[run as usize],
        };
        let mut start = 0;
        for step in 1..=to - from {
            if step == to - from || level_of(step) != level_of(start) {
                out.push(RoadLine {
                    points: points[start..=step].to_vec(),
                    heights: heights[start..=step].to_vec(),
                    class: road.class,
                    width: road.width,
                    minzoom: road.minzoom,
                    level: level_of(start),
                    tunnel: road.tunnel,
                });
                start = step;
            }
        }
    }
    out
}

/// The closest points of the segments `a`–`b` and `c`–`d`: how far apart they are, and where along each
/// (0 at its start, 1 at its end).
pub(super) fn closest_between(a: Point, b: Point, c: Point, d: Point) -> (f32, f32, f32) {
    let dot = |p: Point, q: Point| p[0] * q[0] + p[1] * q[1];
    let (u, v, w) = ([b[0] - a[0], b[1] - a[1]], [d[0] - c[0], d[1] - c[1]], [a[0] - c[0], a[1] - c[1]]);
    let (uu, uv, vv, uw, vw) = (dot(u, u), dot(u, v), dot(v, v), dot(u, w), dot(v, w));
    // Where the lines through them come closest (or the first's start, if they're parallel), then each in
    // turn the nearest point on its segment to the other.
    let across = uu * vv - uv * uv;
    let s = if across > 1e-9 { ((uv * vw - vv * uw) / across).clamp(0.0, 1.0) } else { 0.0 };
    let t = if vv > 1e-9 { ((uv * s + vw) / vv).clamp(0.0, 1.0) } else { 0.0 };
    let s = if uu > 1e-9 { ((uv * t - uw) / uu).clamp(0.0, 1.0) } else { 0.0 };
    let p = [a[0] + u[0] * s, a[1] + u[1] * s];
    let q = [c[0] + v[0] * t, c[1] + v[1] * t];
    (distance(p, q), s, t)
}

/// The last zoom roads are drawn generalised: by class alone, at their class's typical width (lanes don't
/// show yet), junction pieces joined in with the roads so motorways run on through interchanges, small
/// gaps bridged. From the next zoom on, pieces join only where class and width match (a road on into the
/// junction pieces that carry it on), so the map up close is unchanged.
pub(super) const GENERAL_ROADS_ZOOM: u8 = 11;
/// The gap a generalised road is joined across, metres: a seventh of a pixel at the last general zoom.
pub(super) const GENERAL_ROADS_SNAP: f32 = 5.0;
/// Up close, only ends that meet: a centimetre.
pub(super) const DETAILED_ROADS_SNAP: f32 = 0.01;

/// The roads as tile features: their pieces joined into lines ([`geometry::join_lines`]), once for up
/// close and once, generalised, for further out (a joined line appears from its earliest piece's zoom).
/// Groups keep the order they first appear in, so the export is reproducible.
pub(super) fn road_features(roads: Vec<RoadLine>) -> Vec<Feature> {
    fn grouped<K: Copy + Eq + std::hash::Hash>(
        roads: &[RoadLine],
        key: impl Fn(&RoadLine) -> Option<K>,
    ) -> Vec<(K, Vec<usize>)> {
        let mut index: HashMap<K, usize> = HashMap::new();
        let mut groups: Vec<(K, Vec<usize>)> = Vec::new();
        for (at, road) in roads.iter().enumerate() {
            let Some(k) = key(road) else { continue };
            let group = *index.entry(k).or_insert_with(|| {
                groups.push((k, Vec::new()));
                groups.len() - 1
            });
            groups[group].1.push(at);
        }
        groups
    }
    // A group's lines, each with the zoom its earliest piece appears at.
    fn joined(roads: &[RoadLine], members: &[usize], snap: f32) -> Vec<(Vec<Point>, u8)> {
        let lines: Vec<Vec<Point>> = members.iter().map(|&at| roads[at].points.clone()).collect();
        let minzoom = |pieces: &[usize]| pieces.iter().map(|&piece| roads[members[piece]].minzoom).min();
        geometry::join_lines(&lines, snap)
            .into_iter()
            .map(|line| (line.points, minzoom(&line.pieces).unwrap_or(u8::MAX)))
            .collect()
    }
    let mut features = Vec::new();
    let detailed = |road: &RoadLine| Some((road.class, road.width.to_bits(), road.level, road.tunnel));
    for ((class, width, level, tunnel), members) in grouped(&roads, detailed) {
        for (line, minzoom) in joined(&roads, &members, DETAILED_ROADS_SNAP) {
            let minzoom = minzoom.max(GENERAL_ROADS_ZOOM + 1);
            let mut feature = road_feature(&line, class, f32::from_bits(width), minzoom, u8::MAX, tunnel);
            if level > 0 {
                feature.props.push(("level", Value::Num(level.into())));
            }
            features.push(feature);
        }
    }
    let general = |road: &RoadLine| (road.minzoom <= GENERAL_ROADS_ZOOM).then_some((road.class, road.tunnel));
    for ((class, tunnel), members) in grouped(&roads, general) {
        for (line, minzoom) in joined(&roads, &members, GENERAL_ROADS_SNAP) {
            features.push(road_feature(&line, class, class.typical_width(), minzoom, GENERAL_ROADS_ZOOM, tunnel));
        }
    }
    features
}

pub(super) fn road_feature(
    line: &[Point],
    class: RoadClass,
    width: f32,
    minzoom: u8,
    maxzoom: u8,
    tunnel: bool,
) -> Feature {
    let mut props = vec![("class", Value::Str(class.name().into())), ("width", Value::Num(width as f64))];
    if tunnel {
        props.push(("tunnel", Value::Bool(true)));
    }
    Feature {
        layer: "road",
        minzoom,
        maxzoom,
        props,
        geometry: Geometry::Lines(vec![line.iter().map(|&p| to_mercator(p)).collect()]),
    }
}
