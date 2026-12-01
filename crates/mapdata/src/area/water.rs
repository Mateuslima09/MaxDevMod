//! Painted water and the land over it: which of the game's painted water shows, and the ground (land or
//! water) of terrain strips and bezier patches.

use super::*;

/// A point with its height: x, height (the game's y), z.
pub(super) type Vertex = [f32; 3];

/// One piece of painted water (a terrain side's, a bezier patch's), as the game paints it: its quads with
/// their heights, and its shapes, each an outline and its holes (a river bank down a whole strip is one
/// shape, not one per column of quads).
pub(super) struct WaterPiece {
    pub(super) quads: Vec<[Vertex; 4]>,
    pub(super) shapes: Vec<Vec<Vec<Point>>>,
}

/// The painted water, and the land read over it.
///
/// The game lays water flat at the water's height and lets it run on under the land around (the sea along
/// a coast in a strip a kilometre wide, under the hills behind it; a river under its banks), and draws the
/// land, higher, over it: the water shows only where nothing higher lies over it. A fifth of the painted
/// water lies under land (a town by Vlorë, a junction by Taranto, on the sea). So each piece shows only
/// where no ground (terrain strips, roads' terrain, bezier patches, roads, junctions round their roads) lies
/// more than [`LAND_OVER_WATER`] above it.
pub(super) struct Water {
    pub(super) pieces: Vec<WaterPiece>,
    /// Each piece's lowest water.
    pub(super) lowest: Vec<f32>,
    /// The pieces by the cells ([`WATER_CELL`]) their quads reach.
    pub(super) cells: HashMap<(i32, i32), Vec<u32>>,
    /// The land quads over each piece, rising above its lowest water somewhere (handed over with it to be
    /// drawn).
    pub(super) covers: Vec<Vec<[Vertex; 4]>>,
    /// Pieces handed over to be drawn ([`Self::finish`]).
    pub(super) sent: Vec<bool>,
    /// What draws the pieces handed over, beside the items' drawing (`None` once it's ended).
    pub(super) painter: Option<Painter>,
    /// Whether any land was kept over each piece.
    pub(super) covered: Vec<bool>,
    /// Land came for a piece already drawn.
    pub(super) late: bool,
    /// The painted water's whole area, m².
    pub(super) area: f32,
}

/// The cells painted water is looked up in, metres.
pub(super) const WATER_CELL: f32 = 64.0;

/// A piece of painted water to draw (its index, the piece, the land over it), and one drawn (its index and its
/// shapes as they show).
pub(super) type PaintJob = (usize, WaterPiece, Vec<[Vertex; 4]>);
pub(super) type Painted = (usize, Vec<Vec<Vec<Point>>>);

/// Draws pieces of painted water on threads of its own ([`shown_water`]), each piece handed over whole, while
/// the map's items are drawn; their shapes collected at the end, by piece.
pub(super) struct Painter {
    pub(super) jobs: Option<std::sync::mpsc::Sender<PaintJob>>,
    /// (In a mutex: the water is read from many threads while the items are worked out.)
    pub(super) painted: std::sync::Mutex<std::sync::mpsc::Receiver<Painted>>,
    pub(super) workers: Vec<std::thread::JoinHandle<()>>,
}

impl Painter {
    /// A painter whose pieces give up drawing once `stop` is set (their shapes then empty: the map is given
    /// up too).
    pub(super) fn new(stop: std::sync::Arc<std::sync::atomic::AtomicBool>) -> Self {
        let (jobs, waiting) = std::sync::mpsc::channel::<PaintJob>();
        let (done, painted) = std::sync::mpsc::channel::<Painted>();
        let waiting = std::sync::Arc::new(std::sync::Mutex::new(waiting));
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        let workers = (0..threads)
            .map(|_| {
                let (waiting, done, stop) = (waiting.clone(), done.clone(), stop.clone());
                std::thread::spawn(move || {
                    loop {
                        let job = waiting.lock().unwrap_or_else(|e| e.into_inner()).recv();
                        let Ok((index, piece, covers)) = job else { break };
                        if done.send((index, shown_water(&piece, &covers, &stop))).is_err() {
                            break;
                        }
                    }
                })
            })
            .collect();
        Self { jobs: Some(jobs), painted: std::sync::Mutex::new(painted), workers }
    }

