//! How each map item is drawn: the work an item gives (its road, its ground, its water) and the features
//! that come out of it.

use super::*;

/// A piece of terrain's ground: its land, as runs of quads down a column (to paint on the sea's grid) and
/// quad by quad with their heights (to hide the water under it), and its painted water.
pub(super) struct TerrainGround {
    pub(super) land_runs: Vec<Vec<Point>>,
    pub(super) land: Vec<[Vertex; 4]>,
    pub(super) water: Option<WaterPiece>,
}

/// How many items' shapes are worked out at once: enough to keep every core busy, few enough that their
/// shapes don't pile up in memory.
pub(super) const WORK_BATCH: usize = 8192;

/// How far a junction's ground may lie beyond its model's points, metres (its roads' half widths): its reach
/// over the water is judged generously, so a piece is never drawn before a junction's land has come.
pub(super) const PREFAB_GROUND_REACH: f32 = 50.0;

/// For each piece of painted water, the last item (by its index in the map) that can put land over it:
/// each item's land worked out as the drawing will (terrain, patches, roads: in parallel) and the pieces it
/// lies over found as the drawing finds them; a junction's, its model's points placed and grown by
/// [`PREFAB_GROUND_REACH`], over every piece within. `None`: no land can come over it.
pub(super) fn water_reach(
    drawn: &[(usize, &crate::sector::Item)],
    map: &Map,
    definitions: &Definitions,
    water: &Water,
    prefabs: &mut Prefabs,
    workers: usize,
) -> Vec<Option<usize>> {
    let mut last: Vec<Option<usize>> = vec![None; water.pieces.len()];
    let mut reached = |index: usize, pieces: &[u32]| {
        for &piece in pieces {
            let last = &mut last[piece as usize];
            *last = Some(last.map_or(index, |last| last.max(index)));
        }
    };
    for batch in drawn.chunks(WORK_BATCH) {
        let run = batch.len().div_ceil(workers.max(1)).max(1);
        let reach: Vec<Vec<u32>> = std::thread::scope(|scope| {
            let runs: Vec<_> = batch
                .chunks(run)
                .map(|run| {
                    scope.spawn(|| {
                        run.iter().map(|&(_, item)| item_reach(item, map, definitions, water)).collect::<Vec<_>>()
                    })
                })
                .collect();
            runs.into_iter().flat_map(|run| run.join().expect("a reach worker")).collect()
        });
        for (&(index, _), pieces) in batch.iter().zip(&reach) {
            reached(index, pieces);
        }
        for &(index, item) in batch {
            let ItemData::Prefab { model, nodes, origin, .. } = &item.data else { continue };
            let Some(prefab) = prefabs.get(*model) else { continue };
            let Some(placement) = place_prefab(map, prefab, nodes, *origin as usize) else { continue };
            let own = prefab
                .nodes
                .iter()
                .map(|node| node.position)
                .chain(prefab.map_points.iter().map(|point| point.position))
                .chain(prefab.curves.iter().flat_map(|curve| [curve.start, curve.end]));
            let placed: Vec<Point> = own.map(|p| placement.place(p)).collect();
            if placed.is_empty() {
                continue;
            }
            let (x0, x1) = placed.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p[0]), hi.max(p[0])));
            let (z0, z1) = placed.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p[1]), hi.max(p[1])));
            let r = PREFAB_GROUND_REACH;
            let footprint =
                [[x0 - r, 0.0, z0 - r], [x1 + r, 0.0, z0 - r], [x1 + r, 0.0, z1 + r], [x0 - r, 0.0, z1 + r]];
            reached(index, &water.near(&footprint));
        }
    }
    last
}

