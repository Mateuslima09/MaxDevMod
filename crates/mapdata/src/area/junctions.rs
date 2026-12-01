//! Junctions (prefabs): the roads they draw, their areas, their road classes and the gaps where a road
//! meets one that draws nothing out to it.

use super::*;

/// A place where a visible road meets a junction (a prefab) but the junction draws no road out to it: a
/// gap in the map.
#[derive(Clone, Debug)]
pub struct JunctionGap {
    pub prefab_path: String,
    /// The junction is one the game keeps off its own map.
    pub hidden: bool,
    pub at: Point,
}

/// How far a junction's road may pass from the end of the road it meets and still meet it, metres: a lane
/// (a prefab's road points sit near its ends, not always exactly on them).
pub(super) const JUNCTION_REACH: f32 = 4.0;

/// Every junction gap on the map, to check the rules for a prefab's roads map-wide.
pub fn junction_gaps(map: &Map, definitions: &Definitions, prefabs: &mut Prefabs) -> Vec<JunctionGap> {
    // Shown roads, as the export draws them (on their lanes: one line or two carriageways).
    let measured = lanes::road_offsets(map, prefabs);
    let roads: HashMap<u64, Vec<(f32, f32)>> = map
        .items
        .iter()
        .filter_map(|item| match &item.data {
            ItemData::Road { flags, look, .. } if !flags.hidden && !flags.secret => {
                Some((item.uid, drawn_lines(measured.get(look), definitions.road_looks.get(look))))
            }
            _ => None,
        })
        .collect();
    let mut gaps = Vec::new();
    for item in &map.items {
        let ItemData::Prefab { flags, model, nodes, origin, .. } = &item.data else { continue };
        if flags.secret {
            continue;
        }
        let Some(prefab) = prefabs.get(*model) else { continue };
        let Some(placement) = place_prefab(map, prefab, nodes, *origin as usize) else { continue };
        // Each step of each piece, with how far from its middle the road reaches (where pieces share a
        // road, they run beside its middle, not on it).
        let steps: Vec<(Point, Point, f32)> = prefab_roads(prefab, &[], &[])
            .into_iter()
            .flat_map(|(line, _, width)| {
                let line: Vec<Point> = line.iter().map(|&p| placement.place(p)).collect();
                let reach = JUNCTION_REACH.max(width / 2.0 + SHARED_ROAD_SLACK);
                line.windows(2).map(|step| (step[0], step[1], reach)).collect::<Vec<_>>()
            })
            .collect();
        for node in nodes.iter().filter_map(|uid| map.nodes.get(uid)) {
            let Some(lines) = [node.forward_item, node.backward_item].iter().find_map(|item| roads.get(item)) else {
                continue;
            };
            let (line, way) = (geometry::node_point(node), geometry::node_forward(node));
            for &(shift, width) in lines {
                // Where the road's line (or carriageway) ends as drawn: its line, moved across it.
                let at = [line[0] - way[1] * shift, line[1] + way[0] * shift];
                // Some prefabs' roads run on a little past their ends, through where the road meets them.
                // The road joins a piece where they overlap across it: within both their half widths (where
                // a road splits, its pieces run beside its middle, each on its own lanes).
                if steps.iter().any(|&(a, b, reach)| distance_to_segment(at, a, b) <= reach + width / 2.0) {
                    continue;
                }
                let prefab_path = definitions.prefab_paths.get(model).cloned().unwrap_or_default();
                gaps.push(JunctionGap { prefab_path, hidden: flags.hidden, at });
            }
        }
    }
    gaps
}

pub(super) fn place_prefab(map: &Map, prefab: &Prefab, nodes: &[u64], origin: usize) -> Option<PrefabPlacement> {
    let at = map.nodes.get(nodes.first()?)?;
    Some(PrefabPlacement::new(prefab.nodes.get(origin)?, at))
}

/// For every road point of every prefab (by item, then point): how far it is from the nearest road of each
/// class (by [`CLASS_RANKS`]), along the prefabs' own roads and on through prefabs joined end to end, for
/// [`segment_class`]. Looking past a junction's own ends keeps a road's class through a chain of junctions:
/// a junction wedged between others has no road at its ends, and the only class it could see was its slip
/// road's (the motorway through it came out a local road).
pub(super) fn prefab_point_classes(
    map: &Map,
    prefabs: &mut Prefabs,
    road_classes: &HashMap<u64, RoadClass>,
) -> HashMap<u64, Vec<[f32; CLASSES]>> {
    // Every prefab's road points as one network: each point's links, metres long; points at the same
    // world node (prefabs joined end to end, or a road's end) are one place.
    let mut links: Vec<Vec<(usize, f32)>> = Vec::new();
    let mut at_node: HashMap<u64, Vec<usize>> = HashMap::new();
    let mut placed = Vec::new();
    for item in &map.items {
        let ItemData::Prefab { model, nodes, origin, .. } = &item.data else { continue };
        let Some(prefab) = prefabs.get(*model) else { continue };
        let Some(placement) = place_prefab(map, prefab, nodes, *origin as usize) else { continue };
        let (points, used, base) = (&prefab.map_points, prefab_road_points(prefab), links.len());
        links.resize(base + points.len(), Vec::new());
        for i in (0..points.len()).filter(|&i| used[i]) {
            for &n in points[i].neighbours.iter().filter(|&&n| used[n]) {
                let length = distance(placement.place(points[i].position), placement.place(points[n].position));
                links[base + i].push((base + n, length));
                links[base + n].push((base + i, length));
            }
            let world = points[i]
                .control_node
                .map(|end| geometry::prefab_world_node(end, *origin as usize, prefab.nodes.len()));
            if let Some(uid) = world.and_then(|index| nodes.get(index)) {
                at_node.entry(*uid).or_default().push(base + i);
            }
        }
        placed.push((item.uid, base, points.len()));
    }
    let mut ends: Vec<(u64, Vec<usize>)> = at_node.into_iter().collect();
    ends.sort_unstable_by_key(|(uid, _)| *uid);
    let mut seeds = Vec::new();
    for (uid, points) in &ends {
        for &a in points {
            links[a].extend(points.iter().filter(|&&b| b != a).map(|&b| (b, 0.0)));
        }
        let Some(node) = map.nodes.get(uid) else { continue };
        if let Some(class) = [node.forward_item, node.backward_item].iter().find_map(|item| road_classes.get(item)) {
            seeds.extend(points.iter().map(|&point| (point, rank(*class))));
        }
    }
    let distances = nearest_distances(&links, &seeds);
    placed.into_iter().map(|(uid, base, len)| (uid, distances[base..base + len].to_vec())).collect()
}