    pub(super) fn paint(&self, index: usize, piece: WaterPiece, covers: Vec<[Vertex; 4]>) {
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send((index, piece, covers));
        }
    }

    /// Every piece's shapes (of `pieces`, by index), once all handed over are drawn; `progress` told the share
    /// drawn as they come.
    pub(super) fn end(mut self, pieces: usize, progress: &mut dyn FnMut(f32)) -> Vec<Vec<Vec<Vec<Point>>>> {
        drop(self.jobs.take());
        let mut done = vec![Vec::new(); pieces];
        let mut count = 0;
        let painted = self.painted.into_inner().unwrap_or_else(|e| e.into_inner());
        for (index, shapes) in painted.iter() {
            done[index] = shapes;
            count += 1;
            if count % 64 == 0 {
                progress(count as f32 / pieces.max(1) as f32);
            }
            if count == pieces {
                break;
            }
        }
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
        done
    }
}

impl Water {
    pub(super) fn new(pieces: Vec<WaterPiece>) -> Self {
        let mut cells: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for (index, piece) in pieces.iter().enumerate() {
            let mut reached: Vec<(i32, i32)> = piece.quads.iter().flat_map(|quad| cells_of(quad, WATER_CELL)).collect();
            reached.sort_unstable();
            reached.dedup();
            for cell in reached {
                cells.entry(cell).or_default().push(index as u32);
            }
        }
        let lowest =
            pieces.iter().map(|piece| piece.quads.iter().flatten().map(|v| v[1]).fold(f32::MAX, f32::min)).collect();
        let covers = vec![Vec::new(); pieces.len()];
        let area = pieces.iter().flat_map(|piece| &piece.shapes).map(|shape| shape_area(shape)).sum();
        let (sent, covered) = (vec![false; pieces.len()], vec![false; pieces.len()]);
        let painter = Some(Painter::new(std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false))));
        Self { pieces, lowest, cells, covers, sent, painter, covered, late: false, area }
    }

    /// [`Self::new`], its pieces given up once `stop` is set.
    pub(super) fn stopping(pieces: Vec<WaterPiece>, stop: std::sync::Arc<std::sync::atomic::AtomicBool>) -> Self {
        let mut water = Self::new(pieces);
        water.painter = Some(Painter::new(stop));
        water
    }

    /// A land quad read: kept for each piece of water it may lie over, higher than its water.
    pub(super) fn land(&mut self, quad: &[Vertex; 4]) {
        for piece in self.under(quad) {
            self.keep(piece, quad);
        }
    }

    /// A land quad kept over a piece; one coming for a piece already drawn noticed.
    pub(super) fn keep(&mut self, piece: u32, quad: &[Vertex; 4]) {
        let piece = piece as usize;
        if self.sent[piece] {
            self.late = true;
            return;
        }
        self.covers[piece].push(*quad);
        self.covered[piece] = true;
    }

    /// The pieces of water a land quad may lie over, higher than their water ([`Self::land`] without keeping
    /// it: found without changing anything, so many at once, and kept after with [`Self::cover`]).
    pub(super) fn under(&self, quad: &[Vertex; 4]) -> Vec<u32> {
        let top = quad.iter().map(|v| v[1]).fold(f32::MIN, f32::max);
        let mut under: Vec<u32> = cells_of(quad, WATER_CELL)
            .filter_map(|cell| self.cells.get(&cell))
            .flatten()
            .copied()
            .filter(|&piece| top > self.lowest[piece as usize] + LAND_OVER_WATER)
            .collect();
        under.sort_unstable();
        under.dedup();
        under
    }

    /// Every piece of water within a quad's cells, however high: what land there could lie over.
    pub(super) fn near(&self, quad: &[Vertex; 4]) -> Vec<u32> {
        let mut near: Vec<u32> =
            cells_of(quad, WATER_CELL).filter_map(|cell| self.cells.get(&cell)).flatten().copied().collect();
        near.sort_unstable();
        near.dedup();
        near
    }

    /// Land quads kept over the pieces of water found under them ([`Self::under`]), in their order.
    pub(super) fn cover(&mut self, covered: &[(u32, [Vertex; 4])]) {
        for (piece, quad) in covered {
            self.keep(*piece, quad);
        }
    }

    /// Land quads ([`Self::under`] each), as [`Self::cover`] keeps them.
    pub(super) fn covering(&self, quads: &[[Vertex; 4]]) -> Vec<(u32, [Vertex; 4])> {
        quads.iter().flat_map(|quad| self.under(quad).into_iter().map(move |piece| (piece, *quad))).collect()
    }

    /// A junction's ground read, as the points round its roads (`points`, with their heights): the ground
    /// within them (their convex hull) over the water as land.
    pub(super) fn ground(&mut self, points: &[Vertex]) {
        let hull = convex_hull(points);
        for i in 1..hull.len().saturating_sub(1) {
            self.land(&[hull[0], hull[i], hull[i + 1], hull[i + 1]]);
        }
    }

    /// Every piece's shapes as they show (each an outline and its holes), in the pieces' order (so the
    /// export is reproducible): those not handed over yet handed over now, `progress` told the share of all
    /// the pieces drawn, 0 to 1, as they come.
    pub(super) fn shown(&mut self, progress: &mut dyn FnMut(f32)) -> Vec<Vec<Vec<Point>>> {
        let left: Vec<usize> = (0..self.pieces.len()).filter(|&piece| !self.sent[piece]).collect();
        self.finish(&left);
        let mut done = self.painter.take().map(|painter| painter.end(self.pieces.len(), progress)).unwrap_or_default();
        done.iter_mut().flat_map(std::mem::take).collect()
    }

    /// Hands these pieces over to be drawn (all their land read), their water and land with them.
    pub(super) fn finish(&mut self, pieces: &[usize]) {
        for &index in pieces {
            self.sent[index] = true;
            let piece =
                std::mem::replace(&mut self.pieces[index], WaterPiece { quads: Vec::new(), shapes: Vec::new() });
            if let Some(painter) = &self.painter {
                painter.paint(index, piece, std::mem::take(&mut self.covers[index]));
            }
        }
    }

    /// How many pieces land lies over.
    pub(super) fn cut(&self) -> usize {
        self.covered.iter().filter(|&&covered| covered).count()
    }
}