/// The pieces of painted water an item's land (terrain, a patch's, a road's surface and terrain) lies over,
/// as the drawing finds them ([`item_work`]); none for other items.
pub(super) fn item_reach(item: &crate::sector::Item, map: &Map, definitions: &Definitions, water: &Water) -> Vec<u32> {
    let mut quads: Vec<[Vertex; 4]> = Vec::new();
    match &item.data {
        ItemData::Terrain { start_node, end_node, right, left, relief } => {
            let (Some(start), Some(end)) = (map.nodes.get(start_node), map.nodes.get(end_node)) else {
                return Vec::new();
            };
            for (side, relief, sign) in [(right, &relief[0], 1.0), (left, &relief[1], -1.0)] {
                quads.extend(strip_ground(definitions, start, end, 0.0, side, relief, sign).land);
            }
        }
        ItemData::BezierPatch { node, control_points, grid: patch } => {
            let Some(node) = map.nodes.get(node) else { return Vec::new() };
            quads.extend(patch_ground(definitions, node, control_points, patch).land);
        }
        ItemData::Road { look, start_node, end_node, relief, .. } => {
            let (Some(start), Some(end)) = (map.nodes.get(start_node), map.nodes.get(end_node)) else {
                return Vec::new();
            };
            let road_look = definitions.road_looks.get(look);
            let width = road_look.map_or(8.0, |look| look.width() + look.offset);
            let terrain = map.road_terrain.get(&item.uid);
            if terrain
                .is_some_and(|terrain| has_land(definitions, &terrain.right) || has_land(definitions, &terrain.left))
            {
                let line = geometry::road_curve(start, end);
                quads.extend(surface_quads(&line, &geometry::road_heights(start, end), width));
            }
            if let Some(terrain) = terrain {
                for (side, relief, sign) in [(&terrain.right, &relief[0], 1.0), (&terrain.left, &relief[1], -1.0)] {
                    quads.extend(strip_ground(definitions, start, end, width / 2.0, side, relief, sign).land);
                }
            }
        }
        _ => return Vec::new(),
    }
    let mut pieces: Vec<u32> = quads.iter().flat_map(|quad| water.under(quad)).collect();
    pieces.sort_unstable();
    pieces.dedup();
    pieces
}

/// What an item's drawing works out from the map alone, before it's drawn: its terrain's land, or a road's
/// line, outline, terrain and the lines it's drawn as. Nothing for other items (a junction's drawing reads
/// the prefabs, kept one at a time).
pub(super) enum Work {
    None,
    Terrain([PlacedGround; 2]),
    Patch(PlacedGround),
    Road(RoadWork),
}

pub(super) struct RoadWork {
    /// Its heights along its line.
    pub(super) heights: Vec<f32>,
    /// Its surface as land on the grid (along its lanes, as wide as it is): the cells of each piece of it.
    pub(super) outline: Vec<Vec<std::ops::Range<usize>>>,
    /// Its surface over the painted water under it, where it hides it: on the ground (land beside it, in its
    /// terrain), not a bridge's.
    pub(super) surface: Vec<(u32, [Vertex; 4])>,
    /// Its terrain either side, starting at its edge.
    pub(super) grounds: Option<[PlacedGround; 2]>,
    /// Its class if it's shown, and the lines it's drawn as (on its lanes, which for some looks lie off its
    /// line or apart, as two carriageways: lanes.rs), each with its width.
    pub(super) class: Option<RoadClass>,
    pub(super) lines: Vec<(Vec<Point>, f32)>,
    /// A tunnel all along: it carries a tunnel's railing (its walls and roof).
    pub(super) tunnel: bool,
}

