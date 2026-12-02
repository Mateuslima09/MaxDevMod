//! What the Maps app shows, from the game's map: roads (with junction interiors from their prefabs), map
//! areas, land (where the open sea isn't, [`crate::sea`]), painted water and place names, as vector tile
//! features ([`crate::tiles`]).
//!
//! The game's ground plane is metres (x east, z south). MapLibre works in degrees, so positions are
//! scaled as if the world lay on the equator, where a degree is the same distance both ways and Web
//! Mercator barely bends: [`to_lng_lat`]. The UI places the truck with the same scale.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet, VecDeque};

use crate::geometry::{self, Point, PrefabPlacement};
use crate::lanes;
use crate::locale::Strings;
use crate::prefab::{MapPoint, MapPointKind, Prefab, SpawnKind};
use crate::sea::{self, Cell, SeaGrid, SeaOptions};
use crate::sector::{ItemData, Node, Relief, TerrainSide};
use crate::signs;
use crate::terrain::{self, QuadGrid};
use crate::tiles::{Feature, Geometry, Mercator, Value};
use crate::token::{self, token_to_string};
use crate::world::{City, Definitions, LANE_WIDTH, Map, Prefabs, RoadClass};

mod water;
use water::*;
mod items;
pub use items::building_feature;
use items::*;
mod places;
pub use places::has_places;
use places::*;
mod roads;
pub use roads::ROAD_LEVELS;
use roads::*;
mod junctions;
pub(crate) use junctions::prefab_centre_forks;
use junctions::*;
pub use junctions::{JunctionGap, MeetingRoad, junction_gaps, prefab_drawn_roads};

/// Metres in a degree at the equator (WGS 84). Must match the UI (ui/src/cabin/maps/projection.ts).
pub const METRES_PER_DEGREE: f64 = 111_319.490_793_273_57;

pub fn to_lng_lat(p: Point) -> [f64; 2] {
    [p[0] as f64 / METRES_PER_DEGREE, -p[1] as f64 / METRES_PER_DEGREE]
}

/// A ground-plane point in Web Mercator world units (0..1), where vector tiles are cut.
pub fn to_mercator(p: Point) -> Mercator {
    let [lng, lat] = to_lng_lat(p);
    let lat = lat.to_radians();
    [(lng + 180.0) / 360.0, 0.5 - (std::f64::consts::FRAC_PI_4 + lat / 2.0).tan().ln() / (2.0 * std::f64::consts::PI)]
}

/// A rectangle of the ground plane: min x, min z, max x, max z.
#[derive(Clone, Copy, Debug)]
pub struct Bounds(pub [f32; 4]);

impl Bounds {
    pub fn around(centre: Point, radius: f32) -> Self {
        Self([centre[0] - radius, centre[1] - radius, centre[0] + radius, centre[1] + radius])
    }

    pub(crate) fn overlaps(&self, item: &[f32; 4]) -> bool {
        let [x0, z0, x1, z1] = self.0;
        item[0] <= x1 && item[2] >= x0 && item[1] <= z1 && item[3] >= z0
    }
}

/// What an export holds, for a summary.
#[derive(Debug, Default)]
pub struct Counts {
    pub areas: usize,
    pub roads: usize,
    pub prefab_roads: usize,
    /// Roads tapering where lanes are added or dropped.
    pub lane_changes: usize,
    /// Roads handed over to the pieces that split them (a dual carriageway's way in and way out).
    pub splits: usize,
    /// Stretches of road drawn raised over the roads they pass over (bridges), by level (1 and up).
    pub raised: [usize; ROAD_LEVELS as usize - 1],
    /// Stretches of road found in a tunnel's tube ([`mark_tunnels`]; the roads carrying a tunnel's railing apart).
    pub tunnels: usize,
    /// The lines the roads and junction pieces were joined into, up close and further out together.
    pub road_lines: usize,
    /// Places marked with an icon (fuel, services, garages).
    pub places: usize,
    /// Places the player can be routed to (Maps' search), and those left out for want of a road to them.
    pub destinations: usize,
    pub unrouted: usize,
    /// Road number signs.
    pub signs: usize,
    pub prefab_areas: usize,
    pub labels: usize,
    pub missing_prefabs: usize,
    pub water: usize,
    /// Painted water partly hidden under land the game draws higher over it (pieces of it: a terrain side,
    /// a bezier patch).
    pub water_cut: usize,
    /// Land came for a piece of water already drawn, so the map was drawn again holding every piece's land
    /// to the end (it never should: what can put land over a piece is found first).
    pub water_late: bool,
    pub land: usize,
}

/// A place name, drawn by the page.
#[derive(Clone, Debug)]
pub struct Label {
    /// The place's own name, in its own language and script (the game's `city_name`).
    pub name: String,
    /// Its name in the player's language, when that's different.
    pub localized: Option<String>,
    pub kind: &'static str,
    pub at: Point,
    /// How many people live there: smaller places' names give way when they'd overlap.
    pub population: u32,
}