/// Road classes, best first: the order a junction's road takes one in when more than one fits it.
pub(super) const CLASS_RANKS: [RoadClass; CLASSES] =
    [RoadClass::Motorway, RoadClass::Trunk, RoadClass::Local, RoadClass::Minor, RoadClass::Rail];
pub(super) const CLASSES: usize = 5;

pub(super) fn rank(class: RoadClass) -> usize {
    CLASS_RANKS.iter().position(|&ranked| ranked == class).unwrap_or(CLASSES - 1)
}

/// How much further than its nearest road a road of another class may be from a segment's end and still
/// count as reaching it.
pub(super) const CLASS_REACH: f32 = 2.0;

/// A junction segment's class, from its ends' distances to each class of road. Of the classes that reach
/// both ends (no further than [`CLASS_REACH`] times each end's nearest road), a segment of two lanes or more
/// takes the best (the motorway through a chain of junctions) and a one-lane segment the slowest (a service
/// area's forecourt lanes, though the motorway's ramps are nearer than its local roads). Where none reaches
/// both, the slower of the two ends' nearest classes: a link between a fast road and a slower one, a slip
/// road. `None` with no road near either end.
pub(super) fn segment_class(a: &[f32; CLASSES], b: &[f32; CLASSES], lanes: u32) -> Option<RoadClass> {
    let nearest = |d: &[f32; CLASSES]| d.iter().copied().fold(f32::INFINITY, f32::min);
    let (near_a, near_b) = (nearest(a), nearest(b));
    if near_a.is_infinite() && near_b.is_infinite() {
        return None;
    }
    let reaches = |d: &[f32; CLASSES], near: f32, rank: usize| d[rank].is_finite() && d[rank] <= CLASS_REACH * near;
    let mut both = (0..CLASSES).filter(|&rank| reaches(a, near_a, rank) && reaches(b, near_b, rank));
    if let Some(rank) = if lanes >= 2 { both.next() } else { both.next_back() } {
        return Some(CLASS_RANKS[rank]);
    }
    let nearest_rank = |d: &[f32; CLASSES], near: f32| (0..CLASSES).find(|&rank| d[rank] == near);
    let slower = nearest_rank(a, near_a).into_iter().chain(nearest_rank(b, near_b)).max()?;
    Some(CLASS_RANKS[slower])
}

/// Each point's distance to the nearest seed of each class (seeds by rank) along the links.
pub(super) fn nearest_distances(links: &[Vec<(usize, f32)>], seeds: &[(usize, usize)]) -> Vec<[f32; CLASSES]> {
    let mut distances = vec![[f32::INFINITY; CLASSES]; links.len()];
    for rank in 0..CLASSES {
        let starts = seeds.iter().filter(|(_, seed)| *seed == rank).map(|&(point, _)| point);
        for (all, one) in distances.iter_mut().zip(seed_distances(links, starts)) {
            all[rank] = one;
        }
    }
    distances
}

/// Each point's distance to the nearest of `seeds` along the links (Dijkstra).
pub(super) fn seed_distances(links: &[Vec<(usize, f32)>], seeds: impl Iterator<Item = usize>) -> Vec<f32> {
    let mut best = vec![f32::INFINITY; links.len()];
    // Distances are never negative, so their bits order as they do.
    let mut queue = BinaryHeap::new();
    for point in seeds {
        best[point] = 0.0;
        queue.push(Reverse((0f32.to_bits(), point)));
    }
    while let Some(Reverse((bits, point))) = queue.pop() {
        let length = f32::from_bits(bits);
        if length > best[point] {
            continue;
        }
        for &(next, step) in &links[point] {
            if length + step < best[next] {
                best[next] = length + step;
                queue.push(Reverse(((length + step).to_bits(), next)));
            }
        }
    }
    best
}

pub(super) fn distance(a: Point, b: Point) -> f32 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// A prefab's area polygons, in its own space, with their colours: each a ring of area points linked as
/// neighbours.
pub(super) fn prefab_areas(prefab: &Prefab) -> Vec<(Vec<Point>, u8)> {
    let points = &prefab.map_points;
    let mut visited = vec![false; points.len()];
    let mut areas = Vec::new();
    for start in 0..points.len() {
        if visited[start] || points[start].kind != MapPointKind::Area {
            continue;
        }
        let mut ring = vec![start];
        visited[start] = true;
        let mut current = start;
        while let Some(&next) = points[current].neighbours.iter().find(|&&n| !visited[n]) {
            visited[next] = true;
            ring.push(next);
            current = next;
        }
        if ring.len() >= 3 {
            let first = &points[start];
            areas.push((ring.iter().map(|&i| points[i].position).collect(), first.area_color));
        }
    }
    areas
}

/// Which of a prefab's map points its roads run through. A prefab's map points hold the roads the map
/// draws and, flagged, its navigation graph: mostly the same roads again, through a centre point. But the
/// drawn roads don't always have them all, so, as the game's map shows:
///
/// - with no drawn roads at all (many simple crossings), the whole navigation graph is drawn (but not where
///   nothing joins it, and in a place's prefab as wide as the roads meeting it: [`prefab_road_lines`]);
/// - a navigation link straight from one end of the prefab to another that no drawn road runs along is
///   drawn (the road past a filling station whose drawn roads are only its forecourt lanes);
/// - an end the roads still don't reach is joined on through the navigation graph, by the shortest way to
///   an end they do reach.
pub(super) fn prefab_road_points(prefab: &Prefab) -> Vec<bool> {
    let points = &prefab.map_points;
    let road = |i: usize| matches!(points[i].kind, MapPointKind::Road(_));
    let navigation = |i: usize| road(i) && points[i].navigation_only;
    let mut used: Vec<bool> = (0..points.len()).map(|i| road(i) && !points[i].navigation_only).collect();
    drop_repeated_graphs(points, &mut used);
    if !used.contains(&true) {
        return (0..points.len()).map(navigation).collect();
    }

    // Direct links between ends, unless drawn roads run along them.
    let drawn: Vec<(Point, Point)> = (0..points.len())
        .filter(|&i| used[i])
        .flat_map(|i| {
            points[i].neighbours.iter().filter(|&&n| used[n]).map(move |&n| (points[i].position, points[n].position))
        })
        .collect();
    for i in (0..points.len()).filter(|&i| navigation(i) && points[i].control_node.is_some()) {
        for &n in &points[i].neighbours {
            let direct = navigation(n) && points[n].control_node.is_some();
            if direct && !runs_along(points[i].position, points[n].position, &drawn, PREFAB_ROAD_ALONG) {
                used[i] = true;
                used[n] = true;
            }
        }
    }

    // Ends not reached yet, joined on through the navigation graph.
    let reached: HashSet<usize> =
        (0..points.len()).filter(|&i| used[i]).filter_map(|i| points[i].control_node).collect();
    let ends: BTreeSet<usize> = points.iter().filter_map(|point| point.control_node).collect();
    for node in ends.into_iter().filter(|end| !reached.contains(end)) {
        let Some(start) = (0..points.len()).find(|&i| navigation(i) && points[i].control_node == Some(node)) else {
            continue;
        };
        let mut came_from = vec![None; points.len()];
        let mut queue = VecDeque::from([start]);
        let mut seen = vec![false; points.len()];
        seen[start] = true;
        let mut found = None;
        while let Some(i) = queue.pop_front() {
            if i != start && points[i].control_node.is_some_and(|end| reached.contains(&end)) {
                found = Some(i);
                break;
            }
            for &n in &points[i].neighbours {
                if navigation(n) && !seen[n] {
                    seen[n] = true;
                    came_from[n] = Some(i);
                    queue.push_back(n);
                }
            }
        }
        let mut at = found;
        while let Some(i) = at {
            used[i] = true;
            at = came_from[i];
        }
    }
    used
}