/// Whether a terrain side has any land (quads not painted water).
pub(super) fn has_land(definitions: &Definitions, side: &TerrainSide) -> bool {
    let grid = &side.grid;
    (0..grid.cols).any(|col| {
        (0..grid.rows).any(|row| !grid.material_at(row, col).is_some_and(|m| definitions.water_materials.contains(&m)))
    })
}

/// The points on either edge of a road (`line`, `width` wide) beside each of its points, each as high as
/// the road there.
pub(super) fn road_edges<'a>(line: &'a [Point], heights: &'a [f32], width: f32) -> impl Iterator<Item = Vertex> + 'a {
    let half = width / 2.0;
    (0..line.len().min(heights.len())).flat_map(move |i| {
        let way = direction(line[i.saturating_sub(1)], line[(i + 1).min(line.len() - 1)]).unwrap_or([1.0, 0.0]);
        let (p, height) = (line[i], heights[i]);
        [[p[0] - way[1] * half, height, p[1] + way[0] * half], [p[0] + way[1] * half, height, p[1] - way[0] * half]]
    })
}

/// The convex hull of `points` on the ground (each keeping its height), in order round it (Andrew's
/// monotone chain).
pub(super) fn convex_hull(points: &[Vertex]) -> Vec<Vertex> {
    let mut points = points.to_vec();
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[2].total_cmp(&b[2])));
    points.dedup_by(|a, b| a[0] == b[0] && a[2] == b[2]);
    if points.len() < 3 {
        return points;
    }
    let turn = |o: &Vertex, a: &Vertex, b: &Vertex| (a[0] - o[0]) * (b[2] - o[2]) - (a[2] - o[2]) * (b[0] - o[0]);
    let mut hull: Vec<Vertex> = Vec::with_capacity(points.len() * 2);
    for pass in 0..2 {
        let start = hull.len();
        let ordered: Box<dyn Iterator<Item = &Vertex>> =
            if pass == 0 { Box::new(points.iter()) } else { Box::new(points.iter().rev()) };
        for p in ordered {
            while hull.len() >= start + 2 && turn(&hull[hull.len() - 2], &hull[hull.len() - 1], p) <= 0.0 {
                hull.pop();
            }
            hull.push(*p);
        }
        hull.pop();
    }
    hull
}