/// A place the player can be routed to (Maps' search): what and where, in which city, and the map node the
/// game's GPS takes it as: one a road joins, as the game's map puts a waypoint on the road beside a building
/// (a junction's end with nothing joined, such as a service area's unused one, leaves the game's route
/// ending there).
#[derive(Clone, Debug)]
pub struct Destination {
    /// As the map's place layer names its kinds (`fuel`, `company`…), or `city`.
    pub kind: &'static str,
    /// Its own name (a brand's, a company's, a port's; a city's own), if it has one: a filling station with
    /// none is simply a filling station.
    pub name: Option<String>,
    /// A city's name in the player's language, when that's different.
    pub localized: Option<String>,
    /// The city it's in, or the nearest within reach (a token).
    pub city: Option<u64>,
    pub at: Point,
    pub node: u64,
}

pub struct Export {
    pub features: Vec<Feature>,
    pub labels: Vec<Label>,
    pub destinations: Vec<Destination>,
    pub counts: Counts,
    /// Every fuel pump: where the game fills the tank (its green icon), shown on the map or not (for refuelling
    /// by hand, beside the tiles as `pumps.json`).
    pub pumps: Vec<Point>,
    /// Every shown junction whose drawn road splits at a point inside it ([`CentreFork`]): its model's
    /// path and where (an audit of how junctions are drawn).
    pub centre_forks: Vec<(String, Point)>,
    /// The painted water's area as the game paints it, and as it shows (where no land lies over it), m².
    pub water_area: [f32; 2],
    /// The grid the open sea was found on, for checking it.
    pub sea: SeaGrid,
}

/// How far the coast may stray when its points are thinned, metres.
const COAST_TOLERANCE: f32 = 3.0;

/// The zooms things appear from: the land and motorways from afar, side streets only up close.
const LAND_ZOOM: u8 = 6;
const PAINTED_WATER_ZOOM: u8 = 10;
const AREA_ZOOM: u8 = 12;
/// Junctions' own road segments: too small to see further out, and there are many of them.
const JUNCTION_ZOOM: u8 = 11;

fn road_zoom(class: RoadClass) -> u8 {
    match class {
        RoadClass::Motorway => 6,
        RoadClass::Trunk => 8,
        RoadClass::Local => 11,
        RoadClass::Rail => 12,
        RoadClass::Minor => 13,
    }
}

/// How far [`export`] is after each of its steps, of the whole: its lanes measured, the painted water read,
/// the roads' classes known, every item drawn, the water shown, the sea found, the land traced, the roads
/// joined (then the places routed). Measured on ProMods 2.84's whole map (2026-10-18: 53 s in all; the items
/// 24 s, the water 11 s, the sea 6 s, the land 3 s, the roads 5 s).
const DRAWING_STEPS: [f32; 8] = [0.01, 0.06, 0.07, 0.52, 0.73, 0.85, 0.91, 0.99];