/// Each item's [`Work`], in their order, worked out by `workers` threads, each on a run of them.
pub(super) fn work_out<'a>(
    items: &[(usize, &'a crate::sector::Item)],
    workers: usize,
    work: impl Fn(&'a crate::sector::Item) -> Work + Sync,
) -> Vec<Work> {
    let run = items.len().div_ceil(workers.max(1)).max(1);
    std::thread::scope(|scope| {
        let runs: Vec<_> = items
            .chunks(run)
            .map(|run| scope.spawn(|| run.iter().map(|&(_, item)| work(item)).collect::<Vec<Work>>()))
            .collect();
        runs.into_iter().flat_map(|run| run.join().expect("an items worker")).collect()
    })
}

/// The map an item's drawn on: its items, and the grid and the water its land goes onto, read (not changed)
/// while items are worked out.
pub(super) struct Drawing<'a> {
    pub(super) map: &'a Map,
    pub(super) definitions: &'a Definitions,
    pub(super) measured: &'a HashMap<u64, lanes::LookOffset>,
    pub(super) grid: &'a SeaGrid,
    pub(super) water: &'a Water,
}

pub(super) fn item_work(item: &crate::sector::Item, drawing: &Drawing) -> Work {
    let Drawing { map, definitions, measured, grid, water } = *drawing;
    let placed = |terrain: TerrainGround| PlacedGround::of(terrain, grid, water);
    match &item.data {
        ItemData::Terrain { start_node, end_node, right, left, relief } => {
            let (Some(start), Some(end)) = (map.nodes.get(start_node), map.nodes.get(end_node)) else {
                return Work::None;
            };
            Work::Terrain(
                [(right, &relief[0], 1.0), (left, &relief[1], -1.0)]
                    .map(|(side, relief, sign)| placed(strip_ground(definitions, start, end, 0.0, side, relief, sign))),
            )
        }
        ItemData::BezierPatch { node, control_points, grid: quads } => match map.nodes.get(node) {
            Some(node) => Work::Patch(placed(patch_ground(definitions, node, control_points, quads))),
            None => Work::None,
        },
        ItemData::Road { flags, look, start_node, end_node, relief, railings } => {
            let (Some(start), Some(end)) = (map.nodes.get(start_node), map.nodes.get(end_node)) else {
                return Work::None;
            };
            let road_look = definitions.road_looks.get(look);
            let width = road_look.map_or(8.0, |look| look.width() + look.offset);
            let line = geometry::road_curve(start, end);
            let middle = measured.get(look).map_or(0.0, |offset| offset.trusted());
            let outline = thick_line(&geometry::offset_line(&line, middle), width)
                .iter()
                .map(|ring| grid.runs(&[ring]))
                .collect();
            let heights = geometry::road_heights(start, end);
            let terrain = map.road_terrain.get(&item.uid);
            let surface = match terrain {
                Some(terrain) if has_land(definitions, &terrain.right) || has_land(definitions, &terrain.left) => {
                    water.covering(&surface_quads(&line, &heights, width))
                }
                _ => Vec::new(),
            };
            let grounds = terrain.map(|terrain| {
                [(&terrain.right, &relief[0], 1.0), (&terrain.left, &relief[1], -1.0)].map(|(side, relief, sign)| {
                    placed(strip_ground(definitions, start, end, width / 2.0, side, relief, sign))
                })
            });
            let class = road_look.filter(|_| !flags.hidden && !flags.secret).map(|look| look.class);
            let lines = match class {
                Some(_) => drawn_lines(measured.get(look), road_look)
                    .into_iter()
                    .map(|(shift, width)| (geometry::offset_line(&line, shift), width))
                    .collect(),
                None => Vec::new(),
            };
            let tunnel = railings.iter().any(|railing| definitions.tunnel_railings.contains(railing));
            Work::Road(RoadWork { heights, outline, surface, grounds, class, lines, tunnel })
        }
        _ => Work::None,
    }
}

/// Terrain's land, to go onto the sea's grid and be kept over the painted water it lies over (its water was
/// read before: [`painted_water`]), worked out without changing either: the grid's cells it covers, and the
/// water pieces each of its quads lies over.
pub(super) struct PlacedGround {
    pub(super) runs: Vec<Vec<std::ops::Range<usize>>>,
    pub(super) covered: Vec<(u32, [Vertex; 4])>,
}

impl PlacedGround {
    pub(super) fn of(terrain: TerrainGround, grid: &SeaGrid, water: &Water) -> Self {
        let runs = terrain.land_runs.iter().map(|ring| grid.runs(&[ring])).collect();
        Self { runs, covered: water.covering(&terrain.land) }
    }

    /// Onto the grid and over the water.
    pub(super) fn put(&self, grid: &mut SeaGrid, water: &mut Water) {
        for runs in &self.runs {
            grid.fill(runs, Cell::Land);
        }
        water.cover(&self.covered);
    }
}

/// The quads of a road's surface (`line` with its `heights`, `width` wide), as land over the water.
pub(super) fn surface_quads(line: &[Point], heights: &[f32], width: f32) -> Vec<[Vertex; 4]> {
    let half = width / 2.0;
    (0..line.len().saturating_sub(1).min(heights.len().saturating_sub(1)))
        .filter_map(|i| {
            let (a, b) = (line[i], line[i + 1]);
            let way = direction(a, b)?;
            let across = [-way[1] * half, way[0] * half];
            let (ha, hb) = (heights[i], heights[i + 1]);
            Some([
                [a[0] + across[0], ha, a[1] + across[1]],
                [b[0] + across[0], hb, b[1] + across[1]],
                [b[0] - across[0], hb, b[1] - across[1]],
                [a[0] - across[0], ha, a[1] - across[1]],
            ])
        })
        .collect()
}

/// The shapes of a grid's water quads (`is_water` by row and column), their corners placed by `corner`
/// (column, row).
pub(super) fn water_shapes(
    grid: &QuadGrid,
    is_water: impl Fn(u16, u16) -> bool,
    corner: impl Fn(u16, u16) -> Point,
) -> Vec<Vec<Vec<Point>>> {
    terrain::region_outlines(grid.rows, grid.cols, is_water)
        .into_iter()
        .map(|shape| {
            shape.into_iter().map(|ring| ring.into_iter().map(|(col, row)| corner(col, row)).collect()).collect()
        })
        .collect()
}

pub(super) fn polygon_feature(
    layer: &'static str,
    minzoom: u8,
    rings: &[Vec<Point>],
    props: Vec<(&'static str, Value)>,
) -> Feature {
    let rings = rings.iter().map(|ring| ring.iter().map(|&p| to_mercator(p)).collect()).collect();
    Feature { layer, minzoom, maxzoom: u8::MAX, props, geometry: Geometry::Polygon(rings) }
}

/// The zoom the buildings' tiles have them at (overzoomed past it; the page raises them from 15).
pub(super) const BUILDING_ZOOM: u8 = 14;

/// A building's part to raise (buildings.rs): its outline and holes, how high it reaches and where it starts (metres above the
/// ground), what kind (`building`, `landmark`, `canopy`), and a canopy's id (the page leaves out the one the
/// truck is under).
pub fn building_feature(building: &crate::buildings::Building) -> Feature {
    use crate::world::BuildingKind;
    let kind = match building.kind {
        BuildingKind::Building => "building",
        BuildingKind::Landmark => "landmark",
        BuildingKind::Canopy => "canopy",
    };
    let round = |metres: f32| f64::from((metres * 10.0).round() / 10.0);
    let mut props = vec![
        ("height", Value::Num(round(building.height))),
        ("base", Value::Num(round(building.base))),
        ("kind", Value::Str(kind.to_owned())),
    ];
    if building.kind == BuildingKind::Canopy {
        // Within what a number keeps exactly in the page (2^53).
        props.push(("id", Value::Num((building.uid & ((1 << 53) - 1)) as f64)));
    }
    polygon_feature("building", BUILDING_ZOOM, &building.rings, props)
}

pub(super) fn area_feature(ring: &[Point], color: u8, over: bool) -> Feature {
    let props = vec![("color", Value::Num(color as f64)), ("over", Value::Bool(over))];
    polygon_feature("area", AREA_ZOOM, std::slice::from_ref(&ring.to_vec()), props)
}