/// The cells of `size` metres a quad's box reaches.
pub(super) fn cells_of(quad: &[Vertex; 4], size: f32) -> impl Iterator<Item = (i32, i32)> {
    let (x0, x1) = quad.iter().fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v[0]), hi.max(v[0])));
    let (z0, z1) = quad.iter().fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v[2]), hi.max(v[2])));
    let cell = move |v: f32| (v / size).floor() as i32;
    (cell(x0)..=cell(x1)).flat_map(move |x| (cell(z0)..=cell(z1)).map(move |z| (x, z)))
}

/// A shape's area (its outline's, less its holes'), m².
pub(super) fn shape_area(shape: &[Vec<Point>]) -> f32 {
    let mut rings = shape.iter().map(|ring| sea::signed_area(ring).abs() / 2.0);
    let outline = rings.next().unwrap_or(0.0);
    outline - rings.sum::<f32>()
}

/// How much higher than painted water land must lie to hide it, metres: a beach or a river bank meeting the
/// water at its height leaves it showing up to where it rises out of it.
pub(super) const LAND_OVER_WATER: f32 = 0.25;
/// How finely painted water is looked at where land lies over it, metres. (Its own edges stay where they
/// are: see [`shown_water`].)
pub(super) const WATER_SAMPLE: f32 = 2.0;
/// The cells a piece's triangles and edges are looked up in, metres.
pub(super) const WATER_LOOKUP: f32 = 16.0;
/// The share of a piece of painted water below which a part of it the land closes in all round is a crumb
/// of hidden water showing through, not water ([`shown_water`]).
pub(super) const WATER_CRUMB: f32 = 0.05;
/// Points dropped from the traced shapes where they add less than this, metres.
pub(super) const WATER_TOLERANCE: f32 = 0.2;

