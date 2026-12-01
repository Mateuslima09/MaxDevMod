use super::*;

/// A piece's shapes as they show, never stopped.
fn shown_water_now(piece: &WaterPiece, covers: &[[Vertex; 4]]) -> Vec<Vec<Vec<Point>>> {
    shown_water(piece, covers, &std::sync::atomic::AtomicBool::new(false))
}
use crate::prefab::{NavCurve, PrefabNode, SpawnPoint, Trigger};

fn line(points: &[Point], width: f32) -> RoadLine {
    let heights = vec![0.0; points.len()];
    RoadLine { points: points.to_vec(), heights, class: RoadClass::Local, width, minzoom: 0, level: 0, tunnel: false }
}

#[test]
fn a_lane_dropped_at_a_node_narrows_away_along_the_road_after_it() {
    // Out of a three-lane road onto a two-lane road, 40 m long.
    let roads = vec![line(&[[-50.0, 0.0], [0.0, 0.0]], 12.0), line(&[[0.0, 0.0], [40.0, 0.0]], 8.0)];
    let roads = taper_lane_changes(roads, &mut 0);
    let after: Vec<&RoadLine> = roads.iter().filter(|road| road.points[0][0] >= 0.0).collect();
    // Wide where it leaves the wider line, its own width by its end, narrowing all the way.
    assert!(after.len() > 4);
    assert!(after[0].width > 11.0 && after.last().unwrap().width < 8.5);
    assert!(after.windows(2).all(|pair| pair[1].width < pair[0].width));
    // Still one line end to end.
    assert_eq!(after[0].points[0], [0.0, 0.0]);
    assert_eq!(after.last().unwrap().points.last(), Some(&[40.0, 0.0]));
    assert!(after.windows(2).all(|pair| pair[0].points.last() == pair[1].points.first()));
}

#[test]
fn a_lane_opening_on_one_side_moves_the_road_over_as_it_widens() {
    // A two-lane one-way road, then a three-lane one, each on its lanes' middle: the lane opens on the
    // right (+z, heading +x), so the wider road's middle lies 2.25 m right of the narrower one's.
    let roads = vec![line(&[[-40.0, 0.0], [0.0, 0.0]], 8.0), line(&[[0.0, 2.25], [50.0, 2.25]], 12.0)];
    let mut count = 0;
    let roads = taper_lane_changes(roads, &mut count);
    assert_eq!(count, 1);
    let before: Vec<&RoadLine> = roads.iter().filter(|road| road.points[0][0] < 0.0).collect();
    // Its own width and middle where it starts; the wider road's where it meets it.
    assert_eq!(before[0].points[0], [-40.0, 0.0]);
    assert_eq!(before[0].width, 8.0);
    let last = before.last().unwrap();
    assert!(last.width > 11.5);
    assert!(distance(*last.points.last().unwrap(), [0.0, 2.25]) < 1e-4);
    // Its left edge carries on nearly straight (the map's lanes are 4 m, the game's 4.5).
    for road in &before {
        for point in &road.points {
            assert!((point[1] - road.width / 2.0 + 4.0).abs() < 0.3, "{point:?} {}", road.width);
        }
    }
    // Either way round.
    let reversed = vec![line(&[[0.0, 0.0], [-40.0, 0.0]], 8.0), line(&[[50.0, 2.25], [0.0, 2.25]], 12.0)];
    let roads = taper_lane_changes(reversed, &mut count);
    assert!(roads.iter().any(|road| road.width > 11.5 && distance(road.points[0], [0.0, 2.25]) < 1e-4));
}

#[test]
fn a_road_forking_side_by_side_is_no_lane_change() {
    // A three-lane road carried on by a two-lane road on its left lanes and a slip road on its right.
    let roads = vec![
        line(&[[-50.0, 0.0], [0.0, 0.0]], 12.0),
        line(&[[0.0, -2.25], [40.0, -2.25]], 8.0),
        line(&[[0.0, 4.5], [40.0, 10.0]], 4.0),
    ];
    let mut count = 0;
    assert_eq!(taper_lane_changes(roads, &mut count).len(), 3);
    assert_eq!(count, 0);
}

#[test]
fn lanes_beside_a_road_move_over_into_it() {
    // Three lanes, drawn as a two-lane line and a slip road's lane beside it, closing into a two-lane
    // road between them (heading +x; right is +z).
    let roads = vec![
        line(&[[-40.0, -2.25], [0.0, -2.25]], 8.0),
        line(&[[-40.0, 4.5], [0.0, 4.5]], 4.0),
        line(&[[0.0, 0.0], [50.0, 0.0]], 8.0),
    ];
    let mut count = 0;
    let roads = taper_lane_changes(roads, &mut count);
    assert_eq!(count, 2);
    // Each where it was at its far end, and within the road at the node.
    let end_of = |width: f32, from: Point| {
        let pieces: Vec<&RoadLine> =
            roads.iter().filter(|road| road.width == width && road.points[0][0] < 0.0).collect();
        let first = pieces.iter().find(|road| road.points[0] == from).expect("starts where it was");
        assert_eq!(first.points[0], from);
        *pieces.iter().map(|road| road.points.last().unwrap()).max_by(|a, b| a[0].total_cmp(&b[0])).unwrap()
    };
    assert!(distance(end_of(8.0, [-40.0, -2.25]), [0.0, 0.0]) < 1e-3);
    assert!(distance(end_of(4.0, [-40.0, 4.5]), [0.0, 2.0]) < 1e-3);
    // Carriageways on either side of a line with as many lanes stay where they are.
    let carriageways = vec![
        line(&[[-50.0, -6.5], [0.0, -6.5]], 8.0),
        line(&[[-50.0, 6.5], [0.0, 6.5]], 8.0),
        line(&[[0.0, 0.0], [40.0, 0.0]], 16.0),
    ];
    let mut none = 0;
    taper_lane_changes(carriageways, &mut none);
    assert_eq!(none, 0);
    // A road past a central reservation is no lane beside it.
    let apart = vec![line(&[[-50.0, 0.0], [0.0, 0.0]], 8.0), line(&[[0.0, 13.0], [40.0, 13.0]], 8.0)];
    assert_eq!(taper_lane_changes(apart, &mut count).len(), 2);
}

#[test]
fn a_lane_branching_off_where_the_road_narrows_is_no_matter() {
    // Out of a filling station: its through lanes run straight on into the road, its forecourt's
    // lane joins at an angle.
    let roads = vec![
        line(&[[-50.0, 0.0], [0.0, 0.0]], 12.0),
        line(&[[-30.0, 30.0], [0.0, 0.0]], 4.0),
        line(&[[0.0, 0.0], [40.0, 0.0]], 8.0),
    ];
    let mut count = 0;
    let roads = taper_lane_changes(roads, &mut count);
    assert_eq!(count, 1);
    assert!(roads.iter().any(|road| road.points[0][0] >= 0.0 && road.width > 11.0));
}

#[test]
fn a_road_hands_over_to_the_pieces_splitting_it() {
    // A 16 m road ending at [0, 0], carried on by two 8 m pieces side by side across its end, which
    // part ways (a roundabout's way in and way out).
    let roads = vec![
        line(&[[-50.0, 0.0], [0.0, 0.0]], 16.0),
        line(&[[0.0, -4.0], [16.0, -16.0]], 8.0),
        line(&[[16.0, 16.0], [0.0, 4.0]], 8.0),
    ];
    let mut count = 0;
    let roads = hand_over_splits(roads, &mut count);
    assert_eq!(count, 1);
    // The road stops half its width short; the pieces start that far back, still side by side.
    assert_eq!(roads[0].points.last(), Some(&[-8.0, 0.0]));
    assert_eq!(roads[1].points[0], [-8.0, -4.0]);
    assert_eq!(roads[2].points.last(), Some(&[-8.0, 4.0]));
    // One piece carrying a road on is no split.
    let one = vec![line(&[[-50.0, 0.0], [0.0, 0.0]], 16.0), line(&[[0.0, 0.0], [20.0, 0.0]], 8.0)];
    assert_eq!(hand_over_splits(one, &mut count)[0].points.last(), Some(&[0.0, 0.0]));
}

