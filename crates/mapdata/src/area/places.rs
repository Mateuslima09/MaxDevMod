//! Place names and icons: fuel stations and their brands, dealers, rests, depots, ports, cities and the
//! destinations the Maps app offers.

use super::*;

/// A place the map marks with an icon: what a prefab's spawn points mark, where it offers rest, a company's
/// depot, or a ferry port or train terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Place {
    Fuel,
    Service,
    /// A garage the player can own (owned or for sale: which, the save game knows, not the map).
    Garage,
    /// A truck dealer.
    Dealer,
    /// A company's depot.
    Company,
    /// Where the player can rest: a rest area, or a filling station's or a service area's resting place.
    Parking,
    /// A hotel (a resting place, in the game's terms, but a hotel's).
    Hotel,
    /// A recruitment agency (drivers to hire).
    Recruitment,
    WeighStation,
    Ferry,
    /// A train terminal (the Channel Tunnel's shuttles).
    Train,
    /// A toll gate.
    Toll,
    /// A border crossing.
    Border,
}

impl Place {
    pub(super) fn of(kind: SpawnKind) -> Option<Self> {
        match kind {
            SpawnKind::Fuel => Some(Self::Fuel),
            SpawnKind::Service => Some(Self::Service),
            SpawnKind::Garage | SpawnKind::GarageForSale => Some(Self::Garage),
            SpawnKind::TruckDealer => Some(Self::Dealer),
            SpawnKind::Recruitment => Some(Self::Recruitment),
            SpawnKind::WeighStation => Some(Self::WeighStation),
            _ => None,
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Fuel => "fuel",
            Self::Service => "service",
            Self::Garage => "garage",
            Self::Dealer => "dealer",
            Self::Company => "company",
            Self::Parking => "parking",
            Self::Hotel => "hotel",
            Self::Recruitment => "recruitment",
            Self::WeighStation => "weigh",
            Self::Ferry => "ferry",
            Self::Train => "train",
            Self::Toll => "toll",
            Self::Border => "border",
        }
    }

    /// The place a map overlay marks, by the icon it names: toll gates, border crossings and weigh stations
    /// (some weigh stations are marked so, others by their prefab's spawn points).
    pub(super) fn of_overlay(item: &ItemData) -> Option<Self> {
        let ItemData::MapOverlay { flags, kind: 0, icon, .. } = item else { return None };
        if flags.hidden || flags.secret {
            return None;
        }
        match token_to_string(*icon)?.as_str() {
            "toll_ico" => Some(Self::Toll),
            "border_ico" => Some(Self::Border),
            "weigh_ico" => Some(Self::WeighStation),
            // A protected mod's places, as the Mapa Vivo marks them (live.rs).
            "gas_ico" => Some(Self::Fuel),
            "service_ico" => Some(Self::Service),
            "garage_ico" => Some(Self::Garage),
            "dealer_ico" => Some(Self::Dealer),
            "recruit_ico" => Some(Self::Recruitment),
            _ => None,
        }
    }

    /// What the place is, as the game's map legend says it in the player's language ("Recruitment agency",
    /// "Resting place"; the game's own case, right for every language), for a place with no name of its
    /// own: an icon alone doesn't read as a real map's. A garage is just a garage: whether it's the player's
    /// or for sale, the save game knows, not the map.
    pub(super) fn generic_name(self, strings: &Strings) -> Option<String> {
        let key = match self {
            // The game has no word for it (its legend calls hotels resting places): ours, the same or
            // nearly so in most of its languages.
            Self::Hotel => return Some("Hotel".into()),
            Self::Fuel => "mapl_gas",
            Self::Service => "mapl_service",
            Self::Garage => "truckman_garage",
            Self::Dealer => "mapl_dealer",
            Self::Company => return None,
            Self::Parking => "mapl_parking",
            Self::Recruitment => "mapl_recruit",
            Self::WeighStation => "mapl_weighst",
            Self::Ferry => "mapl_port",
            Self::Train => "mapl_train",
            Self::Toll => "mapl_toll",
            Self::Border => "mapl_border",
        };
        strings.resolve(&format!("@@{key}@@")).map(str::to_owned)
    }