/// A piece of painted water's shapes where it shows, with `covers` (the land quads over it) lying over it.
/// None: its shapes as they are. Otherwise traced over a lattice of [`WATER_SAMPLE`]: at each point, how far
/// inside its shapes it lies (so its own edges come out where they are, straight on, meeting the next
/// piece's), and how far its water lies above the land there (so it ends where the land rises out of it):
/// the less of the two, traced where it's 0.
///
/// Given up (nothing) once `stop` is set: a piece's lattice and lookups grow with it, and a build stopped for
/// its memory mustn't go on growing here.
pub(super) fn shown_water(
    piece: &WaterPiece,
    covers: &[[Vertex; 4]],
    stop: &std::sync::atomic::AtomicBool,
) -> Vec<Vec<Vec<Point>>> {
    let stopped = || stop.load(std::sync::atomic::Ordering::Relaxed);
    if covers.is_empty() {
        return piece.shapes.clone();
    }
    let reach = 2.0 * WATER_SAMPLE;
    let cell = |x: f32, z: f32| ((x / WATER_LOOKUP).floor() as i32, (z / WATER_LOOKUP).floor() as i32);
    // Quads as triangles, by the cells their boxes reach.
    let triangles = |quads: &[[Vertex; 4]]| {
        let triangles: Vec<[Vertex; 3]> = quads.iter().flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]).collect();
        let mut cells: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for (index, triangle) in triangles.iter().enumerate() {
            if index % 1024 == 0 && stopped() {
                break;
            }
            let quad = [triangle[0], triangle[1], triangle[2], triangle[2]];
            for key in cells_of(&quad, WATER_LOOKUP) {
                cells.entry(key).or_default().push(index as u32);
            }
        }
        (triangles, cells)
    };
    let (water_triangles, water_cells) = triangles(&piece.quads);
    let (land, land_cells) = triangles(covers);
    // The shapes' edges, by the cells within `reach` of them.
    let edges: Vec<(Point, Point)> = piece
        .shapes
        .iter()
        .flatten()
        .flat_map(|ring| (0..ring.len()).map(|i| (ring[i], ring[(i + 1) % ring.len()])))
        .collect();
    let mut edge_cells: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
    for (index, &(a, b)) in edges.iter().enumerate() {
        let (x0, x1) = (a[0].min(b[0]) - reach, a[0].max(b[0]) + reach);
        let (z0, z1) = (a[1].min(b[1]) - reach, a[1].max(b[1]) + reach);
        let ((cx0, cz0), (cx1, cz1)) = (cell(x0, z0), cell(x1, z1));
        for x in cx0..=cx1 {
            for z in cz0..=cz1 {
                edge_cells.entry((x, z)).or_default().push(index as u32);
            }
        }
    }
    let heights_at = |triangles: &[[Vertex; 3]], cells: &HashMap<(i32, i32), Vec<u32>>, p: Point| {
        cells
            .get(&cell(p[0], p[1]))
            .into_iter()
            .flatten()
            .filter_map(|&index| height_in(&triangles[index as usize], p))
            .collect::<Vec<f32>>()
    };
    // The lattice over the piece and `reach` round it, with a ring of outside round that, so every outline
    // closes.
    let (x0, x1) = piece.quads.iter().flatten().fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v[0]), hi.max(v[0])));
    let (z0, z1) = piece.quads.iter().flatten().fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v[2]), hi.max(v[2])));
    let origin = [x0 - reach, z0 - reach];
    let (nx, nz) = (
        ((x1 - x0 + 2.0 * reach) / WATER_SAMPLE).ceil() as usize + 1,
        ((z1 - z0 + 2.0 * reach) / WATER_SAMPLE).ceil() as usize + 1,
    );
    let (w, h) = (nx + 2, nz + 2);
    let mut field = vec![-reach; w * h];
    // Where it shows next to its own edge (where it goes on into the water beyond it).
    let mut at_edge = vec![false; w * h];
    for j in 0..nz {
        if stopped() {
            return Vec::new();
        }
        for i in 0..nx {
            let p = [origin[0] + i as f32 * WATER_SAMPLE, origin[1] + j as f32 * WATER_SAMPLE];
            let water_height = heights_at(&water_triangles, &water_cells, p).into_iter().reduce(f32::max);
            let (near, edge) = edge_cells
                .get(&cell(p[0], p[1]))
                .into_iter()
                .flatten()
                .map(|&index| (distance_to_segment(p, edges[index as usize].0, edges[index as usize].1), index))
                .fold((reach, None), |best, (gap, index)| if gap < best.0 { (gap, Some(index)) } else { best });
            let inside = if water_height.is_some() { near } else { -near };
            let above_land = match water_height {
                None => reach,
                Some(water) => heights_at(&land, &land_cells, p)
                    .into_iter()
                    .reduce(f32::max)
                    .map_or(reach, |land| (water + LAND_OVER_WATER - land).clamp(-reach, reach)),
            };
            field[(j + 1) * w + i + 1] = inside.min(above_land);
            // Next to its edge, and the ground just past it open too (no land over the water there): its
            // edge isn't under the land itself.
            let open_past = |edge: u32, water: f32| {
                let (a, b) = edges[edge as usize];
                let Some(way) = direction(a, b) else { return false };
                let t = (((p[0] - a[0]) * (b[0] - a[0]) + (p[1] - a[1]) * (b[1] - a[1]))
                    / ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)))
                .clamp(0.0, 1.0);
                let on = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                // Past it: whichever side its own water isn't.
                [1.0, -1.0].into_iter().any(|side: f32| {
                    let past = [on[0] - way[1] * side * WATER_SAMPLE, on[1] + way[0] * side * WATER_SAMPLE];
                    heights_at(&water_triangles, &water_cells, past).is_empty()
                        && heights_at(&land, &land_cells, past).into_iter().all(|land| land <= water + LAND_OVER_WATER)
                })
            };
            at_edge[(j + 1) * w + i + 1] = match (water_height, edge) {
                (Some(water), Some(edge)) => near < reach && above_land > 0.0 && open_past(edge, water),
                _ => false,
            };
        }
    }
    // Crumbs of it the land closes in all round (never reaching its own edge where the ground past it is
    // open), a sliver of the whole, are left out: the water the game hides showing through where its models
    // stand on the ground (a town's blocks of buildings, a junction's middle), which the map's data doesn't
    // have. Where it shows on to its edge (a harbour, the coast) it's the water beyond, showing; and a lake
    // its banks close in all round is most of its own water.
    let whole: f32 = piece.shapes.iter().map(|shape| shape_area(shape)).sum();
    let crumb = (whole * WATER_CRUMB / (WATER_SAMPLE * WATER_SAMPLE)) as usize;
    let mut seen = vec![false; w * h];
    for start in 0..w * h {
        if field[start] <= 0.0 || seen[start] {
            continue;
        }
        let mut pocket = vec![start];
        seen[start] = true;
        let mut next = 0;
        while let Some(&at) = pocket.get(next) {
            next += 1;
            let (x, y) = (at % w, at / w);
            for neighbour in [
                (x > 0).then(|| at - 1),
                (x + 1 < w).then(|| at + 1),
                (y > 0).then(|| at - w),
                (y + 1 < h).then(|| at + w),
            ]
            .into_iter()
            .flatten()
            {
                if field[neighbour] > 0.0 && !seen[neighbour] {
                    seen[neighbour] = true;
                    pocket.push(neighbour);
                }
            }
        }
        if pocket.len() < crumb && !pocket.iter().any(|&at| at_edge[at]) {
            for at in pocket {
                field[at] = -reach;
            }
        }
    }
    let rings: Vec<Vec<Point>> = sea::trace(&field, w, h, 0.0)
        .into_iter()
        .map(|ring| {
            let ring: Vec<Point> = ring
                .iter()
                .map(|p| [origin[0] + (p[0] - 1.0) * WATER_SAMPLE, origin[1] + (p[1] - 1.0) * WATER_SAMPLE])
                .collect();
            sea::simplify_ring(&ring, WATER_TOLERANCE)
        })
        .filter(|ring| ring.len() >= 3)
        .collect();
    sea::group_holes(rings)
        .into_iter()
        .map(|shape| std::iter::once(shape.outline).chain(shape.holes).collect())
        .collect()
}