#[test]
fn pieces_splitting_a_road_on_lanes_wider_than_it_is_drawn_start_inside_it() {
    // A 16 m road ending at [0, 0] whose lanes lie wider than it's drawn (Italy's two-lane roads into a
    // motorway: the lanes' middles 6.5 m either side), carried on by its two halves on their lanes.
    let roads = vec![
        line(&[[-50.0, 0.0], [0.0, 0.0]], 16.0),
        line(&[[0.0, -6.5], [15.0, -6.5]], 8.0),
        line(&[[15.0, 6.5], [0.0, 6.5]], 8.0),
    ];
    let mut count = 0;
    let roads = hand_over_splits(roads, &mut count);
    assert_eq!(count, 1);
    assert_eq!(roads[0].points.last(), Some(&[-8.0, 0.0]));
    // Where the road stops, they start inside it, filling it (not past its edges with its round end
    // between them), then ease out onto their lanes, there 7.5 m past the node: half the 15 m piece.
    let right = &roads[1].points;
    let left: Vec<Point> = roads[2].points.iter().rev().copied().collect();
    for (piece, side) in [(right, -1.0), (&left, 1.0)] {
        assert!(distance(piece[0], [-8.0, 4.0 * side]) < 1e-4, "{:?}", piece[0]);
        assert_eq!(piece.last(), Some(&[15.0, 6.5 * side]));
        for point in piece.iter().filter(|point| point[0] >= 7.5) {
            assert!((point[1] - 6.5 * side).abs() < 1e-4, "{point:?}");
        }
        // Outwards all the way, and smoothly: parallel to the road where it starts, no corner along.
        assert!(piece.windows(2).all(|pair| (pair[1][1] - pair[0][1]) * side >= -1e-4));
        let ways: Vec<Point> = piece.windows(2).filter_map(|pair| direction(pair[0], pair[1])).collect();
        assert!(ways[0][1].abs() < 0.05, "{:?}", ways[0]);
        for pair in ways.windows(2) {
            assert!(geometry::turn(pair[0], pair[1]) < 0.1, "{pair:?}");
        }
    }
    assert!(roads.iter().all(|road| road.heights.len() == road.points.len()));
}

fn road(points: &[Point], heights: &[f32], class: RoadClass, width: f32) -> RoadLine {
    RoadLine { points: points.to_vec(), heights: heights.to_vec(), class, width, minzoom: 0, level: 0, tunnel: false }
}

/// A motorway on the ground heading +z, and a local road over it on a bridge, 10 m up.
fn bridge() -> Vec<RoadLine> {
    vec![
        road(&[[0.0, -60.0], [0.0, 60.0]], &[0.0, 0.0], RoadClass::Motorway, 16.0),
        road(&[[-60.0, 0.0], [60.0, 0.0]], &[10.0, 10.0], RoadClass::Local, 8.0),
    ]
}

fn of_class(roads: &[RoadLine], class: RoadClass) -> Vec<&RoadLine> {
    roads.iter().filter(|road| road.class == class).collect()
}

#[test]
fn a_road_over_another_is_raised_just_where_it_passes_over_it() {
    let mut raised = [0; ROAD_LEVELS as usize - 1];
    let roads = road_levels(bridge(), &mut raised);
    assert_eq!(raised, [1, 0, 0]);
    // The motorway as it was.
    let motorway = of_class(&roads, RoadClass::Motorway);
    assert_eq!(motorway.len(), 1);
    assert_eq!(motorway[0].points, [[0.0, -60.0], [0.0, 60.0]]);
    assert_eq!(motorway[0].level, 0);
    // The bridge's road: raised where the two show on top of one another (as wide as they're drawn at
    // zoom 15, with their casings: 18.7 m apart), to the 4 m step; on the ground either side, still one
    // line end to end, as high as it was.
    let local = of_class(&roads, RoadClass::Local);
    assert_eq!(local.iter().map(|road| road.level).collect::<Vec<_>>(), [0, 1, 0]);
    let (start, end) = (local[1].points[0], *local[1].points.last().unwrap());
    assert!(distance(start, [-20.0, 0.0]) < 1e-3 && distance(end, [20.0, 0.0]) < 1e-3, "{start:?} {end:?}");
    assert_eq!(local[0].points[0], [-60.0, 0.0]);
    assert_eq!(local[2].points.last(), Some(&[60.0, 0.0]));
    assert!(local.windows(2).all(|pair| pair[0].points.last() == pair[1].points.first()));
    assert!(local.iter().all(|road| road.heights.len() == road.points.len()));
    assert!(local.iter().flat_map(|road| &road.heights).all(|&height| height == 10.0));
}

#[test]
fn roads_level_where_they_meet_stay_on_the_ground() {
    // A slip road climbing beside the motorway from the ground to the bridge's road, joining it level.
    let mut roads = bridge();
    roads.push(road(&[[40.0, -80.0], [40.0, 0.0]], &[0.0, 10.0], RoadClass::Local, 4.0));
    let mut raised = [0; ROAD_LEVELS as usize - 1];
    let roads = road_levels(roads, &mut raised);
    assert_eq!(raised, [1, 0, 0]);
    assert!(roads.iter().filter(|road| road.points[0][0] == 40.0).all(|road| road.level == 0));
    // A motorway's carriageways on a hillside, one 5 m above the other, 12 m apart: side by side, never
    // over one another (though as wide as they're drawn further out, they touch).
    let hillside = vec![
        road(&[[-60.0, -6.0], [60.0, -6.0]], &[0.0, 0.0], RoadClass::Motorway, 8.0),
        road(&[[60.0, 6.0], [-60.0, 6.0]], &[5.0, 5.0], RoadClass::Motorway, 8.0),
    ];
    let mut none = [0; ROAD_LEVELS as usize - 1];
    assert_eq!(road_levels(hillside, &mut none).len(), 2);
    assert_eq!(none, [0, 0, 0]);
    // Roads crossing at a junction, the ground sloping a little.
    let crossing = vec![
        road(&[[0.0, -60.0], [0.0, 60.0]], &[0.0, 2.0], RoadClass::Motorway, 16.0),
        road(&[[-60.0, 0.0], [60.0, 0.0]], &[1.5, 0.5], RoadClass::Local, 8.0),
    ];
    let mut none = [0; ROAD_LEVELS as usize - 1];
    let roads = road_levels(crossing, &mut none);
    assert_eq!(none, [0, 0, 0]);
    assert_eq!(roads.len(), 2);
    assert_eq!(roads[1].points, [[-60.0, 0.0], [60.0, 0.0]]);
}

#[test]
fn a_road_over_a_bridge_is_raised_above_it() {
    // A third road, 20 m up, over both where they cross.
    let mut roads = bridge();
    roads.push(road(&[[-50.0, -50.0], [50.0, 50.0]], &[20.0, 20.0], RoadClass::Trunk, 12.0));
    let mut raised = [0; ROAD_LEVELS as usize - 1];
    let roads = road_levels(roads, &mut raised);
    assert_eq!(raised, [1, 1, 0]);
    let top = of_class(&roads, RoadClass::Trunk);
    assert_eq!(top.iter().map(|road| road.level).collect::<Vec<_>>(), [0, 2, 0]);
    assert_eq!(of_class(&roads, RoadClass::Local)[1].level, 1);
}

#[test]
fn heights_follow_the_lines_through_tapers() {
    let climbing = road(&[[0.0, 0.0], [40.0, 0.0]], &[0.0, 10.0], RoadClass::Local, 12.0);
    let pieces = tapered(climbing, (12.0, 0.0), (8.0, 0.0));
    assert!(pieces.len() > 4);
    for piece in &pieces {
        assert_eq!(piece.heights.len(), piece.points.len());
        for (point, height) in piece.points.iter().zip(&piece.heights) {
            assert!((height - point[0] / 4.0).abs() < 1e-4, "{point:?} {height}");
        }
    }
}