    /// The zoom it appears from: ferries, trains and border crossings (few, and long routes run through
    /// them) further out.
    pub(super) fn zoom(self) -> u8 {
        match self {
            Self::Ferry | Self::Train | Self::Border => TRANSIT_ZOOM,
            _ => PLACE_ZOOM,
        }
    }
}

/// The fuel companies (Ini in Italy, ÉCO in France, Primel and TQG in Scandinavia, Medas in Greece): the
/// game puts them on filling stations, where fuel is delivered to them, so every site of theirs is a filling
/// station of that brand rather than a depot.
pub(super) struct FuelBrands {
    /// The companies, by token.
    pub(super) companies: HashSet<u64>,
    /// Their filling stations, by prefab item: the company's name.
    pub(super) stations: HashMap<u64, String>,
}

pub(super) fn fuel_brands(
    map: &Map,
    definitions: &Definitions,
    strings: &Strings,
    prefabs: &mut Prefabs,
) -> FuelBrands {
    let mut models = HashMap::new();
    let mut stations = Vec::new();
    for item in &map.items {
        let ItemData::Prefab { model, .. } = &item.data else { continue };
        models.insert(item.uid, *model);
        let Some(prefab) = prefabs.get(*model) else { continue };
        let points = &prefab.spawn_points;
        if !points.is_empty() && points.iter().all(|point| point.kind == SpawnKind::Fuel) {
            let [x0, z0, x1, z1] = item.bounds;
            stations.push((item.uid, [(x0 + x1) / 2.0, (z0 + z1) / 2.0]));
        }
    }
    let mut sites = Vec::new();
    for item in &map.items {
        let ItemData::Company { company, prefab, node, .. } = &item.data else { continue };
        let site = match models.get(prefab).and_then(|model| prefabs.get(*model)) {
            Some(own) if own.spawn_points.iter().any(|point| point.kind == SpawnKind::Fuel) => Site::Station(*prefab),
            Some(own) if own.spawn_points.is_empty() => match map.nodes.get(node) {
                Some(node) => Site::Open([node.position[0], node.position[2]]),
                None => Site::Depot,
            },
            _ => Site::Depot,
        };
        sites.push((*company, site));
    }
    let mut brands = FuelBrands { companies: HashSet::new(), stations: HashMap::new() };
    for (company, owned) in brand_stations(&sites, &stations) {
        let Some(name) = definitions.companies.get(&company) else { continue };
        let name = strings.resolve(name).unwrap_or(name);
        brands.stations.extend(owned.into_iter().map(|station| (station, name.to_owned())));
        brands.companies.insert(company);
    }
    brands
}

/// What stands at a company's site.
#[derive(Clone, Copy)]
pub(super) enum Site {
    /// A filling station, the site's own prefab (Ini's and ÉCO's `…_company` gas plazas).
    Station(u64),
    /// A prefab with no spawn points of its own (a custom depot): what's built there are prefabs of their
    /// own around it, at this point.
    Open(Point),
    /// Anything else: a depot.
    Depot,
}

/// The fuel companies, by `sites` (company, what stands there): those whose every site is a filling station,
/// either its own prefab or, at an open site, the filling stations (`stations`: prefab item, middle) within
/// [`STATION_REACH`] of it; with those stations. A station two companies' sites reach is the nearer site's
/// (its own prefab nearest of all), or the lower company's at the same distance: never left to chance (a
/// hash table's order had a station near two sites change its name from build to build). A company left
/// with none is still a fuel company.
pub(super) fn brand_stations(sites: &[(u64, Site)], stations: &[(u64, Point)]) -> HashMap<u64, Vec<u64>> {
    // Each company's stations, each with how far from its site; `None` once a site of it isn't a station.
    let mut brands: HashMap<u64, Option<Vec<(u64, f32)>>> = HashMap::new();
    for &(company, site) in sites {
        let found: Vec<(u64, f32)> = match site {
            Site::Station(prefab) => vec![(prefab, 0.0)],
            Site::Open(at) => stations
                .iter()
                .map(|&(prefab, middle)| (prefab, (middle[0] - at[0]).hypot(middle[1] - at[1])))
                .filter(|&(_, away)| away <= STATION_REACH)
                .collect(),
            Site::Depot => Vec::new(),
        };
        let owned = brands.entry(company).or_insert_with(|| Some(Vec::new()));
        match (found.is_empty(), owned.as_mut()) {
            (false, Some(owned)) => owned.extend(found),
            _ => *owned = None,
        }
    }
    let brands: Vec<(u64, Vec<(u64, f32)>)> =
        brands.into_iter().filter_map(|(company, owned)| Some((company, owned?))).collect();
    // Each station's company: the nearest, then the lowest.
    let mut owner: HashMap<u64, (f32, u64)> = HashMap::new();
    for (company, owned) in &brands {
        for &(station, away) in owned {
            let best = owner.entry(station).or_insert((away, *company));
            if (away, *company) < *best {
                *best = (away, *company);
            }
        }
    }
    brands
        .into_iter()
        .map(|(company, owned)| {
            let mine = owned
                .into_iter()
                .filter(|(station, _)| owner.get(station).is_some_and(|&(_, best)| best == company))
                .map(|(station, _)| station)
                .collect();
            (company, mine)
        })
        .collect()
}