/// Leaves out (from `used`) a drawn graph that repeats another: some prefabs draw their roads twice, as
/// two separate graphs reaching the same ends, either an identical copy or one running straight from end
/// to end beside one through a centre point (134 models, mostly motorway forks, exits and merges); drawn
/// both, they overlap at odd angles. The one without a centre point is kept, its pieces running from end
/// to end along the roads they join; otherwise the first.
pub(super) fn drop_repeated_graphs(points: &[MapPoint], used: &mut [bool]) {
    // Each drawn graph: its points, the ends it reaches, and whether it has a centre point.
    let mut graph_of = vec![usize::MAX; points.len()];
    let mut graphs: Vec<(Vec<usize>, BTreeSet<usize>, bool)> = Vec::new();
    for start in 0..points.len() {
        if !used[start] || graph_of[start] != usize::MAX {
            continue;
        }
        let (mut members, mut stack) = (Vec::new(), vec![start]);
        graph_of[start] = graphs.len();
        while let Some(i) = stack.pop() {
            members.push(i);
            for &n in &points[i].neighbours {
                if used[n] && graph_of[n] == usize::MAX {
                    graph_of[n] = graphs.len();
                    stack.push(n);
                }
            }
        }
        let ends: BTreeSet<usize> = members.iter().filter_map(|&i| points[i].control_node).collect();
        let centred = members.iter().any(|&i| points[i].control_node.is_none());
        graphs.push((members, ends, centred));
    }
    for (index, (members, ends, centred)) in graphs.iter().enumerate() {
        let preferred = |other: usize| {
            let (_, other_ends, other_centred) = &graphs[other];
            other_ends == ends && (other_centred < centred || (other_centred == centred && other < index))
        };
        if ends.len() >= 2 && (0..graphs.len()).any(|other| other != index && preferred(other)) {
            for &i in members {
                used[i] = false;
            }
        }
    }
}

/// How near a drawn road must stay to a navigation link all along to be the same road, metres: a lane.
pub(super) const PREFAB_ROAD_ALONG: f32 = 4.0;

/// Whether the line from `a` to `b` stays within `tolerance` of the `segments` all along (checked every few
/// metres).
pub(super) fn runs_along(a: Point, b: Point, segments: &[(Point, Point)], tolerance: f32) -> bool {
    let length = (b[0] - a[0]).hypot(b[1] - a[1]);
    let steps = (length / 2.0).ceil().max(1.0) as usize;
    (0..=steps).all(|step| {
        let t = step as f32 / steps as f32;
        let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        segments.iter().any(|&(s, e)| distance_to_segment(p, s, e) <= tolerance)
    })
}

pub(super) fn distance_to_segment(p: Point, a: Point, b: Point) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length2 = dx * dx + dy * dy;
    let t = if length2 == 0.0 { 0.0 } else { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length2).clamp(0.0, 1.0) };
    (p[0] - (a[0] + dx * t)).hypot(p[1] - (a[1] + dy * t))
}

/// Whether a prefab is a site off the road rather than a junction on it: a filling station, a service shop,
/// a garage, a car park, a hotel (as its spawn points say).
pub(super) fn is_site(prefab: &Prefab) -> bool {
    use SpawnKind::{Fuel, Garage, GarageForSale, Hotel, Parking, Service};
    prefab
        .spawn_points
        .iter()
        .any(|point| matches!(point.kind, Fuel | Service | Garage | GarageForSale | Parking | Hotel))
}

/// A prefab's roads, in its own space, each with its class ([`segment_class`], from `distances` by point,
/// from [`prefab_point_classes`]; a local road where there's no road near, and at most a local road in a
/// site: a filling station's or a service shop's lanes, though motorway ramps lead to them) and its width.
///
/// Its road segments are chained into pieces, from end to end or to where they meet others or change
/// class or width, and each piece is drawn as a smooth curve ([`smooth_piece`]): at the prefab's ends
/// that something joins (`joined`, by prefab node) along the direction the road there comes in, so a
/// junction flows on from its roads as the game's own curves do, rather than as the straight lines between
/// its few points. (An end nothing joins has a direction that means nothing: a bus station's dead end
/// would hook off sideways.) Where pieces split one road
/// between them (a motorway forking into its two carriageways, a slip road leaving a carriageway), they
/// start side by side across it, each in its own lanes, rather than all from its middle.
pub(super) fn prefab_roads(
    prefab: &Prefab,
    distances: &[[f32; CLASSES]],
    joined: &[bool],
) -> Vec<(Vec<Point>, RoadClass, f32)> {
    prefab_road_lines(prefab, distances, joined, &[])
        .into_iter()
        .map(|(line, _, class, width)| (line, class, width))
        .collect()
}

/// The road meeting a prefab's end, as the map draws it: how wide (metres), and how far to the right of the end,
/// facing into the prefab, its line runs (metres; a one-way road's lane lies off the road's line).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeetingRoad {
    pub width: f32,
    pub across: f32,
}