#[test]
fn a_junctions_road_over_another_inside_it_is_raised() {
    // As the game's hw3-2_x_hw3-2: a road straight through between its ends 0 and 2, 5 m up, over another
    // between its ends 1 and 3, 4 m down, with no point where they meet (its map points all at 0).
    let node = |position: Point, direction: Point| PrefabNode {
        height: 0.0,
        position,
        direction,
        lanes: 2,
        curves_in: Vec::new(),
        curves_out: Vec::new(),
    };
    let point = |position, control_node, neighbour| MapPoint {
        position,
        kind: MapPointKind::Road(None),
        lane_offset: 0.0,
        area_color: 0,
        area_over_roads: false,
        navigation_only: false,
        control_node,
        neighbours: vec![neighbour],
    };
    let prefab = Prefab {
        nodes: vec![
            node([-40.0, 0.0], [1.0, 0.0]),
            node([0.0, -40.0], [0.0, 1.0]),
            node([40.0, 0.0], [-1.0, 0.0]),
            node([0.0, 40.0], [0.0, -1.0]),
        ],
        map_points: vec![
            point([-40.0, 0.0], Some(0), 2),
            point([0.0, -40.0], Some(1), 3),
            point([40.0, 0.0], Some(2), 0),
            point([0.0, 40.0], Some(3), 1),
        ],
        spawn_points: Vec::new(),
        triggers: Vec::new(),
        curves: Vec::new(),
    };
    let lines = prefab_road_lines(&prefab, &[], &[true; 4], &[]);
    assert_eq!(lines.len(), 2);
    let world = [5.0, -4.0, 5.0, -4.0];
    let roads: Vec<RoadLine> = lines
        .into_iter()
        .map(|(points, [from, to], class, width)| {
            let heights = climbing(&points, world[from.unwrap()], world[to.unwrap()]);
            RoadLine { points, heights, class, width, minzoom: 0, level: 0, tunnel: false }
        })
        .collect();
    let mut raised = [0; ROAD_LEVELS as usize - 1];
    let roads = road_levels(roads, &mut raised);
    assert_eq!(raised, [1, 0, 0]);
    assert!(roads.iter().any(|road| road.level == 1 && road.heights.iter().all(|&height| height == 5.0)));
    assert!(roads.iter().filter(|road| road.heights[0] == -4.0).all(|road| road.level == 0));
}

#[test]
fn a_junctions_roads_are_as_high_as_the_lanes_they_run_along() {
    let lane = |start: Point, end: Point, heights: [f32; 2]| {
        let way = direction(start, end).unwrap();
        NavCurve {
            start,
            end,
            heights,
            start_direction: way,
            end_direction: way,
            length: distance(start, end),
            next: Vec::new(),
            trucks: true,
        }
    };
    let prefab = |curves| Prefab {
        nodes: Vec::new(),
        map_points: Vec::new(),
        spawn_points: Vec::new(),
        triggers: Vec::new(),
        curves,
    };
    // All about level: its roads are as high as its ends.
    assert!(lanes_by_height(&prefab(vec![lane([-40.0, 2.0], [40.0, 2.0], [0.0, 1.0])])).is_none());
    // A road 5 m up over another 4 m down (crossing at [0, 0]), and a slip road climbing from the lower
    // to the upper beside them.
    let lanes = lanes_by_height(&prefab(vec![
        lane([-40.0, 2.0], [40.0, 2.0], [5.0, 5.0]),
        lane([2.0, -40.0], [2.0, 40.0], [-4.0, -4.0]),
        lane([20.0, -40.0], [20.0, 40.0], [-4.0, 5.0]),
    ]))
    .unwrap();
    // Each road its own lane's height where they cross, not the other's.
    let upper = lane_heights(&lanes, &[[-40.0, 0.0], [0.0, 0.0], [40.0, 0.0]]);
    assert!(upper.iter().all(|&height| height.is_some_and(|height| (height - 5.0).abs() < 1e-4)), "{upper:?}");
    let lower = lane_heights(&lanes, &[[0.0, -40.0], [0.0, 0.0], [0.0, 40.0]]);
    assert!(lower.iter().all(|&height| height.is_some_and(|height| (height + 4.0).abs() < 1e-4)), "{lower:?}");
    // The slip road climbing as its lane does.
    let slip = lane_heights(&lanes, &[[22.0, -40.0], [22.0, 0.0], [22.0, 40.0]]);
    assert_eq!(slip.len(), 3);
    for (height, want) in slip.iter().zip([-4.0, 0.5, 5.0]) {
        assert!(height.is_some_and(|height| (height - want).abs() < 0.05), "{slip:?}");
    }
    // Far from any lane: none.
    assert_eq!(lane_heights(&lanes, &[[-30.0, 30.0], [-20.0, 30.0]]), [None, None]);
}

/// A quad from `x0` to `x1` and `z0` to `z1`, `h0` high along x0 and `h1` along x1.
fn ground_quad(x0: f32, z0: f32, x1: f32, z1: f32, h0: f32, h1: f32) -> [Vertex; 4] {
    [[x0, h0, z0], [x1, h1, z0], [x1, h1, z1], [x0, h0, z1]]
}

/// Water 0 m high from x 0 to 100 and z 0 to 100, as four quads, one shape.
fn sea_piece() -> WaterPiece {
    let quads = [(0.0, 0.0), (50.0, 0.0), (0.0, 50.0), (50.0, 50.0)]
        .map(|(x, z)| ground_quad(x, z, x + 50.0, z + 50.0, 0.0, 0.0))
        .to_vec();
    WaterPiece { quads, shapes: vec![vec![vec![[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]]]] }
}

/// A shape's extent along x.
fn x_extent(shapes: &[Vec<Vec<Point>>]) -> (f32, f32) {
    shapes.iter().flatten().flatten().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p[0]), hi.max(p[0])))
}

#[test]
fn painted_water_shows_where_no_land_lies_over_it() {
    // Nothing over it: as it is.
    assert_eq!(shown_water_now(&sea_piece(), &[]), sea_piece().shapes);
    // Land 5 m up over it from x 60 on (and on beyond it): it ends there, to half a sample (where land
    // stops sheer, the water's edge falls between two samples); its own edges stay where they are (to
    // meet the next piece's).
    let shown = shown_water_now(&sea_piece(), &[ground_quad(60.0, -20.0, 140.0, 120.0, 5.0, 5.0)]);
    assert_eq!(shown.len(), 1);
    let (left, right) = x_extent(&shown);
    assert!(left.abs() < 0.05 && (right - 60.0).abs() <= WATER_SAMPLE / 2.0 + 0.01, "{left} {right}");
    let area = shape_area(&shown[0]);
    // Less, at most, the corners the tracing cuts across: half a sample square each.
    assert!((area - 6000.0).abs() <= 100.0 * WATER_SAMPLE / 2.0 + 4.0 * WATER_SAMPLE * WATER_SAMPLE / 2.0, "{area}");
    for p in shown.iter().flatten().flatten() {
        assert!(p[1] > -0.05 && p[1] < 100.05, "{p:?}");
    }
    // A beach rising out of it, from 5 m under at x 0 to 5 m up at x 100: it ends where the beach is
    // a quarter of a metre over it.
    let beach = shown_water_now(&sea_piece(), &[ground_quad(0.0, 0.0, 100.0, 100.0, -5.0, 5.0)]);
    let (_, right) = x_extent(&beach);
    assert!((right - 52.5).abs() < 0.5, "{right}");
    // The sea bed under it hides nothing.
    let bed = shown_water_now(&sea_piece(), &[ground_quad(-20.0, -20.0, 120.0, 120.0, -10.0, -10.0)]);
    assert!((shape_area(&bed[0]) - 10_000.0).abs() < 10.0);
    // A lake in a field all round it, the field's ground running on under the lake: it shows whole.
    let field = [ground_quad(-50.0, -50.0, 150.0, 150.0, -0.5, -0.5)];
    assert!((shape_area(&shown_water_now(&sea_piece(), &field)[0]) - 10_000.0).abs() < 10.0);
}