/// How far from an open site its filling station's pumps may stand, metres. The fuel companies' pumps stand
/// within 80 m of theirs; the next filling station along, 114 m or more.
pub(super) const STATION_REACH: f32 = 100.0;

/// The names the brands give their truck dealerships (not translated), by the dealer prefab's folder.
pub(super) const DEALER_NAMES: [(&str, &str); 7] = [
    ("daf", "DAF"),
    ("iveco", "Iveco"),
    ("man", "MAN Truck & Bus"),
    ("mb", "Mercedes-Benz Truck & Van"),
    ("renault", "Renault Trucks"),
    ("scania", "SCANIA"),
    ("volvo", "Volvo Trucks"),
];

/// A truck dealer's name, from its prefab's path (`/prefab2/truck_dealer/<brand>/…`): the brand's own name
/// for its dealerships, or for a brand not listed (a mod's), the game's name for the brand (`brand_<id>` in
/// its text, in the player's language). `None` for a dealer of no particular brand.
pub(super) fn dealer_brand(path: &str, strings: &Strings) -> Option<String> {
    let brand = path.strip_prefix("/prefab2/truck_dealer/")?.split_once('/')?.0;
    match DEALER_NAMES.iter().find(|(folder, _)| *folder == brand) {
        Some((_, name)) => Some((*name).to_owned()),
        None => strings.resolve(&format!("@@brand_{brand}@@")).map(str::to_owned),
    }
}

/// The zoom places appear from (the page shows them closer in, and keeps them from piling up), and ferry
/// ports and train terminals.
pub(super) const PLACE_ZOOM: u8 = 11;
pub(super) const TRANSIT_ZOOM: u8 = 9;

/// The places a prefab offers, each once, in the prefab's own space: at the middle of its spawn points of
/// that kind (a filling station's pumps make one icon), and a resting place (a hotel, if `hotel`) at the
/// middle of its rest triggers' corners, the area where the game offers sleep, unless it's a garage's or
/// a dealer's (their own icon says enough). In the order they first appear. (Parking spawn points don't
/// make one: farms and depots have them, for parked trucks, but nowhere to rest.)
pub(super) fn prefab_places(prefab: &Prefab, hotel: bool) -> Vec<(Place, Point)> {
    let rest = token::string_to_token(REST_TRIGGER);
    let resting = if hotel { Place::Hotel } else { Place::Parking };
    let spawned = prefab.spawn_points.iter().filter_map(|point| Some((Place::of(point.kind)?, point.position)));
    let rests = prefab.triggers.iter().filter(|trigger| Some(trigger.action) == rest).map(|t| (resting, t.position));
    let mut places: Vec<(Place, Point, f32)> = Vec::new();
    for (place, at) in spawned.chain(rests) {
        match places.iter_mut().find(|(seen, _, _)| *seen == place) {
            Some((_, sum, count)) => (sum[0], sum[1], *count) = (sum[0] + at[0], sum[1] + at[1], *count + 1.0),
            None => places.push((place, at, 1.0)),
        }
    }
    let own_icon = places.iter().any(|(place, _, _)| matches!(place, Place::Garage | Place::Dealer));
    places
        .into_iter()
        .filter(|(place, _, _)| !(own_icon && *place == Place::Parking))
        .map(|(place, sum, count)| (place, [sum[0] / count, sum[1] / count]))
        .collect()
}