/// The roads the map draws in `prefab`, in its own space, `joined` and `meeting_roads` as for [`prefab_road_lines`]:
/// each line, the prefab's ends it runs between (none where it ends inside), and its width (m). For audits
/// (examples/fuel_prefab_audit).
pub fn prefab_drawn_roads(
    prefab: &Prefab,
    joined: &[bool],
    meeting_roads: &[Option<MeetingRoad>],
) -> Vec<(Vec<Point>, [Option<usize>; 2], f32)> {
    prefab_road_lines(prefab, &[], joined, meeting_roads)
        .into_iter()
        .map(|(line, ends, _, width)| (line, ends, width))
        .collect()
}

/// A line of [`prefab_roads`], with the prefab's ends (nodes) it runs from and to: none where it ends inside.
pub(super) type PrefabRoadLine = (Vec<Point>, [Option<usize>; 2], RoadClass, f32);

/// [`prefab_roads`], each line with the prefab's ends it runs between. `meeting_roads`: the road ([`MeetingRoad`])
/// meeting each of its ends, by prefab node (none where another prefab or nothing meets it).
pub(super) fn prefab_road_lines(
    prefab: &Prefab,
    distances: &[[f32; CLASSES]],
    joined: &[bool],
    meeting_roads: &[Option<MeetingRoad>],
) -> Vec<PrefabRoadLine> {
    let points = &prefab.map_points;
    let place = is_site(prefab) || has_places(prefab);
    let free_standing = !joined.is_empty() && !joined.contains(&true);
    // Where the drawn road splits at a point inside ([`CentreFork`]), each branch is drawn from the trunk's
    // end, on the lanes leading to it, through the point (running beside the others up to it): no stub of
    // the whole road, no branches all starting from its middle. Each such piece, with where the point is
    // along it.
    let (pieces, through_centre) = branches_from_their_end(prefab, drawn_pieces(prefab, distances));

    // Each piece's control points: its ends at a prefab's ends on the lanes there (the prefab's lanes are where
    // the road really is: its node, and its drawn graph, may lie off them), so the roads there join on
    // exactly. A piece from one end to another ends on the lanes the way between them takes (where a
    // motorway splits into its carriageways, each carriageway's: they run on straight, though the drawn
    // graph is a V); any other, on all the lanes there, and moved across the road where pieces share it.
    let mut on_their_lanes: HashSet<(usize, bool)> = HashSet::new();
    let mut controls: Vec<Vec<Point>> = Vec::with_capacity(pieces.len());
    for (index, (piece, _)) in pieces.iter().enumerate() {
        let last = piece.len() - 1;
        let mut control: Vec<Point> = piece.iter().map(|&i| points[i].position).collect();
        for (at, other, start) in [(0, last, true), (last, 0, false)] {
            let Some(node) = points[piece[at]].control_node.filter(|&node| node < prefab.nodes.len()) else {
                continue;
            };
            let way = points[piece[other]]
                .control_node
                .filter(|&to| to != node && to < prefab.nodes.len())
                .and_then(|to| lanes::across(prefab, node, &lanes::lanes_between(prefab, node, to)));
            if way.is_some() {
                on_their_lanes.insert((index, start));
            }
            control[at] = way
                .or_else(|| lanes::across(prefab, node, &lanes::lanes_at(prefab, node)))
                .unwrap_or(prefab.nodes[node].position);
        }
        if let Some(&centre) = through_centre.get(&index) {
            let line: Vec<Point> = piece.iter().map(|&i| points[i].position).collect();
            control = beside_to_centre(&control, &line, centre);
        }
        controls.push(control);
    }
    let mut at_node: BTreeMap<usize, Vec<(usize, bool)>> = BTreeMap::new();
    for (index, (piece, _)) in pieces.iter().enumerate() {
        let (first, last) = (piece[0], piece[piece.len() - 1]);
        if first == last {
            continue;
        }
        for (point, start) in [(first, true), (last, false)] {
            if let Some(node) = points[point].control_node.filter(|&node| node < prefab.nodes.len()) {
                at_node.entry(node).or_default().push((index, start));
            }
        }
    }
    for (node_index, ends) in &at_node {
        // Pieces on their own lanes are already side by side, where their lanes are.
        if ends.iter().any(|end| on_their_lanes.contains(end)) {
            continue;
        }
        let node = &prefab.nodes[*node_index];
        let width_of = |index: usize| f32::from_bits(pieces[index].1.1);
        let road_width = node.lanes as f32 * LANE_WIDTH;
        let shared: f32 = ends.iter().map(|&(index, _)| width_of(index)).sum();
        if ends.len() < 2 || shared > road_width + SHARED_ROAD_SLACK {
            continue;
        }
        // Across the road, by where each piece leads (its far end).
        let node_index = *node_index;
        let Some(out) = unit(node.direction) else { continue };
        let across = [-out[1], out[0]];
        let lateral = |p: Point| (p[0] - node.position[0]) * across[0] + (p[1] - node.position[1]) * across[1];
        let mut ends = ends.clone();
        ends.sort_by(|&(a, a_start), &(b, b_start)| {
            let far_end = |index: usize, start: bool| {
                let piece = &controls[index];
                if start { piece[piece.len() - 1] } else { piece[0] }
            };
            lateral(far_end(a, a_start)).total_cmp(&lateral(far_end(b, b_start)))
        });
        // A road of two carriageways (a motorway's), met by two pieces (a roundabout's way in and out): one
        // on each carriageway, where its lanes are.
        if let (Some((left, right)), [first, second]) = (lanes::carriageways_at(prefab, node_index), &ends[..]) {
            for (&(index, start), at) in [(first, left), (second, right)] {
                let piece = &mut controls[index];
                let end = if start { 0 } else { piece.len() - 1 };
                piece[end] = at;
            }
            continue;
        }
        let mut from = -shared / 2.0;
        for (index, start) in ends {
            let offset = from + width_of(index) / 2.0;
            from += width_of(index);
            let piece = &mut controls[index];
            let at = if start { 0 } else { piece.len() - 1 };
            piece[at] = [piece[at][0] + across[0] * offset, piece[at][1] + across[1] * offset];
        }
    }

    // Where a piece ends at a prefab's end, it runs along the road there; where it meets others inside
    // the prefab, on smoothly into whichever goes on straightest, if any does.
    let mut meeting: HashMap<usize, Vec<Point>> = HashMap::new();
    for (index, (piece, _)) in pieces.iter().enumerate() {
        let control = &controls[index];
        let n = control.len();
        meeting.entry(piece[0]).or_default().extend(direction(control[0], control[1]));
        meeting.entry(piece[piece.len() - 1]).or_default().extend(direction(control[n - 1], control[n - 2]));
    }
    // The direction into a piece at its end at `point`, `away` being its first step from there.
    let into = |point: usize, away: Point| -> Point {
        let end = points[point].control_node.filter(|&node| joined.get(node) == Some(&true));
        if let Some(node) = end.and_then(|node| prefab.nodes.get(node))
            && let Some(out) = unit(node.direction)
        {
            return if out[0] * away[0] + out[1] * away[1] > 0.0 { out } else { [-out[0], -out[1]] };
        }
        let straight_on = meeting
            .get(&point)
            .into_iter()
            .flatten()
            .map(|&other| (geometry::turn(away, [-other[0], -other[1]]), other))
            .filter(|&(angle, _)| angle < geometry::STROKE_TURN)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        match straight_on {
            Some((_, other)) => unit([away[0] - other[0], away[1] - other[1]]).unwrap_or(away),
            None => away,
        }
    };

    let mut roads = Vec::with_capacity(pieces.len());
    for ((piece, (class, width)), control) in pieces.iter().zip(controls) {
        let n = control.len();
        let (first, last) = (piece[0], piece[n - 1]);
        let closed = first == last && n > 2;
        let (start, end) = if closed {
            let through = direction(control[n - 2], control[1]).unwrap_or([1.0, 0.0]);
            (through, through)
        } else {
            let away_start = direction(control[0], control[1]).unwrap_or([1.0, 0.0]);
            let away_end = direction(control[n - 1], control[n - 2]).unwrap_or([1.0, 0.0]);
            let end = into(last, away_end);
            (into(first, away_start), [-end[0], -end[1]])
        };
        let ends = (points[first].control_node, points[last].control_node);
        let carriageways = match ends {
            (Some(from), Some(to)) if from != to => carriageway_pieces(prefab, from, to, &control),
            _ => None,
        };
        let node_at = |point: usize| points[point].control_node.filter(|&node| node < prefab.nodes.len());
        let between = [node_at(first), node_at(last)];
        // A road drawn from the navigation graph (the map gives the prefab none) where nothing joins any of the
        // prefab's ends (set beside the road, as decoration: a filling station's pump island, a warehouse's yard)
        // leads nowhere, and isn't drawn (`gas_station_02_at`'s by an Austrian service area came out a white
        // blob 16 m long and wide; owner 2026-10-22). In a place's prefab, nor is one none of whose own ends
        // anything joins (a forecourt's lanes). A place's way through is the road it lies on, as wide as the
        // roads meeting its ends, not as its ends' lanes say (`gas_station_02_mixed_at`'s four lanes between
        // roads of one or two).
        let navigation = piece.iter().all(|&i| points[i].navigation_only);
        let unjoined = !between.iter().flatten().any(|&node| joined.get(node) != Some(&false));
        if navigation && (free_standing || (place && unjoined)) {
            continue;
        }
        // It ends where the roads meeting it are drawn, so it runs on from them without a step (a one-way road's
        // lane lies off its line; the place's lanes there, both ways, round it).
        let through = place && navigation;
        let meets = |end: Option<usize>| end.and_then(|node| meeting_roads.get(node).copied().flatten());
        let road_width = between.iter().filter_map(|&end| meets(end)).map(|road| road.width).reduce(f32::min);
        if let Some(road_width) = road_width.filter(|_| through) {
            let mut control = control.clone();
            let last = control.len() - 1;
            for (at, end) in [(0, between[0]), (last, between[1])] {
                if let (Some(node), Some(road)) = (end, meets(end))
                    && let Some(into) = unit(prefab.nodes[node].direction)
                {
                    let position = prefab.nodes[node].position;
                    control[at] = [position[0] - into[1] * road.across, position[1] + into[0] * road.across];
                }
            }
            roads.push((smooth_piece(&control, start, end), between, *class, road_width.min(f32::from_bits(*width))));
            continue;
        }
        match carriageways {
            Some(carriageways) => {
                for (control, width) in carriageways {
                    roads.push((smooth_piece(&control, start, end), between, *class, width));
                }
            }
            None => roads.push((smooth_piece(&control, start, end), between, *class, f32::from_bits(*width))),
        }
    }
    roads
}