#[test]
fn crumbs_of_hidden_water_are_left_out_but_lakes_and_harbours_kept() {
    // A lake under its banks all round (land 5 m up 10 m in from its edges): most of it shows.
    let banks = [
        ground_quad(-10.0, -10.0, 10.0, 110.0, 5.0, 5.0),
        ground_quad(90.0, -10.0, 110.0, 110.0, 5.0, 5.0),
        ground_quad(-10.0, -10.0, 110.0, 10.0, 5.0, 5.0),
        ground_quad(-10.0, 90.0, 110.0, 110.0, 5.0, 5.0),
    ];
    let lake = shown_water_now(&sea_piece(), &banks);
    assert_eq!(lake.len(), 1);
    assert!((shape_area(&lake[0]) - 6400.0).abs() < 400.0, "{}", shape_area(&lake[0]));
    // A strip of sea a kilometre square under a town, but for a block 20 m square in its middle where
    // nothing lies over it: a crumb, left out.
    let sea = WaterPiece {
        quads: vec![ground_quad(0.0, 0.0, 1000.0, 1000.0, 0.0, 0.0)],
        shapes: vec![vec![vec![[0.0, 0.0], [1000.0, 0.0], [1000.0, 1000.0], [0.0, 1000.0]]]],
    };
    let town = [
        ground_quad(-10.0, -10.0, 490.0, 1010.0, 20.0, 20.0),
        ground_quad(510.0, -10.0, 1010.0, 1010.0, 20.0, 20.0),
        ground_quad(490.0, -10.0, 510.0, 490.0, 20.0, 20.0),
        ground_quad(490.0, 510.0, 510.0, 1010.0, 20.0, 20.0),
    ];
    assert!(shown_water_now(&sea, &town).is_empty());
    // The same block reaching the sea's own edge, open past it (a harbour): kept.
    let harbour = [
        ground_quad(-10.0, -10.0, 490.0, 1010.0, 20.0, 20.0),
        ground_quad(510.0, -10.0, 1010.0, 1010.0, 20.0, 20.0),
        ground_quad(490.0, -10.0, 510.0, 490.0, 20.0, 20.0),
    ];
    let shown = shown_water_now(&sea, &harbour);
    assert_eq!(shown.len(), 1);
    // 20 m wide, less up to half a sample at each sheer side.
    let area = shape_area(&shown[0]);
    assert!(area > (20.0 - WATER_SAMPLE - 0.1) * 505.0 && area < 20.0 * 515.0, "{area}");
}

#[test]
fn only_land_rising_over_the_water_is_kept_for_it() {
    let mut water = Water::new(vec![sea_piece()]);
    water.land(&ground_quad(-20.0, -20.0, 120.0, 120.0, -10.0, -10.0));
    water.land(&ground_quad(500.0, 500.0, 600.0, 600.0, 50.0, 50.0));
    assert_eq!(water.cut(), 0);
    water.land(&ground_quad(60.0, -20.0, 140.0, 120.0, 5.0, 5.0));
    assert_eq!(water.cut(), 1);
    let shown = water.shown(&mut |_| {});
    assert!(
        (shape_area(&shown[0]) - 6000.0).abs() <= 100.0 * WATER_SAMPLE / 2.0 + 4.0 * WATER_SAMPLE * WATER_SAMPLE / 2.0
    );
    assert!((water.area - 10_000.0).abs() < 1.0);
}

#[test]
fn a_junctions_roads_climb_between_the_ends_they_run_between() {
    let heights = climbing(&[[0.0, 0.0], [10.0, 0.0], [10.0, 30.0]], 2.0, 10.0);
    assert_eq!(heights, [2.0, 4.0, 10.0]);
    // Where one ends inside, as high as the ends around it, the nearer the more.
    let ends = [([0.0, 0.0], 1.0), ([10.0, 0.0], 3.0)];
    assert_eq!((blended(&ends, [0.0, 0.0]), blended(&ends, [10.0, 0.0])), (1.0, 3.0));
    assert!((blended(&ends, [5.0, 0.0]) - 2.0).abs() < 1e-5);
    assert!(blended(&ends, [2.0, 0.0]) < 1.5);
    assert_eq!(blended(&[], [2.0, 0.0]), 0.0);
}

#[test]
fn junctions_and_big_changes_are_no_lane_change() {
    // Two lines carry straight on from the road's end (a junction splitting a road), or the one that
    // does is far wider.
    let fork = vec![
        line(&[[-50.0, 0.0], [0.0, 0.0]], 12.0),
        line(&[[-50.0, 5.0], [0.0, 0.0]], 12.0),
        line(&[[0.0, 0.0], [40.0, 0.0]], 8.0),
    ];
    assert_eq!(taper_lane_changes(fork, &mut 0).len(), 3);
    let wide = vec![line(&[[-50.0, 0.0], [0.0, 0.0]], 24.0), line(&[[0.0, 0.0], [40.0, 0.0]], 8.0)];
    assert_eq!(taper_lane_changes(wide, &mut 0).len(), 2);
}

#[test]
fn names_dealers_as_their_brands_do() {
    let strings: Strings = [("brand_volvo", "Volvo"), ("brand_kenworth", "Kenworth")]
        .map(|(k, v)| (k.into(), v.into()))
        .into_iter()
        .collect();
    let brand = |path| dealer_brand(path, &strings);
    assert_eq!(brand("/prefab2/truck_dealer/volvo/volvo_truck_dealer_big_02.ppd").as_deref(), Some("Volvo Trucks"));
    assert_eq!(
        brand("/prefab2/truck_dealer/mb/mb_truck_dealer_big_02.ppd").as_deref(),
        Some("Mercedes-Benz Truck & Van")
    );
    // A brand not listed: the game's name for it.
    assert_eq!(brand("/prefab2/truck_dealer/kenworth/kw_dealer.ppd").as_deref(), Some("Kenworth"));
    // No brand folder, or a brand nobody names: no name.
    assert_eq!(brand("/prefab2/truck_dealer/truck_dealer_fr.ppd"), None);
    assert_eq!(brand("/prefab2/truck_dealer/unknown/dealer.ppd"), None);
}

/// A T crossing: three end points around a middle one, all of the navigation graph or all drawn.
fn crossing(navigation_only: bool, offset: usize) -> Vec<MapPoint> {
    let point = |position, control_node, neighbours| MapPoint {
        position,
        kind: MapPointKind::Road(None),
        lane_offset: 0.0,
        area_color: 0,
        area_over_roads: false,
        navigation_only,
        control_node,
        neighbours,
    };
    vec![
        point([-10.0, 0.0], Some(0), vec![offset + 3]),
        point([0.0, -10.0], Some(1), vec![offset + 3]),
        point([0.0, 10.0], Some(2), vec![offset + 3]),
        point([0.0, 0.0], None, vec![offset, offset + 1, offset + 2]),
    ]
}

#[test]
fn draws_a_crossings_navigation_graph_only_when_it_has_no_drawn_one() {
    let prefab = |map_points| Prefab {
        nodes: Vec::new(),
        map_points,
        spawn_points: Vec::new(),
        triggers: Vec::new(),
        curves: Vec::new(),
    };
    // Only a navigation graph: the game's map draws it, and so does ours.
    assert_eq!(prefab_roads(&prefab(crossing(true, 0)), &[], &[]).len(), 3);
    // A drawn graph and the navigation graph repeating it: the drawn one only.
    let mut both = crossing(false, 0);
    both.extend(crossing(true, 4));
    let roads = prefab_roads(&prefab(both), &[], &[]);
    assert_eq!(roads.len(), 3);
}

#[test]
fn joins_an_end_the_drawn_roads_miss_through_the_navigation_graph() {
    // A filling station: its drawn roads run from end 0 round to end 2 (the forecourt lanes); the road on
    // past it to end 1 is in the navigation graph only.
    let point = |position, control_node, navigation_only, neighbours| MapPoint {
        position,
        kind: MapPointKind::Road(None),
        lane_offset: 0.0,
        area_color: 0,
        area_over_roads: false,
        navigation_only,
        control_node,
        neighbours,
    };
    let map_points = vec![
        point([-50.0, 0.0], Some(0), false, vec![1]),
        point([0.0, 30.0], None, false, vec![0, 2]),
        point([50.0, 30.0], Some(2), false, vec![1]),
        point([-50.0, 0.0], Some(0), true, vec![6]),
        point([50.0, 0.0], Some(1), true, vec![6]),
        point([50.0, 30.0], Some(2), true, vec![6]),
        point([40.0, 5.0], None, true, vec![3, 4, 5]),
    ];
    let prefab =
        Prefab { nodes: Vec::new(), map_points, spawn_points: Vec::new(), triggers: Vec::new(), curves: Vec::new() };
    // The forecourt lanes, and the way from end 1 to the nearest end they reach (end 0).
    assert_eq!(prefab_road_points(&prefab), [true, true, true, true, true, false, true]);
    // Each a piece, from end to end.
    assert_eq!(prefab_roads(&prefab, &[], &[]).len(), 2);
}