/// How high `triangle` is at `p`, if `p` lies on it (its edges included).
pub(super) fn height_in(triangle: &[Vertex; 3], p: Point) -> Option<f32> {
    let [a, b, c] = *triangle;
    let det = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2]);
    if det.abs() < 1e-9 {
        return None;
    }
    let u = ((b[2] - c[2]) * (p[0] - c[0]) + (c[0] - b[0]) * (p[1] - c[2])) / det;
    let v = ((c[2] - a[2]) * (p[0] - c[0]) + (a[0] - c[0]) * (p[1] - c[2])) / det;
    let t = 1.0 - u - v;
    const EDGE: f32 = -1e-5;
    (u >= EDGE && v >= EDGE && t >= EDGE).then(|| u * a[1] + v * b[1] + t * c[1])
}

/// The painted water within `bounds`: every terrain side's (terrain strips', roads' terrain's) and bezier
/// patch's, read before the land so the land over it can be kept as it's read.
pub(super) fn painted_water(map: &Map, definitions: &Definitions, bounds: &Bounds) -> Vec<WaterPiece> {
    let has_water = |grid: &QuadGrid| {
        (0..grid.cols).any(|col| {
            (0..grid.rows)
                .any(|row| grid.material_at(row, col).is_some_and(|m| definitions.water_materials.contains(&m)))
        })
    };
    let mut pieces = Vec::new();
    for item in map.items.iter().filter(|item| bounds.overlaps(&item.bounds)) {
        match &item.data {
            ItemData::Terrain { start_node, end_node, right, left, relief } => {
                let (Some(start), Some(end)) = (map.nodes.get(start_node), map.nodes.get(end_node)) else { continue };
                for (side, relief, sign) in [(right, &relief[0], 1.0), (left, &relief[1], -1.0)] {
                    if has_water(&side.grid) {
                        pieces.extend(strip_ground(definitions, start, end, 0.0, side, relief, sign).water);
                    }
                }
            }
            ItemData::BezierPatch { node, control_points, grid } => {
                let Some(node) = map.nodes.get(node) else { continue };
                if has_water(grid) {
                    pieces.extend(patch_ground(definitions, node, control_points, grid).water);
                }
            }
            ItemData::Road { look, start_node, end_node, relief, .. } => {
                let (Some(start), Some(end)) = (map.nodes.get(start_node), map.nodes.get(end_node)) else { continue };
                let Some(terrain) = map.road_terrain.get(&item.uid) else { continue };
                let width = definitions.road_looks.get(look).map_or(8.0, |look| look.width() + look.offset);
                for (side, relief, sign) in [(&terrain.right, &relief[0], 1.0), (&terrain.left, &relief[1], -1.0)] {
                    if has_water(&side.grid) {
                        pieces.extend(strip_ground(definitions, start, end, width / 2.0, side, relief, sign).water);
                    }
                }
            }
            _ => {}
        }
    }
    pieces
}