/// How finely a prefab's lane curves are followed for their heights: points along each.
pub(super) const LANE_STEPS: usize = 8;
/// How far from a lane a junction's road may be drawn and still run along it, metres: a road's middle lies
/// between its lanes.
pub(super) const LANE_NEAR: f32 = 5.0;
/// A road runs along a lane heading within about 37° of its way, or of the other way (the cosine).
pub(super) const LANE_ALIGNED: f32 = 0.8;

/// A prefab's lane curves, as points each with its height, where they lie at different heights in the
/// prefab itself, more than [`CLEARANCE`] apart (a road over another inside it): `None` where they're all
/// about level, so its roads are as high as its ends.
pub(super) fn lanes_by_height(prefab: &Prefab) -> Option<Vec<Vec<(Point, f32)>>> {
    let heights = prefab.curves.iter().flat_map(|curve| curve.heights);
    let (low, high) = heights.fold((f32::MAX, f32::MIN), |(low, high), height| (low.min(height), high.max(height)));
    (high - low > CLEARANCE).then(|| prefab.curves.iter().map(|curve| curve.points(LANE_STEPS)).collect())
}

/// How high each of `line`'s points is (in the prefab's own space), from the `lanes` ([`lanes_by_height`])
/// it runs along: the nearest lane within [`LANE_NEAR`] running its way (or the other way), at that point
/// along it. A road crossing over another meets the other's lanes across its way, so it takes its own.
/// `None` where no lane runs along it.
pub(super) fn lane_heights(lanes: &[Vec<(Point, f32)>], line: &[Point]) -> Vec<Option<f32>> {
    (0..line.len())
        .map(|at| {
            let way = direction(line[at.saturating_sub(1)], line[(at + 1).min(line.len() - 1)])?;
            let mut nearest: Option<(f32, f32)> = None;
            for pair in lanes.iter().flat_map(|lane| lane.windows(2)) {
                let ((a, a_height), (b, b_height)) = (pair[0], pair[1]);
                let Some(along) = direction(a, b) else { continue };
                if (along[0] * way[0] + along[1] * way[1]).abs() < LANE_ALIGNED {
                    continue;
                }
                let (gap, _, t) = closest_between(line[at], line[at], a, b);
                if gap < LANE_NEAR && nearest.is_none_or(|(best, _)| gap < best) {
                    nearest = Some((gap, a_height + (b_height - a_height) * t));
                }
            }
            nearest.map(|(_, height)| height)
        })
        .collect()
}