#[test]
fn marks_the_stretch_of_a_road_in_a_tunnels_tube() {
    let road = |points: Vec<Point>, height: f32| RoadLine {
        heights: vec![height; points.len()],
        points,
        class: RoadClass::Local,
        width: 8.0,
        minzoom: 0,
        level: 0,
        tunnel: false,
    };
    // A tube 200 m long along the road's middle, from 100 m to 300 m.
    let tubes = [Tube { points: vec![[100.0, 0.0], [300.0, 0.0]], heights: vec![0.0, 0.0] }];
    let mut found = 0;
    let lines = mark_tunnels(vec![road(vec![[0.0, 0.0], [400.0, 0.0]], 0.0)], &tubes, &mut found);
    let stretches: Vec<(bool, f32, f32)> =
        lines.iter().map(|line| (line.tunnel, line.points[0][0], line.points[line.points.len() - 1][0])).collect();
    assert_eq!(stretches, [(false, 0.0, 100.0), (true, 100.0, 300.0), (false, 300.0, 400.0)]);
    assert_eq!(found, 1);
    // A road over it, 15 m up: no tunnel. One crossing it: none either.
    assert!(
        mark_tunnels(vec![road(vec![[0.0, 0.0], [400.0, 0.0]], 15.0)], &tubes, &mut found).iter().all(|l| !l.tunnel)
    );
    let across = mark_tunnels(vec![road(vec![[200.0, -50.0], [200.0, 50.0]], 0.0)], &tubes, &mut found);
    assert!(across.iter().all(|l| !l.tunnel));
    // A road beside it, 20 m off: none; and roads no tube runs along left as they were (one line).
    let beside = mark_tunnels(vec![road(vec![[0.0, 20.0], [400.0, 20.0]], 0.0)], &tubes, &mut found);
    assert_eq!(beside.len(), 1);
    assert!(!beside[0].tunnel);
    // A gap of 8 m between a tube's pieces: one tunnel all through.
    let pieces = [
        Tube { points: vec![[100.0, 0.0], [196.0, 0.0]], heights: vec![0.0, 0.0] },
        Tube { points: vec![[204.0, 0.0], [300.0, 0.0]], heights: vec![0.0, 0.0] },
    ];
    let lines = mark_tunnels(vec![road(vec![[0.0, 0.0], [400.0, 0.0]], 0.0)], &pieces, &mut found);
    assert_eq!(lines.iter().filter(|line| line.tunnel).count(), 1);
}

#[test]
fn draws_a_places_way_through_as_wide_as_the_roads_meeting_it_and_no_road_nothing_joins() {
    // A filling station on the road, the map giving it no roads, its navigation graph only: its two ends, 16 m
    // apart with four lanes each, and a point between (`gas_station_02_at`).
    let node = |x: f32| PrefabNode {
        height: 0.0,
        position: [x, 0.0],
        direction: [-x.signum(), 0.0],
        lanes: 4,
        curves_in: Vec::new(),
        curves_out: Vec::new(),
    };
    let graph = |spawn_points| Prefab {
        nodes: vec![node(-8.0), node(8.0)],
        map_points: vec![
            road_point([-8.0, 0.0], Some(0), true, vec![2]),
            road_point([8.0, 0.0], Some(1), true, vec![2]),
            road_point([0.0, 0.0], None, true, vec![0, 1]),
        ],
        spawn_points,
        triggers: Vec::new(),
        curves: Vec::new(),
    };
    let station = graph(vec![SpawnPoint { position: [0.0, 5.0], kind: SpawnKind::Fuel }]);
    // The roads meeting its ends, by their widths, drawn on their lines.
    let joined_widths = |prefab: &Prefab, joined: &[bool], widths: &[Option<f32>]| -> Vec<f32> {
        let meeting: Vec<Option<MeetingRoad>> =
            widths.iter().map(|width| width.map(|width| MeetingRoad { width, across: 0.0 })).collect();
        prefab_road_lines(prefab, &[], joined, &meeting).into_iter().map(|(_, _, _, width)| width).collect()
    };
    let widths = |prefab: &Prefab, meeting: &[Option<f32>]| joined_widths(prefab, &[true, true], meeting);
    // Between roads of two lanes: drawn on, as wide as they are (not a 16 m blob, not left out).
    assert_eq!(widths(&station, &[Some(8.0), Some(8.0)]), [8.0]);
    // Between a road of one lane and one of two: the narrower.
    assert_eq!(widths(&station, &[Some(4.0), Some(8.0)]), [4.0]);
    // Between other prefabs: as its lanes say.
    assert_eq!(widths(&station, &[None, None]), [16.0]);
    // Joined at one end only: drawn on, the road there.
    assert_eq!(joined_widths(&station, &[true, false], &[Some(8.0), None]), [8.0]);
    // Nothing joining it (a station set beside the road): its forecourt only, left out.
    assert!(joined_widths(&station, &[false, false], &[None, None]).is_empty());
    // The same graph in a crossing (no place): as its lanes say, as the game's map draws it; but nothing
    // joining it (a pump island set beside the road, `gas_station_02_at`): none.
    assert_eq!(widths(&graph(Vec::new()), &[Some(8.0), Some(8.0)]), [16.0]);
    assert_eq!(joined_widths(&graph(Vec::new()), &[true, false], &[Some(8.0), None]), [16.0]);
    assert!(joined_widths(&graph(Vec::new()), &[false, false], &[None, None]).is_empty());
    // A one-way road meeting it, drawn on its lane 2 m beside its line: the way through runs on from it
    // there, at both ends (right of the way in at one end, left at the other), not from the prefab's ends.
    let one_way = [Some(MeetingRoad { width: 4.0, across: 2.0 }), Some(MeetingRoad { width: 4.0, across: -2.0 })];
    let lines = prefab_road_lines(&station, &[], &[true, true], &one_way);
    let line = &lines[0].0;
    for at in [line[0], line[line.len() - 1]] {
        assert!((at[0].abs() - 8.0).abs() < 1e-3 && (at[1] - 2.0).abs() < 1e-3, "{at:?}");
    }
}

fn road_point(position: Point, control_node: Option<usize>, navigation_only: bool, neighbours: Vec<usize>) -> MapPoint {
    MapPoint {
        position,
        kind: MapPointKind::Road(None),
        lane_offset: 0.0,
        area_color: 0,
        area_over_roads: false,
        navigation_only,
        control_node,
        neighbours,
    }
}

#[test]
fn draws_the_road_past_a_filling_station_whose_drawn_roads_are_its_forecourt() {
    // As gas_small_road_01_it: forecourt lanes curving out between the ends, a marker for its icon, and
    // the road straight past only in the navigation graph.
    let mut marker = road_point([-69.0, -18.7], None, false, Vec::new());
    marker.kind = MapPointKind::Marker;
    let map_points = vec![
        road_point([-69.0, -16.1], Some(1), false, vec![1]),
        road_point([-18.2, -43.4], None, false, vec![0, 2]),
        road_point([69.1, -16.0], Some(0), false, vec![1]),
        marker,
        road_point([69.1, -13.8], Some(0), true, vec![5]),
        road_point([-69.0, -13.8], Some(1), true, vec![4]),
    ];
    let prefab =
        Prefab { nodes: Vec::new(), map_points, spawn_points: Vec::new(), triggers: Vec::new(), curves: Vec::new() };
    assert_eq!(prefab_road_points(&prefab), [true, true, true, false, true, true]);
    assert_eq!(prefab_roads(&prefab, &[], &[]).len(), 2);
}

#[test]
fn leaves_out_a_navigation_link_a_drawn_road_already_follows() {
    // As it_gas1_fork_tmpl: the drawn road and the navigation link are the same 8 m.
    let map_points = vec![
        road_point([0.0, 0.0], Some(0), false, vec![1]),
        road_point([0.0, -8.0], Some(1), false, vec![0]),
        road_point([0.0, 0.0], Some(0), true, vec![3]),
        road_point([0.0, -8.0], Some(1), true, vec![2]),
    ];
    let prefab =
        Prefab { nodes: Vec::new(), map_points, spawn_points: Vec::new(), triggers: Vec::new(), curves: Vec::new() };
    assert_eq!(prefab_road_points(&prefab), [true, true, false, false]);
}