/// The map inside `bounds`, as tile features in six layers:
///
/// - `sea`: the sea across the whole area, under everything (one rectangle: the page draws the sea
///   beyond it, as far as the map shows, as the game's world lies in the sea);
/// - `land`: everything the sea doesn't cover, over it;
/// - `water`: ground the game paints with water (sea along the coasts, rivers, lakes);
/// - `area`: polygons with `color` (0 paved, 1 light, 2 dark, 3 green) and `over` (drawn above roads);
/// - `road`: centre lines with `class` (`motorway`, `trunk`, `local`, `minor`, `rail`) and `width` in
///   metres;
/// - `place`: points with `kind` (`fuel`, `service`, `garage`, `dealer`, `company`, `parking`, `hotel`,
///   `recruitment`, `weigh`, `ferry`, `train`, `toll`, `border`) and `name` (its own: a dealer's brand, a
///   company, a port; or else what it is, in the player's language), where the page draws icons; garages
///   also with their `city` and `sale_name` (what one for sale is called);
/// - `sign`: points where the game shows a road's number, with `sign`, its image's name in the sprite
///   sheet ([`crate::signs`]); only the signs in `signs` (those on the sheet).
///
/// And place names, in their own language and in the player's (`strings`), for the page to draw. Hidden
/// items, and secret ones (roads the player discovers by driving them), are left out (but not as ground
/// for finding the sea: the land under a hidden road is still land).
///
/// `progress` is told how far it is, 0 to 1, after each step and through its pass over the map's items
/// (each step's share measured on a whole map, [`DRAWING_STEPS`]), so a long one shows it's going.
///
/// `stream_water`: each piece of painted water drawn, and its land let go, as soon as the last item that can
/// put land over it is drawn (found first: [`water_reach`]); otherwise all at the end. Land coming for a piece
/// already drawn (its reach misjudged) is told in [`Counts::water_late`]: the map should then be drawn again,
/// from the map read anew, without (`export::export` does).
///
/// Each item's terrain (and a road's) is let go once it's drawn (nothing after reads it): the map comes back
/// without it.
///
/// `stop`, once set, ends it after the batch of items or the step it's in: `None`.
#[allow(clippy::too_many_arguments)]
pub fn export(
    map: &mut Map,
    definitions: &Definitions,
    strings: &Strings,
    prefabs: &mut Prefabs,
    signs: &BTreeSet<String>,
    bounds: Bounds,
    options: SeaOptions,
    stream_water: bool,
    stop: &std::sync::Arc<std::sync::atomic::AtomicBool>,
    progress: &mut dyn FnMut(f32),
) -> Option<Export> {
    let stopped = || stop.load(std::sync::atomic::Ordering::Relaxed);
    let [lanes_done, painted_done, classes_done, items_done, water_done, sea_done, land_done, roads_done] =
        DRAWING_STEPS;
    let mut features = Vec::new();
    let mut roads = Vec::new();
    let mut counts = Counts::default();
    let mut centre_forks = Vec::new();
    // Where each road look's lanes lie, from the prefabs' lanes (lanes.rs): off its line, or as two
    // carriageways.
    let measured = lanes::road_offsets(map, prefabs);
    progress(lanes_done);
    // City token → its largest area and that area's centre.
    let mut cities: HashMap<u64, (f32, Point)> = HashMap::new();
    // Ferry port or train terminal token → whether it's a train terminal, and its docks' positions.
    let mut ferries: BTreeMap<u64, (bool, Vec<Point>)> = BTreeMap::new();
    // The places overlays mark, and those prefabs do (an overlay may mark one a prefab already has).
    let mut overlay_places: Vec<(Place, Point)> = Vec::new();
    let mut prefab_places_at: Vec<(Place, Point)> = Vec::new();
    let mut pumps: Vec<Point> = Vec::new();
    // Rest areas made of roads and models, marked only by their rest triggers: each trigger's middle.
    let mut rest_triggers: Vec<Point> = Vec::new();
    // Where the player can be routed: each place as found (its kind, name, where, and the junction it's
    // part of), routed once every junction's joined ends and every road are known.
    let mut to_route: Vec<(Place, Option<String>, Point, Option<u64>)> = Vec::new();
    let mut joined_ends: HashMap<u64, Vec<(u64, Point)>> = HashMap::new();
    let mut road_ends = NodeGrid::default();
    let mut track_ends = NodeGrid::default();
    // Land goes straight onto the sea's grid (a whole map's terrain is millions of quads). Painted water is
    // read first, and the land over it kept as the land is read: the water is painted on the grid and drawn
    // once all land is there, where no land hides it.
    let mut grid = SeaGrid::new(bounds.0, options.cell);
    let mut water = Water::stopping(painted_water(map, definitions, &bounds), stop.clone());
    progress(painted_done);

    // The class of every road, for the junctions they lead into.
    let road_classes: HashMap<u64, RoadClass> = map
        .items
        .iter()
        .filter_map(|item| match &item.data {
            ItemData::Road { look, .. } => Some((item.uid, definitions.road_looks.get(look)?.class)),
            _ => None,
        })
        .collect();
    let point_classes = prefab_point_classes(map, prefabs, &road_classes);
    // How every shown road drawn as one line is drawn (how far right of its line, how wide), for the places'
    // prefabs they lead into.
    let road_lines: HashMap<u64, (f32, f32)> = map
        .items
        .iter()
        .filter_map(|item| match &item.data {
            ItemData::Road { look, flags, .. } if !flags.hidden && !flags.secret => {
                match drawn_lines(measured.get(look), definitions.road_looks.get(look))[..] {
                    [line] => Some((item.uid, line)),
                    _ => None,
                }
            }
            _ => None,
        })
        .collect();
    let fuel_brands = fuel_brands(map, definitions, strings, prefabs);
    // The cities' areas, for the city each garage belongs to.
    let city_areas: Vec<(u64, [f32; 4])> = map
        .items
        .iter()
        .filter_map(|item| match &item.data {
            ItemData::City { city, width, height, .. } => {
                let [x, z] = [item.bounds[0], item.bounds[1]];
                Some((*city, [x, z, x + width, z + height]))
            }
            _ => None,
        })
        .collect();

    progress(classes_done);
    // Told every hundredth of the items.
    let every = (map.items.len() / 100).max(1);
    let all_items = map.items.len().max(1);
    let share = |index: usize| index as f32 / all_items as f32;
    // A batch of items' shapes worked out on every core at once (terrain, a road's line and outline: what
    // takes the time), then each item drawn with them in the map's order, as one at a time would: the same
    // export, byte for byte.
    let drawn: Vec<usize> = (0..map.items.len()).filter(|&index| bounds.overlaps(&map.items[index].bounds)).collect();
    // Roads by uid, to let a road's terrain go once the last road with its uid is drawn (two may share one).
    let mut roads_left: HashMap<u64, usize> = HashMap::new();
    for &index in &drawn {
        if let ItemData::Road { .. } = map.items[index].data {
            *roads_left.entry(map.items[index].uid).or_default() += 1;
        }
    }
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get());
    // Each piece of painted water, by the last item that can put land over it: drawn once that's drawn.
    let mut finishing: Vec<(usize, usize)> = if stream_water {
        let items: Vec<(usize, &crate::sector::Item)> = drawn.iter().map(|&index| (index, &map.items[index])).collect();
        let last = water_reach(&items, map, definitions, &water, prefabs, workers);
        let mut order: Vec<(usize, usize)> =
            last.iter().enumerate().filter_map(|(piece, last)| Some(((*last)?, piece))).collect();
        order.sort_unstable();
        order
    } else {
        Vec::new()
    };
    finishing.reverse();
    for indices in drawn.chunks(WORK_BATCH) {
        // The batch drawn (the map only read), then its terrain let go.
        {
            let map = &*map;
            let batch: Vec<(usize, &crate::sector::Item)> =
                indices.iter().map(|&index| (index, &map.items[index])).collect();
            let batch = batch.as_slice();
            let drawing = Drawing { map, definitions, measured: &measured, grid: &grid, water: &water };
            let mut worked = work_out(batch, workers, |item| item_work(item, &drawing)).into_iter();
            for &(index, item) in batch {
                let work = worked.next().unwrap_or(Work::None);
                if index % every == 0 {
                    progress(classes_done + (items_done - classes_done) * share(index));
                }
                match &item.data {
                    ItemData::Terrain { .. } => {
                        let Work::Terrain(sides) = work else { continue };
                        for side in sides {
                            side.put(&mut grid, &mut water);
                        }
                    }
                    ItemData::BezierPatch { .. } => {
                        let Work::Patch(patch) = work else { continue };
                        patch.put(&mut grid, &mut water);
                    }
                    ItemData::Road { flags, look, start_node, end_node, .. } => {
                        let (Work::Road(road), Some(start), Some(end)) =
                            (work, map.nodes.get(start_node), map.nodes.get(end_node))
                        else {
                            continue;
                        };
                        // The ends of roads a truck drives (not paths, dirt tracks or rails), for places with no
                        // junction of their own to be routed to.
                        let driven = definitions.road_looks.get(look).is_some_and(|look| {
                            matches!(look.class, RoadClass::Local | RoadClass::Trunk | RoadClass::Motorway)
                        });
                        if driven && !flags.hidden && !flags.secret {
                            road_ends.add(*start_node, [start.position[0], start.position[2]]);
                            road_ends.add(*end_node, [end.position[0], end.position[2]]);
                        }
                        // Dirt tracks a truck may drive (routed: routing.rs), for a place none of those reach:
                        // a protected map's farms and depots down a dirt road (owner 2026-12-02, Eldorado); on a
                        // Mapa Vivo, those no vehicle drives too (Minas Gerais's `minim dirt`: the game routes to the
                        // farms at their ends, and so does the route, for its last stretch).
                        let track = definitions.road_looks.get(look).is_some_and(|look| {
                            if look.no_vehicles {
                                definitions.tracks_to_places && look.class != RoadClass::Rail
                            } else {
                                look.class == RoadClass::Minor
                            }
                        });
                        if track && !flags.hidden && !flags.secret {
                            track_ends.add(*start_node, [start.position[0], start.position[2]]);
                            track_ends.add(*end_node, [end.position[0], end.position[2]]);
                        }
                        for runs in &road.outline {
                            grid.fill(runs, Cell::Land);
                        }
                        water.cover(&road.surface);
                        for side in road.grounds.iter().flatten() {
                            side.put(&mut grid, &mut water);
                        }
                        if let Some(class) = road.class {
                            for (points, width) in road.lines {
                                let heights = road.heights.clone();
                                roads.push(RoadLine {
                                    points,
                                    heights,
                                    class,
                                    width,
                                    minzoom: road_zoom(class),
                                    level: 0,
                                    tunnel: road.tunnel,
                                });
                            }
                            counts.roads += 1;
                        }
                    }
                    ItemData::Prefab { flags, model, nodes, origin, .. } => {
                        let Some(prefab) = prefabs.get(*model) else {
                            counts.missing_prefabs += 1;
                            continue;
                        };
                        let Some(placement) = place_prefab(map, prefab, nodes, *origin as usize) else { continue };
                        let shown = !flags.hidden && !flags.secret;
                        // Its ends something joins (a road, another junction): where its places are routed to.
                        let ends: Vec<(u64, Point)> = nodes
                            .iter()
                            .filter_map(|uid| {
                                let node = map.nodes.get(uid)?;
                                let joined = node.forward_item != 0 && node.backward_item != 0;
                                joined.then_some((*uid, [node.position[0], node.position[2]]))
                            })
                            .collect();
                        if !ends.is_empty() {
                            joined_ends.insert(item.uid, ends);
                        }
                        let classes = point_classes.get(&item.uid).map_or(&[][..], Vec::as_slice);
                        // Which of its ends something joins (a road, another prefab), by prefab node.
                        let joined: Vec<bool> = (0..prefab.nodes.len())
                            .map(|end| {
                                let world = geometry::prefab_world_node(end, *origin as usize, prefab.nodes.len());
                                let node = nodes.get(world).and_then(|uid| map.nodes.get(uid));
                                node.is_some_and(|node| node.forward_item != 0 && node.backward_item != 0)
                            })
                            .collect();
                        // The road meeting each of its ends as it's drawn, by prefab node.
                        let meeting: Vec<Option<MeetingRoad>> = (0..prefab.nodes.len())
                            .map(|end| {
                                let world = geometry::prefab_world_node(end, *origin as usize, prefab.nodes.len());
                                let node = nodes.get(world).and_then(|uid| map.nodes.get(uid))?;
                                let (shift, width) = [node.forward_item, node.backward_item]
                                    .into_iter()
                                    .filter(|&uid| uid != item.uid)
                                    .find_map(|uid| road_lines.get(&uid).copied())?;
                                // Its line at the node, moved right of the way it runs as it's drawn; then how far
                                // right of the prefab's end, facing into the prefab, that is (the placement only
                                // turns and moves the prefab: the same in its own space).
                                let (way, at) = (geometry::node_forward(node), geometry::node_point(node));
                                let drawn = [at[0] - way[1] * shift, at[1] + way[0] * shift];
                                let own = &prefab.nodes[end];
                                let from = placement.place(own.position);
                                let to = placement
                                    .place([own.position[0] + own.direction[0], own.position[1] + own.direction[1]]);
                                let into = unit([to[0] - from[0], to[1] - from[1]])?;
                                let across = lanes::right_of(into, [drawn[0] - from[0], drawn[1] - from[1]]);
                                Some(MeetingRoad { width, across })
                            })
                            .collect();
                        // Under the roads, whatever the prefab says: its "over roads" areas (a filling station's
                        // forecourt) would hide the roads through them, which run on to the pumps on our map.
                        let mut areas: Vec<(Vec<Point>, Vec<Point>)> = Vec::new();
                        for (own, color) in prefab_areas(prefab) {
                            let ring: Vec<Point> = own.iter().map(|&p| placement.place(p)).collect();
                            areas.push((own, ring.clone()));
                            grid.paint(&ring, Cell::Land);
                            if shown {
                                features.push(area_feature(&ring, color, false));
                                counts.prefab_areas += 1;
                            }
                        }
                        // Every pump of its own, hidden or not: the game fills the tank there all the same.
                        pumps.extend(
                            prefab
                                .spawn_points
                                .iter()
                                .filter(|point| point.kind == SpawnKind::Fuel)
                                .map(|point| placement.place(point.position)),
                        );
                        if shown {
                            let path = definitions.prefab_paths.get(model).map_or("", String::as_str);
                            for (place, at) in prefab_places(prefab, is_hotel(path)) {
                                // A dealer is named after its brand, which its prefab's folder says; a filling station
                                // a fuel company owns, after the company; any other place (and a dealer of no brand)
                                // by what it is.
                                let brand = match place {
                                    Place::Dealer => {
                                        definitions.prefab_paths.get(model).and_then(|path| dealer_brand(path, strings))
                                    }
                                    Place::Fuel => fuel_brands.stations.get(&item.uid).cloned(),
                                    _ => None,
                                };
                                let at = placement.place(at);
                                // Routed to under its own name only (a brand's); the page says what it is otherwise.
                                to_route.push((place, brand.clone(), at, Some(item.uid)));
                                let name = brand.or_else(|| place.generic_name(strings));
                                prefab_places_at.push((place, at));
                                let mut feature = place_feature(at, place, name);
                                // A garage: its city (the save game says which cities' garages the player owns, so
                                // the page draws theirs as theirs), and its name for when it's for sale.
                                if place == Place::Garage {
                                    let city = city_of(at, &city_areas).and_then(token_to_string);
                                    feature.props.extend(city.map(|city| ("city", Value::Str(city))));
                                    let for_sale = strings.resolve("@@mapl_garage@@").map(str::to_owned);
                                    feature.props.extend(for_sale.map(|name| ("sale_name", Value::Str(name))));
                                }
                                features.push(feature);
                                counts.places += 1;
                            }
                        }
                        if shown {
                            let path = definitions.prefab_paths.get(model).cloned().unwrap_or_default();
                            for at in prefab_centre_forks(prefab) {
                                centre_forks.push((path.clone(), placement.place(at)));
                            }
                        }
                        // How high each of its ends is where it's placed, by prefab node: a junction's roads are as
                        // high as the ends they run between (a template junction bends to the ground). Unless its
                        // lanes lie at different heights in the prefab itself (a road over another inside it, slip
                        // roads climbing between them): then as high as the lane they run along, lifted into the world
                        // as its ends are. (Its map points' own heights are no guide: in many they're all 0.)
                        let end_heights: Vec<Option<f32>> = (0..prefab.nodes.len())
                            .map(|own| {
                                let world = geometry::prefab_world_node(own, *origin as usize, prefab.nodes.len());
                                nodes.get(world).and_then(|uid| map.nodes.get(uid)).map(|node| node.position[1])
                            })
                            .collect();
                        let known: Vec<(Point, f32)> = prefab
                            .nodes
                            .iter()
                            .zip(&end_heights)
                            .filter_map(|(end, &height)| Some((end.position, height?)))
                            .collect();
                        let lanes = lanes_by_height(prefab);
                        let lifts: Vec<(Point, f32)> = prefab
                            .nodes
                            .iter()
                            .zip(&end_heights)
                            .filter_map(|(end, &height)| Some((end.position, height? - end.height)))
                            .collect();
                        // Its ground: round its roads (a crossing's corners between its arms) and its areas (a depot's
                        // yards), at their heights.
                        let mut ground_points: Vec<Vertex> = areas
                            .iter()
                            .flat_map(|(own, ring)| {
                                own.iter().zip(ring).map(|(&own, &at)| [at[0], blended(&known, own), at[1]])
                            })
                            .collect();
                        for (line, ends, class, width) in prefab_road_lines(prefab, classes, &joined, &meeting) {
                            // Where it ends inside, as high as the ends around it.
                            let height_at = |end: Option<usize>, at: Point| {
                                end.and_then(|end| end_heights.get(end).copied().flatten())
                                    .unwrap_or_else(|| blended(&known, at))
                            };
                            let (first, last) = (line[0], line[line.len() - 1]);
                            let mut heights = climbing(&line, height_at(ends[0], first), height_at(ends[1], last));
                            if let Some(lanes) = &lanes {
                                for ((height, &at), lane) in
                                    heights.iter_mut().zip(&line).zip(lane_heights(lanes, &line))
                                {
                                    if let Some(lane) = lane {
                                        *height = lane + blended(&lifts, at);
                                    }
                                }
                            }
                            let line: Vec<Point> = line.iter().map(|&p| placement.place(p)).collect();
                            for ring in thick_line(&line, width) {
                                grid.paint(&ring, Cell::Land);
                            }
                            ground_points.extend(road_edges(&line, &heights, width));
                            if shown {
                                roads.push(RoadLine {
                                    points: line,
                                    heights,
                                    class,
                                    width,
                                    minzoom: road_zoom(class).max(JUNCTION_ZOOM),
                                    level: 0,
                                    tunnel: false,
                                });
                                counts.prefab_roads += 1;
                            }
                        }
                        water.ground(&ground_points);
                    }
                    ItemData::MapArea { flags, draw_over, nodes, color } => {
                        let ring: Vec<Point> =
                            nodes.iter().filter_map(|uid| map.nodes.get(uid)).map(geometry::node_point).collect();
                        if ring.len() < 3 {
                            continue;
                        }
                        grid.paint(&ring, Cell::Land);
                        if !flags.hidden && !flags.secret {
                            features.push(area_feature(&ring, *color as u8, *draw_over));
                            counts.areas += 1;
                        }
                    }
                    // A company's depot, named; dealers' own depots (DAF's, Scania's, Volvo's: `*_dlr`) are shown as
                    // their dealers already, and a fuel company's filling stations as filling stations (named after it).
                    ItemData::Company { company, prefab, node, .. } => {
                        let is_dealer = token_to_string(*company).is_some_and(|token| token.ends_with("_dlr"));
                        let (Some(name), Some(node)) = (definitions.companies.get(company), map.nodes.get(node)) else {
                            continue;
                        };
                        if is_dealer || fuel_brands.companies.contains(company) {
                            continue;
                        }
                        let at = [node.position[0], node.position[2]];
                        let name = strings.resolve(name).unwrap_or(name).to_owned();
                        to_route.push((Place::Company, Some(name.clone()), at, Some(*prefab)));
                        features.push(place_feature(at, Place::Company, Some(name)));
                        counts.places += 1;
                    }
                    ItemData::MapOverlay { node, .. } => {
                        let Some(node) = map.nodes.get(node) else { continue };
                        let at = [node.position[0], node.position[2]];
                        if let Some(place) = Place::of_overlay(&item.data) {
                            overlay_places.push((place, at));
                        } else if let Some(sign) = signs::road_sign(&item.data).filter(|sign| signs.contains(sign)) {
                            features.push(sign_feature(at, sign));
                            counts.signs += 1;
                        }
                    }
                    ItemData::RestTrigger { nodes } => {
                        let corners: Vec<Point> = nodes
                            .iter()
                            .filter_map(|node| map.nodes.get(node).map(|node| [node.position[0], node.position[2]]))
                            .collect();
                        if !corners.is_empty() {
                            let count = corners.len() as f32;
                            rest_triggers.push(
                                corners
                                    .iter()
                                    .fold([0.0, 0.0], |sum, at| [sum[0] + at[0] / count, sum[1] + at[1] / count]),
                            );
                        }
                    }
                    ItemData::Ferry { train, port, node } => {
                        if let Some(node) = map.nodes.get(node) {
                            let entry = ferries.entry(*port).or_insert((*train, Vec::new()));
                            entry.1.push([node.position[0], node.position[2]]);
                        }
                    }
                    ItemData::City { hidden: false, city, width, height, .. } => {
                        // A city is often several areas: its name goes on the largest.
                        let area = width * height;
                        // The city item's box starts at its position.
                        let centre = [item.bounds[0] + width / 2.0, item.bounds[1] + height / 2.0];
                        let best = cities.entry(*city).or_insert((0.0, centre));
                        if area > best.0 {
                            *best = (area, centre);
                        }
                    }
                    _ => {}
                }
            }
            let through = batch.last().map_or(0, |&(index, _)| index);
            let mut ready = Vec::new();
            while finishing.last().is_some_and(|&(last, _)| last <= through) {
                ready.extend(finishing.pop().map(|(_, piece)| piece));
            }
            water.finish(&ready);
        }
        if stopped() {
            return None;
        }
        for &index in indices {
            let item = &mut map.items[index];
            match item.data {
                ItemData::Terrain { .. } | ItemData::BezierPatch { .. } => item.data = ItemData::Other,
                ItemData::Road { .. } => {
                    let uid = item.uid;
                    if let Some(left) = roads_left.get_mut(&uid) {
                        *left -= 1;
                        if *left == 0 {
                            map.road_terrain.remove(&uid);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    // The sea under the whole area, and the land over it; then the painted water. (The sea comes with each
    // tile rather than as the page's background, so a tile still loading shows as plain ground, not as
    // open sea.)
    progress(items_done);
    let shown = water.shown(&mut |done| progress(items_done + (water_done - items_done) * done));
    for shape in &shown {
        grid.paint_rings(shape, Cell::Water);
    }
    let water_area = [water.area, shown.iter().map(|shape| shape_area(shape)).sum()];
    counts.water_cut = water.cut();
    counts.water_late = water.late;
    // Its pieces and the land kept over them (on a whole map, gigabytes) aren't needed any more: not held
    // through the sea's grid, the build's biggest step for memory.
    drop(water);
    progress(water_done);
    if stopped() {
        return None;
    }
    grid.find_sea_telling(options, &mut |done| progress(water_done + (sea_done - water_done) * done));
    if stopped() {
        return None;
    }
    let [x0, z0, x1, z1] = grid.traced_bounds();
    let whole_area = vec![vec![[x0, z0], [x1, z0], [x1, z1], [x0, z1]]];
    features.push(polygon_feature("sea", LAND_ZOOM, &whole_area, Vec::new()));
    progress(sea_done);
    let land = sea::land_shapes_telling(&grid, COAST_TOLERANCE, &mut |done| {
        progress(sea_done + (land_done - sea_done) * done);
    });
    for shape in land {
        let mut rings = vec![shape.outline];
        rings.extend(shape.holes);
        features.push(polygon_feature("land", LAND_ZOOM, &rings, Vec::new()));
        counts.land += 1;
    }
    counts.water = shown.len();
    features.extend(shown.iter().map(|shape| polygon_feature("water", PAINTED_WATER_ZOOM, shape, Vec::new())));

    // The overlays' places, but for one a prefab marks already (a weigh station both mark).
    for (place, at) in overlay_places {
        let known = prefab_places_at.iter().any(|&(other, there)| other == place && distance(at, there) < SAME_PLACE);
        if !known {
            // The places a player drives to (the Mapa Vivo's), searchable as a prefab's are.
            if matches!(place, Place::Fuel | Place::Service | Place::Garage | Place::Dealer | Place::Recruitment) {
                to_route.push((place, None, at, None));
            }
            features.push(place_feature(at, place, place.generic_name(strings)));
            counts.places += 1;
        }
    }

    for at in lone_rests(&rest_triggers, &prefab_places_at) {
        to_route.push((Place::Parking, None, at, None));
        features.push(place_feature(at, Place::Parking, Place::Parking.generic_name(strings)));
        counts.places += 1;
    }

    // One icon a port or terminal, at the middle of its docks, named as the game names it.
    for (port, (train, docks)) in ferries {
        let count = docks.len() as f32;
        let at = docks.iter().fold([0.0, 0.0], |sum, dock| [sum[0] + dock[0] / count, sum[1] + dock[1] / count]);
        let place = if train { Place::Train } else { Place::Ferry };
        let name = definitions.ferries.get(&port).map(|name| strings.resolve(name).unwrap_or(name).to_owned());
        to_route.push((place, name.clone(), at, None));
        features.push(place_feature(at, place, name.or_else(|| place.generic_name(strings))));
        counts.places += 1;
    }

    let mut cities: Vec<_> = cities.into_iter().collect();
    cities.sort_by_key(|(city, _)| *city);
    // Each city's label, by the city (routed to as a place too, below).
    let routed_cities: Vec<(u64, Label)> = cities
        .into_iter()
        .filter_map(|(city, (_, at))| {
            let City { name, population, localized } = definitions.cities.get(&city)?;
            let localized = localized.as_deref().and_then(|text| strings.resolve(text)).filter(|text| text != name);
            let label = Label {
                name: name.clone(),
                localized: localized.map(str::to_owned),
                kind: "city",
                at,
                population: *population,
            };
            Some((city, label))
        })
        .collect();
    let labels: Vec<Label> = routed_cities.iter().map(|(_, label)| label.clone()).collect();
    counts.labels = labels.len();
    progress(land_done);
    if stopped() {
        return None;
    }
    let roads = taper_lane_changes(hand_over_splits(roads, &mut counts.splits), &mut counts.lane_changes);
    // The tunnels' tubes, as their curve items lay them.
    let tubes: Vec<Tube> = map
        .items
        .iter()
        .filter_map(|item| match &item.data {
            ItemData::Curve { model, start_node, end_node, .. } if definitions.tunnel_curves.contains(model) => {
                let (start, end) = (map.nodes.get(start_node)?, map.nodes.get(end_node)?);
                Some(Tube { points: geometry::road_curve(start, end), heights: geometry::road_heights(start, end) })
            }
            _ => None,
        })
        .collect();
    let roads = road_levels(mark_tunnels(roads, &tubes, &mut counts.tunnels), &mut counts.raised);
    let road_features = road_features(roads);
    counts.road_lines = road_features.len();
    features.extend(road_features);
    // Every place routed to a joined end of its junction, the nearest; else (a port, a junction with none) to
    // the nearest end of a road nearby. A city to the road end nearest its centre.
    progress(roads_done);
    let mut destinations = Vec::new();
    for (place, name, at, junction) in to_route {
        let node = junction
            .and_then(|uid| joined_ends.get(&uid))
            .and_then(|ends| nearest_end(ends, at))
            .or_else(|| road_ends.nearest(at, PLACE_ROAD_REACH))
            .or_else(|| track_ends.nearest(at, PLACE_ROAD_REACH))
            // A site of junctions joined to one another, its road farther (a protected map's): the nearest road.
            .or_else(|| nearest_of(&road_ends, &track_ends, at, PLACE_FAR_REACH));
        match node {
            Some(node) => destinations.push(Destination {
                kind: place.name(),
                name,
                localized: None,
                city: city_of(at, &city_areas),
                at,
                node,
            }),
            None => counts.unrouted += 1,
        }
    }
    for (city, label) in &routed_cities {
        // A road at the city, else the nearest end of a road or a track (a farm a protected map names a city: Faz
        // Boa Vista, its farm down a track).
        let node = if definitions.tracks_to_places {
            road_ends.nearest(label.at, PLACE_ROAD_REACH).or_else(|| nearest_of(&road_ends, &track_ends, label.at, CITY_ROAD_REACH))
        } else {
            road_ends.nearest(label.at, CITY_ROAD_REACH).or_else(|| track_ends.nearest(label.at, CITY_ROAD_REACH))
        };
        match node {
            Some(node) => destinations.push(Destination {
                kind: "city",
                name: Some(label.name.clone()),
                localized: label.localized.clone(),
                city: Some(*city),
                at: label.at,
                node,
            }),
            None => counts.unrouted += 1,
        }
    }
    let destinations = one_each(destinations);
    progress(1.0);
    counts.destinations = destinations.len();
    Some(Export { features, labels, destinations, counts, pumps, centre_forks, water_area, sea: grid })
}

#[cfg(test)]
mod tests;