/// The heights along `line`, climbing evenly from `from` at its start to `to` at its end.
pub(super) fn climbing(line: &[Point], from: f32, to: f32) -> Vec<f32> {
    let total = line_length(line);
    let mut along = 0.0;
    let mut heights = Vec::with_capacity(line.len());
    for (index, &point) in line.iter().enumerate() {
        if index > 0 {
            along += distance(line[index - 1], point);
        }
        heights.push(if total > 0.0 { from + (to - from) * along / total } else { from });
    }
    heights
}

/// A value at `p` from `values` known at points (each a point and its value): the value at a point there,
/// and between, weighted by how near each is (inverse square distance). 0 with none known.
pub(super) fn blended(values: &[(Point, f32)], p: Point) -> f32 {
    let (mut sum, mut weights) = (0.0, 0.0);
    for &(at, value) in values {
        let squared = (at[0] - p[0]).powi(2) + (at[1] - p[1]).powi(2);
        if squared < 1e-6 {
            return value;
        }
        sum += value / squared;
        weights += 1.0 / squared;
    }
    if weights > 0.0 { sum / weights } else { 0.0 }
}

/// A prefab's drawn road segments chained into pieces (by the map points along each), each with its class
/// and width ([`prefab_roads`]).
pub(super) fn drawn_pieces(prefab: &Prefab, distances: &[[f32; CLASSES]]) -> Vec<(Vec<usize>, (RoadClass, u32))> {
    let points = &prefab.map_points;
    let used = prefab_road_points(prefab);
    let far = [f32::INFINITY; CLASSES];
    let distance_of = |i: usize| distances.get(i).unwrap_or(&far);
    let site = is_site(prefab);
    let node_of = |i: usize| points[i].control_node.and_then(|node| prefab.nodes.get(node));

    // A point's lanes, or its end's: always its end's for the navigation graph, whose lane counts don't
    // match the roads (the road past a filling station would come out half as wide as the roads either side).
    let lanes = |i: usize| {
        let end = node_of(i).map(|node| node.lanes);
        match points[i].kind {
            MapPointKind::Road(_) if points[i].navigation_only && end.is_some() => end,
            MapPointKind::Road(Some(lanes)) => Some(lanes),
            _ => end,
        }
    };
    // A segment's lanes: from end to end, the fewer (a slip road's one lane leaving a four-lane end, three
    // of which go on as the motorway); from an end into the prefab, the end's (the road coming in), unless
    // the road splits there (a roundabout's way in and way out, each one direction of a dual
    // carriageway): then each its own, as the point inside says (no more than the end's); otherwise
    // either's.
    // How many drawn links meet at each point (listed from either side).
    let mut links: HashSet<(usize, usize)> = HashSet::new();
    for i in (0..points.len()).filter(|&i| used[i]) {
        links.extend(points[i].neighbours.iter().filter(|&&n| used[n] && n != i).map(|&n| (i.min(n), i.max(n))));
    }
    let mut degree = vec![0; points.len()];
    for &(a, b) in &links {
        degree[a] += 1;
        degree[b] += 1;
    }
    let splits = |end: usize| degree[end] > 1;
    let into = |end: usize, inside: usize| match (lanes(end), lanes(inside)) {
        (Some(end_lanes), Some(own)) if splits(end) => Some(own.min(end_lanes)),
        (end_lanes, own) => end_lanes.or(own),
    };
    let segment_lanes = |i: usize, n: usize| match (node_of(i).is_some(), node_of(n).is_some()) {
        (true, true) => lanes(i).into_iter().chain(lanes(n)).min(),
        (true, false) => into(i, n),
        (false, true) => into(n, i),
        (false, false) => lanes(i).or(lanes(n)),
    };

    // Links may be listed from one end or both: each is drawn once.
    let mut segments = Vec::new();
    let mut seen = HashSet::new();
    for i in (0..points.len()).filter(|&i| used[i]) {
        for &n in points[i].neighbours.iter().filter(|&&n| used[n] && seen.insert((i.min(n), i.max(n)))) {
            let lanes = segment_lanes(i, n).unwrap_or(2).max(1);
            let width = lanes as f32 * LANE_WIDTH;
            let class = match segment_class(distance_of(i), distance_of(n), lanes).unwrap_or(RoadClass::Local) {
                RoadClass::Motorway | RoadClass::Trunk if site => RoadClass::Local,
                class => class,
            };
            segments.push((i, n, (class, width.to_bits())));
        }
    }
    chain_segments(points.len(), &segments, |i| points[i].control_node.is_some())
}

/// Where a junction's drawn road splits at a point inside it (not one of its ends): one end there, the
/// trunk, whose lanes lead to (or come from) every other end there, and the branches to those other
/// ends, between which no lanes run (a road dividing into a loop's way in and way out; a motorway into
/// the motorway and an exit, or the two joining). Drawn as its graph has it, a stub of the whole road
/// runs from the trunk to that point and the branches all start from its middle, overlapping into a
/// lump. A crossing drawn through a centre point (every arm leading to every other) isn't one.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct CentreFork {
    /// The point inside where it splits.
    pub(super) at: usize,
    /// The piece from the trunk end to it.
    pub(super) trunk: usize,
    /// The pieces from it to the other ends.
    pub(super) branches: Vec<usize>,
}