/// A motorway fork as it_hw3_fork_tmpl: six lanes in at node 0, three out at each of nodes 1 and 2;
/// drawn twice, straight from end to end and through a centre point.
fn fork() -> Prefab {
    let lanes = |lanes, position, control_node, neighbours| {
        let mut point = road_point(position, Some(control_node), false, neighbours);
        point.kind = MapPointKind::Road(Some(lanes));
        point
    };
    let mut centre = road_point([0.0, -10.0], None, false, vec![3, 4, 5]);
    centre.kind = MapPointKind::Road(Some(3));
    let node = |position, direction, lanes| PrefabNode {
        height: 0.0,
        position,
        direction,
        lanes,
        curves_in: Vec::new(),
        curves_out: Vec::new(),
    };
    Prefab {
        nodes: vec![
            node([0.0, 0.0], [0.0, 1.0], 6),
            node([11.0, -15.0], [0.0, -1.0], 3),
            node([-11.0, -15.0], [0.0, -1.0], 3),
        ],
        map_points: vec![
            lanes(3, [-11.0, -15.0], 2, vec![2]),
            lanes(3, [11.0, -15.0], 1, vec![2]),
            lanes(6, [0.0, 0.0], 0, vec![0, 1]),
            lanes(3, [11.0, -15.0], 1, vec![6]),
            lanes(3, [-11.0, -15.0], 2, vec![6]),
            lanes(6, [0.0, 0.0], 0, vec![6]),
            centre,
        ],
        spawn_points: Vec::new(),
        triggers: Vec::new(),
        curves: Vec::new(),
    }
}

#[test]
fn a_motorway_splits_into_its_carriageways_straight_on_its_lanes_not_its_drawn_v() {
    // The game's motorway split (it_hw2_fork): the drawn graph is a V from the motorway's line (node 0) to
    // each carriageway's line (6.5 m to either side); the lanes run straight, 4.25 and 8.75 m out.
    let node = |position, direction, curves_in, curves_out| PrefabNode {
        height: 0.0,
        position,
        direction,
        lanes: 2,
        curves_in,
        curves_out,
    };
    let lane = |x: f32, from: f32, to: f32| {
        let way = [0.0, (to - from).signum()];
        NavCurve {
            heights: [0.0, 0.0],
            start: [x, from],
            end: [x, to],
            start_direction: way,
            end_direction: way,
            length: 15.0,
            next: vec![],
            trucks: true,
        }
    };
    let point = |position, control, neighbours, lanes| {
        let mut point = road_point(position, Some(control), false, neighbours);
        point.kind = MapPointKind::Road(Some(lanes));
        point
    };
    let split = Prefab {
        nodes: vec![
            node([0.0, 0.0], [0.0, 1.0], vec![1, 0], vec![2, 3]),
            node([6.5, 15.0], [0.0, -1.0], vec![2, 3], vec![]),
            node([-6.5, 15.0], [0.0, -1.0], vec![], vec![1, 0]),
        ],
        map_points: vec![
            point([6.5, 15.0], 1, vec![2], 2),
            point([-6.5, 15.0], 2, vec![2], 2),
            point([0.0, 0.0], 0, vec![0, 1], 4),
        ],
        spawn_points: Vec::new(),
        triggers: Vec::new(),
        curves: vec![lane(-8.75, 0.0, 15.0), lane(-4.25, 0.0, 15.0), lane(4.25, 15.0, 0.0), lane(8.75, 15.0, 0.0)],
    };
    let pieces = prefab_roads(&split, &[], &[true, true, true]);
    assert_eq!(pieces.len(), 2);
    // Each carriageway straight on from the motorway, 6.5 m to its side, all the way.
    for (piece, _, _) in &pieces {
        let x = piece[0][0];
        assert!((x.abs() - 6.5).abs() < 1e-4, "{piece:?}");
        assert!(piece.iter().all(|p| (p[0] - x).abs() < 1e-4), "{piece:?}");
    }
}

#[test]
fn a_road_splitting_at_a_centre_point_goes_on_as_its_branches_side_by_side() {
    // The game's it_road1_hw_split: a two-way road (one lane each way, 2.25 m out; heading +z, right is
    // -x) dividing into a loop's way in and way out, its drawn graph through a centre point 12 m in.
    let node = |position, direction, lanes, curves_in, curves_out| PrefabNode {
        height: 0.0,
        position,
        direction,
        lanes,
        curves_in,
        curves_out,
    };
    let lane = |start: Point, end: Point| NavCurve {
        heights: [0.0, 0.0],
        start,
        end,
        start_direction: [0.0, 1.0],
        end_direction: [0.0, 1.0],
        length: 30.0,
        next: vec![],
        trucks: true,
    };
    let split = Prefab {
        nodes: vec![
            node([0.0, 0.0], [0.0, 1.0], 2, vec![0], vec![1]),
            node([-10.0, 30.0], [0.3, -0.95], 1, vec![], vec![0]),
            node([10.0, 30.0], [-0.3, -0.95], 1, vec![1], vec![]),
        ],
        map_points: vec![
            road_point([0.0, 0.0], Some(0), false, vec![3]),
            road_point([-10.0, 30.0], Some(1), false, vec![3]),
            road_point([10.0, 30.0], Some(2), false, vec![3]),
            road_point([0.0, 12.0], None, false, vec![0, 1, 2]),
        ],
        spawn_points: Vec::new(),
        triggers: Vec::new(),
        curves: vec![lane([-2.25, 0.0], [-10.0, 30.0]), lane([10.0, 30.0], [2.25, 0.0])],
    };
    let pieces = prefab_roads(&split, &[], &[true, true, true]);
    // The way in and the way out, no stub of the whole road between.
    assert_eq!(pieces.len(), 2, "{pieces:?}");
    for (piece, _, width) in &pieces {
        assert_eq!(*width, 4.0);
        // From the road's end, on its own lane there.
        let (start, end) = (piece[0], piece[piece.len() - 1]);
        let at_road = if start[1].abs() < 1e-4 { start } else { end };
        assert!(at_road[1].abs() < 1e-4 && (at_road[0].abs() - 2.25).abs() < 1e-3, "{piece:?}");
        // Beside the other, on its own side, up to the centre point: never back on the road's line.
        let side = at_road[0].signum();
        for p in piece.iter().filter(|p| p[1] <= 12.0) {
            assert!(p[0] * side > 1.0, "{p:?} in {piece:?}");
        }
    }
}

#[test]
fn a_motorway_runs_straight_through_a_rest_area_on_its_carriageways() {
    // The game's it_2lane_restarea_wide: 58 m of motorway with lay-bys, two lanes each way 4.25 and
    // 8.75 m out (heading +z, right is -x), and a drawn graph of one 4-lane piece down the middle.
    let node = |position, direction, curves_in, curves_out| PrefabNode {
        height: 0.0,
        position,
        direction,
        lanes: 4,
        curves_in,
        curves_out,
    };
    let lane = |x: f32, from: f32, to: f32| {
        let way = [0.0, (to - from).signum()];
        NavCurve {
            heights: [0.0, 0.0],
            start: [x, from],
            end: [x, to],
            start_direction: way,
            end_direction: way,
            length: 58.0,
            next: vec![],
            trucks: true,
        }
    };
    let rest_area = Prefab {
        nodes: vec![
            node([0.0, 0.0], [0.0, 1.0], vec![0, 1], vec![2, 3]),
            node([0.0, 58.0], [0.0, -1.0], vec![2, 3], vec![0, 1]),
        ],
        map_points: vec![
            road_point([0.0, 58.0], Some(1), false, vec![1]),
            road_point([0.0, 0.0], Some(0), false, vec![0]),
        ],
        spawn_points: Vec::new(),
        triggers: Vec::new(),
        curves: vec![lane(-4.25, 0.0, 58.0), lane(-8.75, 0.0, 58.0), lane(4.25, 58.0, 0.0), lane(8.75, 58.0, 0.0)],
    };
    let pieces = prefab_roads(&rest_area, &[], &[true, true]);
    // Two carriageways, 8 m each, 6.5 m either side, straight the whole way (as the roads either side).
    assert_eq!(pieces.len(), 2, "{pieces:?}");
    let mut sides: Vec<f32> = pieces.iter().map(|(piece, _, _)| piece[0][0]).collect();
    sides.sort_by(f32::total_cmp);
    assert!((sides[0] + 6.5).abs() < 1e-4 && (sides[1] - 6.5).abs() < 1e-4, "{sides:?}");
    for (piece, _, width) in &pieces {
        assert_eq!(*width, 8.0);
        let x = piece[0][0];
        assert!(piece.iter().all(|p| (p[0] - x).abs() < 1e-4), "{piece:?}");
        let (start, end) = (piece[0][1].min(piece[piece.len() - 1][1]), piece[0][1].max(piece[piece.len() - 1][1]));
        assert_eq!((start, end), (0.0, 58.0));
    }
}