/// What a terrain quad is: painted with water, or land. (Its height is no test for water: the sea is flat
/// at height 0, but polders and some inland ground lie below that too.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ground {
    Water,
    Land,
}

/// The quads of one side of a terrain strip (a terrain item, or a road's terrain), by what they are,
/// merged across each column. `inner` is where the side starts, metres from the curve; `sign` is 1 for
/// the right of travel, -1 for the left.
pub(super) fn strip_ground(
    definitions: &Definitions,
    start: &Node,
    end: &Node,
    inner: f32,
    side: &TerrainSide,
    relief: &Relief,
    sign: f32,
) -> TerrainGround {
    let grid = &side.grid;
    if grid.rows == 0 || grid.cols == 0 {
        return TerrainGround { land_runs: Vec::new(), land: Vec::new(), water: None };
    }
    let frames = geometry::curve_frames(start, end, grid.cols.into());
    let profile = definitions.terrain_profiles.get(&relief.profile);
    let ground = terrain::side_ground(&frames, inner, sign, side, relief, profile, start.position);
    let kind = |row: u16, col: u16| {
        if grid.material_at(row, col).is_some_and(|m| definitions.water_materials.contains(&m)) {
            Ground::Water
        } else {
            Ground::Land
        }
    };
    // The land in runs down each column: out along one column line, back along the next, through every row
    // edge between.
    let land_runs = grid
        .runs(|row, col| kind(row, col) == Ground::Land)
        .into_iter()
        .map(|(col, first, last)| {
            let near = (first..=last + 1).map(|row| ground.vertex(col, row));
            let far = (first..=last + 1).rev().map(|row| ground.vertex(col + 1, row));
            near.chain(far).map(|v| [v[0], v[2]]).collect()
        })
        .collect();
    let quad = |row: u16, col: u16| {
        [
            ground.vertex(col, row),
            ground.vertex(col + 1, row),
            ground.vertex(col + 1, row + 1),
            ground.vertex(col, row + 1),
        ]
    };
    let of_kind = |wanted: Ground| -> Vec<[Vertex; 4]> {
        (0..grid.cols)
            .flat_map(|col| (0..grid.rows).map(move |row| (row, col)))
            .filter(|&(row, col)| kind(row, col) == wanted)
            .map(|(row, col)| quad(row, col))
            .collect()
    };
    let water_quads = of_kind(Ground::Water);
    let water = (!water_quads.is_empty()).then(|| WaterPiece {
        quads: water_quads,
        shapes: water_shapes(
            grid,
            |row, col| kind(row, col) == Ground::Water,
            |col, row| {
                let v = ground.vertex(col, row);
                [v[0], v[2]]
            },
        ),
    });
    TerrainGround { land_runs, land: of_kind(Ground::Land), water }
}