/// The centre forks among a prefab's drawn `pieces` ([`CentreFork`]): only where each arm is one piece
/// from the point to an end.
pub(super) fn centre_forks<K>(prefab: &Prefab, pieces: &[(Vec<usize>, K)]) -> Vec<CentreFork> {
    let points = &prefab.map_points;
    let end_node = |point: usize| points[point].control_node.filter(|&node| node < prefab.nodes.len());
    let mut arms: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
    for (index, (piece, _)) in pieces.iter().enumerate() {
        let (first, last) = (piece[0], piece[piece.len() - 1]);
        if first == last {
            continue;
        }
        for (inside, end) in [(first, last), (last, first)] {
            if end_node(inside).is_none() {
                arms.entry(inside).or_default().push((index, end));
            }
        }
    }
    let mut forks = Vec::new();
    for (at, arms) in arms {
        if arms.len() < 3 {
            continue;
        }
        let Some(nodes) = arms.iter().map(|&(_, end)| end_node(end)).collect::<Option<Vec<usize>>>() else {
            continue;
        };
        let connected = |a: usize, b: usize| !lanes::lanes_between(prefab, a, b).is_empty();
        let trunks: Vec<usize> = (0..nodes.len())
            .filter(|&t| {
                let others: Vec<usize> = (0..nodes.len()).filter(|&o| o != t).collect();
                others.iter().all(|&o| connected(nodes[t], nodes[o]))
                    && others.iter().all(|&a| others.iter().all(|&b| a == b || !connected(nodes[a], nodes[b])))
            })
            .collect();
        let [trunk] = trunks[..] else { continue };
        forks.push(CentreFork {
            at,
            trunk: arms[trunk].0,
            branches: arms.iter().enumerate().filter(|&(arm, _)| arm != trunk).map(|(_, &(piece, _))| piece).collect(),
        });
    }
    forks
}

/// A prefab's drawn pieces: each its map points and its key (class and width).
pub(super) type Pieces<K> = Vec<(Vec<usize>, K)>;

/// `pieces` with each [`CentreFork`]'s trunk and branches replaced by one piece per branch: from the trunk's
/// end through the point where the road splits on to the branch's end, with the branch's class and width.
/// And for each such piece (by its index), where the point is along it (its index in the piece).
pub(super) fn branches_from_their_end<K: Copy>(
    prefab: &Prefab,
    pieces: Vec<(Vec<usize>, K)>,
) -> (Pieces<K>, HashMap<usize, usize>) {
    let forks = centre_forks(prefab, &pieces);
    let mut gone: HashSet<usize> = HashSet::new();
    let mut added: Vec<(Vec<usize>, K, usize)> = Vec::new();
    // A piece from its end `first` on (as it is, or turned round).
    let from = |piece: &[usize], first: usize| -> Vec<usize> {
        if piece[0] == first { piece.to_vec() } else { piece.iter().rev().copied().collect() }
    };
    for fork in &forks {
        // Two forks sharing a piece (one right after another): left as drawn.
        if gone.contains(&fork.trunk) || fork.branches.iter().any(|branch| gone.contains(branch)) {
            continue;
        }
        let trunk = &pieces[fork.trunk].0;
        let trunk_end = if trunk[0] == fork.at { trunk[trunk.len() - 1] } else { trunk[0] };
        let to_centre = from(trunk, trunk_end);
        for &branch in &fork.branches {
            let mut through = to_centre.clone();
            through.extend(&from(&pieces[branch].0, fork.at)[1..]);
            added.push((through, pieces[branch].1, to_centre.len() - 1));
        }
        gone.insert(fork.trunk);
        gone.extend(&fork.branches);
    }
    let mut out: Vec<(Vec<usize>, K)> =
        pieces.into_iter().enumerate().filter(|(index, _)| !gone.contains(index)).map(|(_, piece)| piece).collect();
    let mut centres = HashMap::new();
    for (piece, key, centre) in added {
        centres.insert(out.len(), centre);
        out.push((piece, key));
    }
    (out, centres)
}

/// A branch drawn from the trunk's end through the point where the road splits ([`branches_from_their_end`]),
/// `line` its points as drawn and `control` with its ends on its lanes: its points between moved across
/// as its start was (onto its lanes, beside the other branches) all the way to that point (`centre`, its
/// index), then easing back onto its own line by its end.
pub(super) fn beside_to_centre(control: &[Point], line: &[Point], centre: usize) -> Vec<Point> {
    let n = line.len();
    let Some(way) = (n >= 3).then(|| direction(line[0], line[1])).flatten() else { return control.to_vec() };
    let shift = lanes::right_of(way, [control[0][0] - line[0][0], control[0][1] - line[0][1]]);
    let mut along = vec![0.0];
    for pair in line.windows(2) {
        along.push(along.last().unwrap() + distance(pair[0], pair[1]));
    }
    let (at_centre, total) = (along[centre], along[n - 1]);
    let shifts: Vec<f32> = along
        .iter()
        .map(|&at| {
            if at <= at_centre {
                shift
            } else {
                shift * (1.0 - (at - at_centre) / (total - at_centre).max(f32::EPSILON))
            }
        })
        .collect();
    let mut moved = geometry::offset_line_by(line, &shifts);
    moved[0] = control[0];
    moved[n - 1] = control[n - 1];
    moved
}

/// Where a prefab's drawn road splits at a centre point ([`CentreFork`]), in the prefab's space: to audit.
pub(crate) fn prefab_centre_forks(prefab: &Prefab) -> Vec<Point> {
    let pieces = drawn_pieces(prefab, &[]);
    centre_forks(prefab, &pieces).iter().map(|fork| prefab.map_points[fork.at].position).collect()
}

/// A piece from the prefab's end `from` to its end `to` (its control points `control`), where the prefab's
/// lanes at both ends are two carriageways (a motorway passing through it: a rest area's lay-bys, a sign
/// gantry): drawn as those two carriageways, each from its lanes at one end to its lanes at the other, at
/// its own width, so the motorway's carriageways either side run straight on through it. (Drawn as one
/// line down the middle, as its drawn graph has it, they'd run into a narrower road and out again.) Each
/// keeps the piece's shape, moved across onto its lanes. `None` for any other piece.
pub(super) fn carriageway_pieces(
    prefab: &Prefab,
    from: usize,
    to: usize,
    control: &[Point],
) -> Option<[(Vec<Point>, f32); 2]> {
    lanes::carriageways_at(prefab, from)?;
    lanes::carriageways_at(prefab, to)?;
    // One way through: where its lanes are as they go in at `a` and come out at `b`, and how many.
    let way = |a: usize, b: usize| -> Option<(Point, Point, usize)> {
        let going_in = lanes::lanes_driven(prefab, a, b, true);
        let coming_out = lanes::lanes_driven(prefab, b, a, false);
        if going_in.is_empty() || coming_out.is_empty() {
            return None;
        }
        Some((lanes::across(prefab, a, &going_in)?, lanes::across(prefab, b, &coming_out)?, going_in.len()))
    };
    let (there_from, there_to, there_lanes) = way(from, to)?;
    let (back_to, back_from, back_lanes) = way(to, from)?;
    // The piece moved across from its line onto `start` at its first point and `end` at its last, easing in
    // between (by how far along it each point is).
    let moved = |start: Point, end: Point| -> Vec<Point> {
        let n = control.len();
        let (Some(first_way), Some(last_way)) =
            (direction(control[0], control[1]), direction(control[n - 2], control[n - 1]))
        else {
            return vec![start, end];
        };
        let right_of = |way: Point, v: Point| lanes::right_of(way, v);
        let shift_start = right_of(first_way, [start[0] - control[0][0], start[1] - control[0][1]]);
        let shift_end = right_of(last_way, [end[0] - control[n - 1][0], end[1] - control[n - 1][1]]);
        let mut along = vec![0.0];
        for pair in control.windows(2) {
            along.push(along.last().unwrap() + distance(pair[0], pair[1]));
        }
        let total = along.last().copied().unwrap_or(0.0).max(f32::EPSILON);
        let shifts: Vec<f32> = along.iter().map(|at| shift_start + (shift_end - shift_start) * at / total).collect();
        let mut moved = geometry::offset_line_by(control, &shifts);
        // Exactly on the lanes at the ends, where the roads either side meet them.
        moved[0] = start;
        moved[n - 1] = end;
        moved
    };
    Some([
        (moved(there_from, there_to), there_lanes as f32 * LANE_WIDTH),
        (moved(back_from, back_to), back_lanes as f32 * LANE_WIDTH),
    ])
}