#[test]
fn draws_a_prefabs_roads_once_where_it_has_them_twice() {
    // The graph straight from end to end, not the one through a centre point beside it.
    assert_eq!(prefab_road_points(&fork()), [true, true, true, false, false, false, false]);
    // Identical copies: the first.
    let mut twice = crossing(false, 0);
    twice.extend(crossing(false, 4));
    let prefab = Prefab {
        nodes: Vec::new(),
        map_points: twice,
        spawn_points: Vec::new(),
        triggers: Vec::new(),
        curves: Vec::new(),
    };
    assert_eq!(prefab_road_points(&prefab), [true, true, true, true, false, false, false, false]);
}

#[test]
fn a_fork_splits_the_road_into_its_carriageways_curving_on_from_it() {
    let roads = prefab_roads(&fork(), &[], &[true; 3]);
    assert_eq!(roads.len(), 2);
    for (line, _, width) in &roads {
        assert_eq!(*width, 3.0 * LANE_WIDTH);
        // From the six-lane road's end, each carriageway in its own half of it...
        let start = if line[0][1] == 0.0 { line[0] } else { line[line.len() - 1] };
        let end = if line[0][1] == 0.0 { line[line.len() - 1] } else { line[0] };
        assert!((start[0].abs() - 6.0).abs() < 1e-4 && start[0].signum() == end[0].signum(), "{line:?}");
        // ... leaving straight along the road (not at an angle to it), and smoothly: a curve, not a line.
        assert!(line.len() > 4);
        let first_step = if line[0][1] == 0.0 { line[1] } else { line[line.len() - 2] };
        assert!((first_step[0] - start[0]).abs() < 0.3 * (first_step[1] - start[1]).abs(), "{line:?}");
    }
}

#[test]
fn chains_segments_into_pieces_between_ends_crossings_and_changes() {
    // 0 - 1 - 2 - 3 (3 a crossing with 4 and 5), and 5 - 6 of another key; then a loop 7 - 8 - 9.
    let segments = [
        (0, 1, 'a'),
        (2, 1, 'a'),
        (2, 3, 'a'),
        (3, 4, 'a'),
        (3, 5, 'a'),
        (5, 6, 'b'),
        (7, 8, 'c'),
        (8, 9, 'c'),
        (9, 7, 'c'),
    ];
    let pieces = chain_segments(10, &segments, |p| p == 0);
    let pieces: Vec<Vec<usize>> = pieces.into_iter().map(|(piece, _)| piece).collect();
    assert_eq!(pieces, [vec![0, 1, 2, 3], vec![3, 4], vec![3, 5], vec![5, 6], vec![7, 8, 9, 7]]);
}

/// The classes of a network's segments, from seeds (point, class) and links (a, b, metres).
/// Links (a, b, metres, lanes).
fn segment_classes(links: &[(usize, usize, f32, u32)], seeds: &[(usize, RoadClass)]) -> Vec<Option<RoadClass>> {
    let count = links.iter().map(|&(a, b, _, _)| a.max(b) + 1).max().unwrap_or(0);
    let mut network = vec![Vec::new(); count];
    for &(a, b, length, _) in links {
        network[a].push((b, length));
        network[b].push((a, length));
    }
    let seeds: Vec<(usize, usize)> = seeds.iter().map(|&(point, class)| (point, rank(class))).collect();
    let distances = nearest_distances(&network, &seeds);
    links.iter().map(|&(a, b, _, lanes)| segment_class(&distances[a], &distances[b], lanes)).collect()
}

#[test]
fn a_motorway_keeps_its_class_through_a_chain_of_junctions() {
    // A motorway (two lanes) through junctions joined end to end, its own roads only further on:
    // 0 - 1 - 2 - 3, 60 m a step; a slip road (one lane) leaves from 2 to a local road's end (4) 40 m
    // off, nearer than either.
    let classes = segment_classes(
        &[(0, 1, 60.0, 2), (1, 2, 60.0, 2), (2, 3, 60.0, 2), (2, 4, 40.0, 1)],
        &[(0, RoadClass::Motorway), (3, RoadClass::Motorway), (4, RoadClass::Local)],
    );
    let (motorway, local) = (Some(RoadClass::Motorway), Some(RoadClass::Local));
    assert_eq!(classes, [motorway, motorway, motorway, local]);
}

#[test]
fn a_slip_road_off_a_motorway_stays_a_slip_road() {
    // A motorway exit with roads at all its ends: the motorway on (1 - 2) and the slip road (0 - 2).
    let seeds = [(0, RoadClass::Local), (1, RoadClass::Motorway), (2, RoadClass::Motorway)];
    let classes = segment_classes(&[(1, 2, 40.0, 2), (0, 2, 42.0, 1)], &seeds);
    assert_eq!(classes, [Some(RoadClass::Motorway), Some(RoadClass::Local)]);
    // No road near at all: no class (the caller draws a local road).
    assert_eq!(segment_classes(&[(0, 1, 10.0, 2)], &[]), [None]);
}

#[test]
fn a_sites_lanes_are_local_roads_whatever_leads_to_them() {
    // A filling station's lane between ends nearest a motorway ramp.
    let lane = vec![road_point([0.0, 0.0], Some(0), false, vec![1]), road_point([30.0, 0.0], Some(1), false, vec![0])];
    let mut station = Prefab {
        nodes: Vec::new(),
        map_points: lane,
        spawn_points: Vec::new(),
        triggers: Vec::new(),
        curves: Vec::new(),
    };
    let near_ramp = [[10.0, f32::INFINITY, 90.0, f32::INFINITY, f32::INFINITY]; 2];
    assert_eq!(prefab_roads(&station, &near_ramp, &[])[0].1, RoadClass::Motorway);
    station.spawn_points.push(SpawnPoint { position: [15.0, 5.0], kind: SpawnKind::Fuel });
    assert_eq!(prefab_roads(&station, &near_ramp, &[])[0].1, RoadClass::Local);
}

#[test]
fn a_prefab_offers_each_place_once_at_the_middle_of_its_points() {
    let spawn = |x: f32, kind| SpawnPoint { position: [x, 0.0], kind };
    let filling_station = Prefab {
        nodes: Vec::new(),
        map_points: Vec::new(),
        spawn_points: vec![
            spawn(0.0, SpawnKind::Other(1)),
            spawn(10.0, SpawnKind::Fuel),
            spawn(20.0, SpawnKind::Fuel),
            spawn(50.0, SpawnKind::GarageForSale),
            spawn(54.0, SpawnKind::Garage),
            spawn(30.0, SpawnKind::Fuel),
        ],
        triggers: Vec::new(),
        curves: Vec::new(),
    };
    assert_eq!(prefab_places(&filling_station, false), [(Place::Fuel, [20.0, 0.0]), (Place::Garage, [52.0, 0.0])]);
}

#[test]
fn a_fuel_company_is_one_whose_every_site_is_a_filling_station() {
    // Filling stations: two at TQG's open site (one 80 m off), one 120 m off (the next along), one alone.
    let stations = [(10, [30.0, 0.0]), (11, [0.0, 80.0]), (12, [-120.0, 0.0]), (13, [5000.0, 0.0])];
    let (tqg, ini, farm, mixed) = (1, 2, 3, 4);
    let sites = [
        (tqg, Site::Open([0.0, 0.0])),
        (ini, Site::Station(20)),
        (ini, Site::Station(21)),
        // A farm's custom depot with no filling station by it.
        (farm, Site::Open([2000.0, 0.0])),
        // A company with a filling station at one site and a depot at another: not a fuel company.
        (mixed, Site::Open([5000.0, 50.0])),
        (mixed, Site::Depot),
    ];
    let mut brands: Vec<(u64, Vec<u64>)> = brand_stations(&sites, &stations).into_iter().collect();
    brands.sort();
    assert_eq!(brands, [(tqg, vec![10, 11]), (ini, vec![20, 21])]);
}