/// Whether the map marks places in a prefab ([`prefab_places`]): its buildings are raised (buildings.rs).
pub fn has_places(prefab: &Prefab) -> bool {
    !prefab_places(prefab, false).is_empty()
}

/// The city a place at `at` belongs to: the city whose area it's in, or the nearest within reach (some
/// garages and depots stand just outside their city's area).
pub(super) fn city_of(at: Point, areas: &[(u64, [f32; 4])]) -> Option<u64> {
    let outside =
        |[x0, z0, x1, z1]: [f32; 4]| (x0 - at[0]).max(at[0] - x1).max(0.0).hypot((z0 - at[1]).max(at[1] - z1).max(0.0));
    areas
        .iter()
        .map(|&(city, area)| (outside(area), city))
        .filter(|&(distance, _)| distance <= CITY_REACH)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, city)| city)
}

/// How far outside its city's area a place may stand, metres.
pub(super) const CITY_REACH: f32 = 3000.0;

/// How far from a road a place with no joined junction end of its own (a ferry port's docks) may be, and a
/// city's centre, to be routed to that road, metres.
pub(super) const PLACE_ROAD_REACH: f32 = 500.0;
pub(super) const CITY_ROAD_REACH: f32 = 3000.0;
/// The farthest a place is routed to a road when none is within [PLACE_ROAD_REACH], as far as a city's: a site of
/// junctions joined to one another (Eldorado's, 2026-12-02: 500 to 650 m from a road), a farm down tracks no vehicle
/// may drive (Minas Gerais's minim dirt, never routed along): the route ends at the road nearest it, the place
/// shown beyond.
pub(super) const PLACE_FAR_REACH: f32 = CITY_ROAD_REACH;

/// Places of one kind and name this close together are one place (a filling station's pump islands, each a
/// junction of its own), metres.
pub(super) const SAME_DESTINATION: f32 = 150.0;

/// The destinations with each place once: of those of one kind and name within [`SAME_DESTINATION`], the
/// first.
pub(super) fn one_each(destinations: Vec<Destination>) -> Vec<Destination> {
    let cell = |at: Point| ((at[0] / SAME_DESTINATION).floor() as i32, (at[1] / SAME_DESTINATION).floor() as i32);
    let mut kept: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    let mut each = Vec::new();
    for destination in destinations {
        let (x, z) = cell(destination.at);
        let seen = (x - 1..=x + 1).flat_map(|x| (z - 1..=z + 1).map(move |z| (x, z))).any(|near| {
            kept.get(&near).is_some_and(|indices| {
                indices.iter().any(|&i: &usize| {
                    let other: &Destination = &each[i];
                    other.kind == destination.kind
                        && other.name == destination.name
                        && distance(other.at, destination.at) <= SAME_DESTINATION
                })
            })
        });
        if !seen {
            kept.entry((x, z)).or_default().push(each.len());
            each.push(destination);
        }
    }
    each
}

/// Of `ends` (node, where), the node nearest `at`.
pub(super) fn nearest_end(ends: &[(u64, Point)], at: Point) -> Option<u64> {
    ends.iter().min_by(|a, b| distance(a.1, at).total_cmp(&distance(b.1, at))).map(|&(node, _)| node)
}

/// Nodes by where they are, in square cells, to find the one nearest a point.
#[derive(Default)]
pub(super) struct NodeGrid {
    pub(super) cells: HashMap<(i32, i32), Vec<(u64, Point)>>,
}

/// A [`NodeGrid`] cell's size, metres.
pub(super) const NODE_CELL: f32 = 500.0;

impl NodeGrid {
    pub(super) fn cell(at: Point) -> (i32, i32) {
        ((at[0] / NODE_CELL).floor() as i32, (at[1] / NODE_CELL).floor() as i32)
    }

    pub(super) fn add(&mut self, node: u64, at: Point) {
        self.cells.entry(Self::cell(at)).or_default().push((node, at));
    }