/// The lines a road of a look is drawn as: how far each lies to the right of the road's line, and how wide
/// it is (metres). Two, one per carriageway, where the look's directions lie apart (a motorway's central
/// reservation: lanes.rs); one, on its lanes' middle, otherwise.
pub(super) fn drawn_lines(
    measured: Option<&lanes::LookOffset>,
    look: Option<&crate::world::RoadLook>,
) -> Vec<(f32, f32)> {
    if let Some(split) = measured.and_then(lanes::LookOffset::split) {
        return vec![
            (split.left, split.left_lanes as f32 * LANE_WIDTH),
            (split.right, split.right_lanes as f32 * LANE_WIDTH),
        ];
    }
    let width = look.map_or(2.0 * LANE_WIDTH, |look| look.width());
    vec![(measured.map_or(0.0, lanes::LookOffset::trusted), width)]
}

/// How much wider than the road at a prefab's end the pieces leaving it may be together and still be
/// taken to share it, metres.
pub(super) const SHARED_ROAD_SLACK: f32 = 0.5;

/// A junction piece's curve: a point about every this many metres along a bend.
pub(super) const JUNCTION_CURVE_STEP: f32 = 4.0;

/// A smooth curve through a piece's control points: cubic Hermite spans between them (as the game's road
/// curves, with tangents as long as each span), leaving along `start` and arriving along `end` (unit
/// directions of travel), through the points between along the line from the one before to the one after.
/// A straight span stays two points.
pub(super) fn smooth_piece(control: &[Point], start: Point, end: Point) -> Vec<Point> {
    let n = control.len();
    let tangent = |i: usize| match i {
        0 => start,
        _ if i == n - 1 => end,
        _ => direction(control[i - 1], control[i + 1]).unwrap_or(start),
    };
    let mut curve = vec![control[0]];
    for i in 0..n - 1 {
        let (p0, p1) = (control[i], control[i + 1]);
        let length = distance(p0, p1);
        let (t0, t1) = (tangent(i), tangent(i + 1));
        let chord = [p1[0] - p0[0], p1[1] - p0[1]];
        let bend = geometry::turn(t0, chord).max(geometry::turn(t1, chord));
        let steps = if bend < 0.01 { 1 } else { ((length / JUNCTION_CURVE_STEP).ceil() as usize).clamp(2, 32) };
        let (m0, m1) = ([t0[0] * length, t0[1] * length], [t1[0] * length, t1[1] * length]);
        curve.extend((1..=steps).map(|step| {
            let s = step as f32 / steps as f32;
            let (s2, s3) = (s * s, s * s * s);
            let (h00, h10, h01, h11) = (2.0 * s3 - 3.0 * s2 + 1.0, s3 - 2.0 * s2 + s, -2.0 * s3 + 3.0 * s2, s3 - s2);
            [
                h00 * p0[0] + h10 * m0[0] + h01 * p1[0] + h11 * m1[0],
                h00 * p0[1] + h10 * m0[1] + h01 * p1[1] + h11 * m1[1],
            ]
        }));
    }
    curve
}

/// Segments (a, b, key) chained into pieces of points: on through every point where exactly two segments
/// with the same key meet and `breaks` doesn't say stop; anywhere else (an end, a crossing, a change of
/// key) a piece ends. A loop with nowhere to break comes out closed, its first point again at its end.
pub(super) fn chain_segments<K: Copy + PartialEq>(
    count: usize,
    segments: &[(usize, usize, K)],
    breaks: impl Fn(usize) -> bool,
) -> Vec<(Vec<usize>, K)> {
    let mut incident = vec![Vec::new(); count];
    for (index, &(a, b, _)) in segments.iter().enumerate() {
        incident[a].push(index);
        incident[b].push(index);
    }
    let through =
        |p: usize| !breaks(p) && incident[p].len() == 2 && segments[incident[p][0]].2 == segments[incident[p][1]].2;
    let mut done = vec![false; segments.len()];
    let walk = |from: usize, first: usize, done: &mut Vec<bool>| {
        let (mut piece, mut at, mut segment) = (vec![from], from, first);
        loop {
            done[segment] = true;
            let (a, b, _) = segments[segment];
            at = if a == at { b } else { a };
            piece.push(at);
            if !through(at) {
                break;
            }
            match incident[at].iter().copied().find(|&next| !done[next]) {
                Some(next) => segment = next,
                None => break,
            }
        }
        (piece, segments[first].2)
    };
    let mut pieces = Vec::new();
    for p in (0..count).filter(|&p| !through(p)) {
        for &segment in &incident[p] {
            if !done[segment] {
                pieces.push(walk(p, segment, &mut done));
            }
        }
    }
    for segment in 0..segments.len() {
        if !done[segment] {
            pieces.push(walk(segments[segment].0, segment, &mut done));
        }
    }
    pieces
}

pub(super) fn unit(v: Point) -> Option<Point> {
    let length = v[0].hypot(v[1]);
    (length > 1e-6).then(|| [v[0] / length, v[1] / length])
}

/// The unit direction from `a` to `b`, if they're apart.
pub(super) fn direction(a: Point, b: Point) -> Option<Point> {
    unit([b[0] - a[0], b[1] - a[1]])
}