#[test]
fn a_station_two_companies_reach_is_the_nearer_sites_whatever_the_order() {
    // Station 10 between two companies' open sites, 30 m from Felleskjøpet's and 60 m from TQG's; station
    // 11 as far from both. Every order of the sites gives the same owners.
    let stations = [(10, [30.0, 0.0]), (11, [0.0, 50.0])];
    let (tqg, felleskjopet) = (7, 9);
    let mut sites = vec![(tqg, Site::Open([90.0, 0.0])), (felleskjopet, Site::Open([0.0, 0.0]))];
    let owners = |sites: &[(u64, Site)]| {
        let mut brands: Vec<(u64, Vec<u64>)> = brand_stations(sites, &stations).into_iter().collect();
        brands.sort();
        brands
    };
    // TQG keeps being a fuel company, with none of them.
    let expected = vec![(tqg, vec![]), (felleskjopet, vec![10, 11])];
    assert_eq!(owners(&sites), expected);
    sites.reverse();
    assert_eq!(owners(&sites), expected);
    // As near to both: the lower company's.
    let sites = [(tqg, Site::Open([0.0, 0.0])), (felleskjopet, Site::Open([0.0, 0.0]))];
    assert_eq!(owners(&sites), [(tqg, vec![10, 11]), (felleskjopet, vec![])]);
}

#[test]
fn names_a_place_without_a_name_by_what_it_is_in_the_players_language() {
    let strings: Strings = [("mapl_recruit", "İş kurumu ofisi"), ("truckman_garage", "Garaj")]
        .map(|(k, v)| (k.into(), v.into()))
        .into_iter()
        .collect();
    assert_eq!(Place::Recruitment.generic_name(&strings).as_deref(), Some("İş kurumu ofisi"));
    assert_eq!(Place::Garage.generic_name(&strings).as_deref(), Some("Garaj"));
    // Not in this language: no name, the icon alone. Companies always have their own; hotels ours.
    assert_eq!(Place::Parking.generic_name(&strings), None);
    assert_eq!(Place::Hotel.generic_name(&strings).as_deref(), Some("Hotel"));
    assert_eq!(Place::Company.generic_name(&strings), None);
}

#[test]
fn a_place_made_of_several_junctions_is_one_destination() {
    let place = |kind, name: Option<&str>, x: f32, node| Destination {
        kind,
        name: name.map(str::to_owned),
        localized: None,
        city: None,
        at: [x, 0.0],
        node,
    };
    let each = one_each(vec![
        // A filling station's two pump islands, 40 m apart: one.
        place("fuel", None, 0.0, 1),
        place("fuel", None, 40.0, 2),
        // Another station further on, a service beside the first, and two companies side by side: each.
        place("fuel", None, 900.0, 3),
        place("service", None, 20.0, 4),
        place("company", Some("Tradeaux"), 10.0, 5),
        place("company", Some("Polaris Lines"), 10.0, 6),
    ]);
    assert_eq!(each.iter().map(|d| d.node).collect::<Vec<_>>(), [1, 3, 4, 5, 6]);
}

#[test]
fn routes_a_place_to_the_nearest_node_within_reach() {
    let mut grid = NodeGrid::default();
    grid.add(1, [10.0, 0.0]);
    grid.add(2, [-700.0, 0.0]);
    grid.add(3, [1200.0, 5.0]);
    assert_eq!(grid.nearest([0.0, 0.0], 500.0), Some(1));
    // Across cells, and nothing beyond reach.
    assert_eq!(grid.nearest([-600.0, 0.0], 500.0), Some(2));
    assert_eq!(grid.nearest([3000.0, 0.0], 500.0), None);
    // A junction's own ends: the nearest.
    assert_eq!(nearest_end(&[(7, [0.0, 40.0]), (8, [0.0, 5.0])], [0.0, 0.0]), Some(8));
    assert_eq!(nearest_end(&[], [0.0, 0.0]), None);
}

#[test]
fn finds_the_city_a_garage_belongs_to() {
    let areas = [(1, [0.0, 0.0, 100.0, 100.0]), (2, [1000.0, 0.0, 1100.0, 100.0])];
    assert_eq!(city_of([50.0, 50.0], &areas), Some(1));
    // Just outside: the nearer city; far from any: none.
    assert_eq!(city_of([700.0, 50.0], &areas), Some(2));
    assert_eq!(city_of([50.0, 9000.0], &areas), None);
}

#[test]
fn reads_toll_gates_border_crossings_and_weigh_stations_from_overlays() {
    use crate::sector::MapFlags;
    let overlay = |icon: &str, hidden: bool| ItemData::MapOverlay {
        flags: MapFlags { hidden, secret: false, dlc_guard: 0 },
        kind: 0,
        icon: token::string_to_token(icon).unwrap(),
        node: 0,
    };
    assert_eq!(Place::of_overlay(&overlay("toll_ico", false)), Some(Place::Toll));
    assert_eq!(Place::of_overlay(&overlay("border_ico", false)), Some(Place::Border));
    assert_eq!(Place::of_overlay(&overlay("weigh_ico", false)), Some(Place::WeighStation));
    // A road sign, or a hidden overlay: no place.
    assert_eq!(Place::of_overlay(&overlay("d_a1", false)), None);
    assert_eq!(Place::of_overlay(&overlay("toll_ico", true)), None);
}

#[test]
fn rest_areas_marked_only_by_their_triggers_are_places_too() {
    // Either side of a motorway, 100 m apart: two, as the game's map shows them.
    assert_eq!(lone_rests(&[[0.0, 0.0], [100.0, 0.0]], &[]), [[0.0, 0.0], [100.0, 0.0]]);
    // A rest area's several triggers, 20 m apart: one.
    assert_eq!(lone_rests(&[[0.0, 0.0], [20.0, 0.0]], &[]), [[0.0, 0.0]]);
    // Beside a rest area's prefab: part of it. Across the motorway from one: another.
    let prefab = [(Place::Parking, [0.0, 0.0])];
    assert_eq!(lone_rests(&[[30.0, 0.0]], &prefab), Vec::<Point>::new());
    assert_eq!(lone_rests(&[[120.0, 0.0]], &prefab), [[120.0, 0.0]]);
    // A filling station beside it doesn't count as somewhere to rest.
    assert_eq!(lone_rests(&[[30.0, 0.0]], &[(Place::Fuel, [0.0, 0.0])]), [[30.0, 0.0]]);
}

#[test]
fn rests_where_the_game_offers_rest_not_at_every_parking_space() {
    let rest = |x: f32| Trigger { position: [x, 0.0], action: token::string_to_token(REST_TRIGGER).unwrap() };
    let spawn = |x: f32, kind| SpawnPoint { position: [x, 0.0], kind };
    let prefab = |spawn_points, triggers| Prefab {
        nodes: Vec::new(),
        map_points: Vec::new(),
        spawn_points,
        triggers,
        curves: Vec::new(),
    };
    // A filling station with a resting area: both, the resting place in the middle of its area.
    let station = prefab(vec![spawn(30.0, SpawnKind::Fuel)], vec![rest(0.0), rest(10.0)]);
    assert_eq!(prefab_places(&station, false), [(Place::Fuel, [30.0, 0.0]), (Place::Parking, [5.0, 0.0])]);
    // A hotel's is a hotel.
    assert_eq!(prefab_places(&prefab(Vec::new(), vec![rest(4.0)]), true), [(Place::Hotel, [4.0, 0.0])]);
    // A garage's rest is the garage's.
    let garage = prefab(vec![spawn(0.0, SpawnKind::GarageForSale)], vec![rest(8.0)]);
    assert_eq!(prefab_places(&garage, false), [(Place::Garage, [0.0, 0.0])]);
    // A depot's parking spaces, with nowhere to rest: nothing.
    assert_eq!(prefab_places(&prefab(vec![spawn(0.0, SpawnKind::Parking)], Vec::new()), false), []);
    assert!(is_hotel("/prefab/hotel/hotel_a.ppd") && is_hotel("/prefab2/hotel_c_sc.ppd"));
    assert!(!is_hotel("/prefab2/gas_station/gas_hotel_like.ppd"));
}