/// The quads of a bezier patch, by what they are. Rows run along the patch's x, columns along its z.
pub(super) fn patch_ground(
    definitions: &Definitions,
    node: &Node,
    control_points: &[[[f32; 3]; 4]; 4],
    grid: &QuadGrid,
) -> TerrainGround {
    // Its points in the world, as high as its own (the patch turned only about the up axis).
    let at = |row: u16, col: u16| -> Vertex {
        let (u, v) = (row as f32 / grid.rows as f32, col as f32 / grid.cols as f32);
        let p = geometry::bezier_patch_point(control_points, u, v);
        let [x, z] = geometry::from_node_frame(node, [p[0], p[2]]);
        [x, node.position[1] + p[1], z]
    };
    let is_water = |row, col| grid.material_at(row, col).is_some_and(|m| definitions.water_materials.contains(&m));
    let (mut land_runs, mut land, mut water_quads) = (Vec::new(), Vec::new(), Vec::new());
    for col in 0..grid.cols {
        for row in 0..grid.rows {
            let quad = [at(row, col), at(row + 1, col), at(row + 1, col + 1), at(row, col + 1)];
            if is_water(row, col) {
                water_quads.push(quad);
            } else {
                land_runs.push(quad.iter().map(|v| [v[0], v[2]]).collect());
                land.push(quad);
            }
        }
    }
    let water = (!water_quads.is_empty()).then(|| WaterPiece {
        quads: water_quads,
        shapes: water_shapes(grid, is_water, |col, row| {
            let v = at(row, col);
            [v[0], v[2]]
        }),
    });
    TerrainGround { land_runs, land, water }
}

/// A line `width` metres wide, as one quad per segment.
pub(super) fn thick_line(line: &[Point], width: f32) -> Vec<Vec<Point>> {
    let half = width / 2.0;
    line.windows(2)
        .filter_map(|pair| {
            let [a, b] = [pair[0], pair[1]];
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let length = (dx * dx + dz * dz).sqrt();
            if length < 1e-3 {
                return None;
            }
            let (nx, nz) = (-dz / length * half, dx / length * half);
            Some(vec![[a[0] + nx, a[1] + nz], [b[0] + nx, b[1] + nz], [b[0] - nx, b[1] - nz], [a[0] - nx, a[1] - nz]])
        })
        .collect()
}