    /// The node nearest `at`, within `reach` metres.
    pub(super) fn nearest(&self, at: Point, reach: f32) -> Option<u64> {
        let (x, z) = Self::cell(at);
        let cells = (reach / NODE_CELL).ceil() as i32;
        (x - cells..=x + cells)
            .flat_map(|x| (z - cells..=z + cells).map(move |z| (x, z)))
            .filter_map(|cell| self.cells.get(&cell))
            .flatten()
            .map(|&(node, there)| (node, distance(at, there)))
            .filter(|&(_, d)| d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(node, _)| node)
    }

    /// [`Self::nearest`], with how far it is.
    pub(super) fn nearest_at(&self, at: Point, reach: f32) -> Option<(u64, f32)> {
        let (x, z) = Self::cell(at);
        let cells = (reach / NODE_CELL).ceil() as i32;
        (x - cells..=x + cells)
            .flat_map(|x| (z - cells..=z + cells).map(move |z| (x, z)))
            .filter_map(|cell| self.cells.get(&cell))
            .flatten()
            .map(|&(node, there)| (node, distance(at, there)))
            .filter(|&(_, d)| d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }
}

/// The nearest end within `reach` of either grid: a road's or a track's, whichever is nearer.
pub(super) fn nearest_of(roads: &NodeGrid, tracks: &NodeGrid, at: Point, reach: f32) -> Option<u64> {
    match (roads.nearest_at(at, reach), tracks.nearest_at(at, reach)) {
        (Some(road), Some(track)) => Some(if track.1 < road.1 { track.0 } else { road.0 }),
        (road, track) => road.or(track).map(|(node, _)| node),
    }
}

/// How near two marks of one kind of place may be and be the same place, metres.
pub(super) const SAME_PLACE: f32 = 200.0;

/// The trigger action where the game offers the player rest.
pub(super) const REST_TRIGGER: &str = "hud_parking";

/// The rest areas made of roads and models, marked only by their rest triggers (`triggers`, each one's
/// middle; owner 2026-10-21: the game's map shows the two on either side of the motorway north-west of
/// Nürnberg, ours showed none): one each, but for a trigger a rest area's prefab (`prefab_places`) or
/// another trigger beside it marks already.
pub(super) fn lone_rests(triggers: &[Point], prefab_places: &[(Place, Point)]) -> Vec<Point> {
    let resting = |place: Place| matches!(place, Place::Parking | Place::Hotel);
    let mut rests: Vec<Point> = Vec::new();
    for &at in triggers {
        let known = prefab_places.iter().any(|&(place, there)| resting(place) && distance(at, there) < REST_BESIDE)
            || rests.iter().any(|&there| distance(at, there) < SAME_REST);
        if !known {
            rests.push(at);
        }
    }
    rests
}

/// How near a rest trigger on the map by itself may be to a rest area's prefab and be part of it, metres
/// (the rest area across a motorway, about 100 m off, is another one).
pub(super) const REST_BESIDE: f32 = 80.0;
/// How near two rest triggers on the map by themselves may be and be one rest area, metres (the rest
/// areas on either side of a motorway stay two, as the game's map shows them).
pub(super) const SAME_REST: f32 = 50.0;

/// Whether a prefab is a hotel, by its descriptor's folder or name (`/prefab/hotel/…`, `…/hotel_c_sc.ppd`).
pub(super) fn is_hotel(path: &str) -> bool {
    path.split('/').any(|part| part == "hotel" || part.starts_with("hotel_"))
}

pub(super) fn place_feature(at: Point, place: Place, name: Option<String>) -> Feature {
    let mut props = vec![("kind", Value::Str(place.name().into()))];
    props.extend(name.map(|name| ("name", Value::Str(name))));
    Feature {
        layer: "place",
        minzoom: place.zoom(),
        maxzoom: u8::MAX,
        props,
        geometry: Geometry::Point(to_mercator(at)),
    }
}

/// The zoom road number signs appear from (the page shows them a step closer in).
pub(super) const SIGN_ZOOM: u8 = 9;

pub(super) fn sign_feature(at: Point, sign: String) -> Feature {
    let props = vec![("sign", Value::Str(sign))];
    Feature { layer: "sign", minzoom: SIGN_ZOOM, maxzoom: u8::MAX, props, geometry: Geometry::Point(to_mercator(at)) }
}
