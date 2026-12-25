//! Life on the streets as pure logic (ADR 0018: the simulation stays apart from drawing): a graph of the city's
//! roads, and vehicles and people that move along it. Vehicles keep to the left lane (Nepal drives on the left),
//! keep their distance and stop for the player; people walk the dusty shoulders, stand in groups and cross.
//! Everything random is seeded (AGENTS.md rule 7). Drawn by `engine/game/src/traffic.rs`.
//!
//! Points are (x, z) in metres, x east, z south; headings are radians, 0 facing north (-z), growing to the left.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use crate::collide::Walls;
use crate::seed::hash;

pub type P = [f32; 2];

/// Vehicles standing empty where someone left them, if any: where, and of what size.
pub type Parked = [Option<(P, Class)>; 2];

fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1]]
}
fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}
fn mul(a: P, k: f32) -> P {
    [a[0] * k, a[1] * k]
}
fn dot(a: P, b: P) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}
fn dist(a: P, b: P) -> f32 {
    sub(a, b)[0].hypot(sub(a, b)[1])
}
fn lerp(a: P, b: P, t: f32) -> P {
    add(a, mul(sub(b, a), t))
}
fn unit(a: P) -> P {
    let l = a[0].hypot(a[1]);
    if l > 1e-6 { mul(a, 1.0 / l) } else { [0.0, -1.0] }
}
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 90° to the left of direction `d`, seen from above.
pub fn left(d: P) -> P {
    [d[1], -d[0]]
}

/// The heading of direction `d`.
pub fn heading(d: P) -> f32 {
    (-d[0]).atan2(-d[1])
}

/// The direction of heading `h`.
pub fn facing(h: f32) -> P {
    [-h.sin(), -h.cos()]
}

/// Half the asphalt's width by road kind (1 main, 2 secondary, 3 local); city.rs lays the asphalt by it, and
/// a 2.5 m dusty shoulder runs beyond it on both sides.
pub fn half_width(kind: u8) -> f32 {
    match kind {
        1 => 3.7, // two lanes, as Lakeside Road has them
        2 => 3.5,
        _ => 2.5,
    }
}

/// Cruising speed by road kind, m/s: about 40 km/h on main roads, 30 on secondary ones, 20 in the lanes.
fn road_speed(kind: u8) -> f32 {
    match kind {
        1 => 11.1,
        2 => 8.3,
        _ => 5.6,
    }
}

/// Junction points closer than this are one junction (OpenStreetMap lines thinned to 1.5 m don't always share
/// their junction vertex).
const SNAP: f32 = 3.0;

/// Distances from the centre line on main, secondary and local roads.
pub type Offs = [f32; 3];

/// One direction along one edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lane {
    pub edge: u32,
    /// Along the edge's points (true) or against them.
    pub fwd: bool,
}

/// A stretch of road between two junctions or dead ends.
#[derive(Clone, Debug)]
pub struct Edge {
    pub kind: u8,
    pub pts: Vec<P>,
    /// Distance along the edge at each point; the last is its length.
    pub cum: Vec<f32>,
    /// Start and end node.
    pub ends: [u32; 2],
    /// Each segment's direction.
    dir: Vec<P>,
    lo: P,
    hi: P,
}

/// The roads as a graph: edges between nodes (junctions and dead ends), and the lanes leaving each node.
#[derive(Clone, Debug, Default)]
pub struct Graph {
    pub edges: Vec<Edge>,
    pub exits: Vec<Vec<Lane>>,
}

impl Graph {
    /// Joins road centre lines whose ends or points lie within a few metres into junctions, and cuts the lines
    /// there into edges.
    pub fn build(roads: &[(u8, Vec<P>)]) -> Self {
        let mut lines: Vec<(u8, Vec<P>)> = roads
            .iter()
            .map(|(k, l)| {
                let mut l = l.clone();
                l.dedup_by(|a, b| dist(*a, *b) < 0.05);
                (*k, l)
            })
            .filter(|(_, l)| l.len() >= 2)
            .collect();

        // T-junctions: an end lying on another line between its vertices gets a vertex there to join.
        let cell = 20.0;
        let key = |p: P, c: f32| ((p[0] / c).floor() as i32, (p[1] / c).floor() as i32);
        let mut segs: HashMap<(i32, i32), Vec<(usize, usize)>> = HashMap::new();
        for (r, (_, l)) in lines.iter().enumerate() {
            for k in 0..l.len() - 1 {
                let lo = key([l[k][0].min(l[k + 1][0]) - SNAP, l[k][1].min(l[k + 1][1]) - SNAP], cell);
                let hi = key([l[k][0].max(l[k + 1][0]) + SNAP, l[k][1].max(l[k + 1][1]) + SNAP], cell);
                for i in lo.0..=hi.0 {
                    for j in lo.1..=hi.1 {
                        segs.entry((i, j)).or_default().push((r, k));
                    }
                }
            }
        }
        let mut cuts: Vec<(usize, usize, f32, P)> = Vec::new();
        for (r, (_, l)) in lines.iter().enumerate() {
            for e in [l[0], l[l.len() - 1]] {
                for &(o, k) in segs.get(&key(e, cell)).map(Vec::as_slice).unwrap_or(&[]) {
                    let (a, b) = (lines[o].1[k], lines[o].1[k + 1]);
                    let t = (dot(sub(e, a), sub(b, a)) / dot(sub(b, a), sub(b, a)).max(1e-6)).clamp(0.0, 1.0);
                    let q = lerp(a, b, t);
                    if o != r && dist(e, q) < SNAP && dist(q, a) > SNAP && dist(q, b) > SNAP {
                        cuts.push((o, k, t, q));
                    }
                }
            }
        }
        cuts.sort_by(|x, y| (y.0, y.1).cmp(&(x.0, x.1)).then(y.2.total_cmp(&x.2)));
        for (o, k, _, q) in cuts {
            lines[o].1.insert(k + 1, q);
        }

        // Cluster vertices of different lines (or two line ends) within SNAP into junctions.
        let mut base = Vec::with_capacity(lines.len());
        let mut verts: Vec<(usize, usize)> = Vec::new();
        for (r, (_, l)) in lines.iter().enumerate() {
            base.push(verts.len());
            verts.extend((0..l.len()).map(|i| (r, i)));
        }
        let pos = |v: (usize, usize)| lines[v.0].1[v.1];
        let is_end = |v: (usize, usize)| v.1 == 0 || v.1 == lines[v.0].1.len() - 1;
        let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (n, &v) in verts.iter().enumerate() {
            grid.entry(key(pos(v), SNAP)).or_default().push(n);
        }
        let mut parent: Vec<usize> = (0..verts.len()).collect();
        fn find(parent: &mut [usize], mut i: usize) -> usize {
            while parent[i] != i {
                parent[i] = parent[parent[i]];
                i = parent[i];
            }
            i
        }
        for (n, &v) in verts.iter().enumerate() {
            let c = key(pos(v), SNAP);
            for dx in -1..=1 {
                for dz in -1..=1 {
                    for &m in grid.get(&(c.0 + dx, c.1 + dz)).map(Vec::as_slice).unwrap_or(&[]) {
                        let w = verts[m];
                        if m > n && dist(pos(v), pos(w)) < SNAP && (w.0 != v.0 || (is_end(v) && is_end(w))) {
                            let (a, b) = (find(&mut parent, n), find(&mut parent, m));
                            parent[a.max(b)] = a.min(b);
                        }
                    }
                }
            }
        }
        let mut first_line: Vec<Option<usize>> = vec![None; verts.len()];
        let mut junction = vec![false; verts.len()];
        for (n, &(r, _)) in verts.iter().enumerate() {
            let root = find(&mut parent, n);
            match first_line[root] {
                None => first_line[root] = Some(r),
                Some(x) if x != r => junction[root] = true,
                _ => {}
            }
        }

        // Nodes at junctions and line ends, at the middle of their cluster; edges between them.
        let mut node_of = vec![u32::MAX; verts.len()];
        let mut sums: Vec<(P, f32)> = Vec::new();
        let mut pieces: Vec<(u8, Vec<P>, [u32; 2])> = Vec::new();
        for (r, (kind, l)) in lines.iter().enumerate() {
            let (mut piece, mut start) = (Vec::new(), 0);
            for (i, &p) in l.iter().enumerate() {
                piece.push(p);
                let root = find(&mut parent, base[r] + i);
                if !(is_end((r, i)) || junction[root]) {
                    continue;
                }
                if node_of[root] == u32::MAX {
                    node_of[root] = sums.len() as u32;
                    sums.push(([0.0; 2], 0.0));
                }
                let id = node_of[root];
                if i > 0 {
                    pieces.push((*kind, std::mem::take(&mut piece), [start, id]));
                    piece.push(p);
                }
                start = id;
            }
        }
        for (n, &v) in verts.iter().enumerate() {
            let id = node_of[find(&mut parent, n)];
            if id != u32::MAX {
                let s = &mut sums[id as usize];
                *s = (add(s.0, pos(v)), s.1 + 1.0);
            }
        }
        let centre: Vec<P> = sums.iter().map(|(s, n)| mul(*s, 1.0 / n)).collect();

        let mut graph = Graph { edges: Vec::new(), exits: vec![Vec::new(); centre.len()] };
        for (kind, mut pts, ends) in pieces {
            pts[0] = centre[ends[0] as usize];
            *pts.last_mut().unwrap() = centre[ends[1] as usize];
            pts.dedup_by(|a, b| dist(*a, *b) < 0.05);
            if pts.len() < 2 {
                continue; // a sliver inside one junction
            }
            let mut cum = vec![0.0];
            for w in pts.windows(2) {
                cum.push(cum.last().unwrap() + dist(w[0], w[1]));
            }
            if ends[0] == ends[1] && cum[cum.len() - 1] < 2.0 * SNAP {
                continue;
            }
            let lo = pts.iter().fold([f32::MAX; 2], |m, p| [m[0].min(p[0]), m[1].min(p[1])]);
            let hi = pts.iter().fold([f32::MIN; 2], |m, p| [m[0].max(p[0]), m[1].max(p[1])]);
            let e = graph.edges.len() as u32;
            graph.exits[ends[0] as usize].push(Lane { edge: e, fwd: true });
            graph.exits[ends[1] as usize].push(Lane { edge: e, fwd: false });
            let dir = pts.windows(2).map(|w| unit(sub(w[1], w[0]))).collect();
            graph.edges.push(Edge { kind, pts, cum, ends, dir, lo, hi });
        }
        graph
    }

    pub fn len(&self, l: Lane) -> f32 {
        *self.edges[l.edge as usize].cum.last().unwrap()
    }

    pub fn kind(&self, l: Lane) -> u8 {
        self.edges[l.edge as usize].kind
    }

    fn segs(&self, l: Lane) -> usize {
        self.edges[l.edge as usize].pts.len() - 1
    }

    /// Segment `i` of a lane in travel order: start point, unit direction, distance along the lane where it
    /// starts, and length.
    fn seg(&self, l: Lane, i: usize) -> (P, P, f32, f32) {
        let e = &self.edges[l.edge as usize];
        let n = e.pts.len();
        if l.fwd {
            (e.pts[i], e.dir[i], e.cum[i], e.cum[i + 1] - e.cum[i])
        } else {
            let k = n - 2 - i;
            (e.pts[k + 1], mul(e.dir[k], -1.0), e.cum[n - 1] - e.cum[k + 1], e.cum[k + 1] - e.cum[k])
        }
    }

    /// The segment of a lane holding distance `s` (the first or last beyond its ends).
    fn seg_at(&self, l: Lane, s: f32) -> usize {
        let e = &self.edges[l.edge as usize];
        let n = e.pts.len();
        let d = if l.fwd { s } else { e.cum[n - 1] - s };
        let k = e.cum.partition_point(|&c| c <= d).clamp(1, n - 1) - 1;
        if l.fwd { k } else { n - 2 - k }
    }

    /// The lane's end node.
    fn node(&self, l: Lane) -> usize {
        self.edges[l.edge as usize].ends[l.fwd as usize] as usize
    }

    /// How sharply `next` turns away from the end of `lane`, 0 (straight on) to π (a U-turn).
    pub fn turn(&self, lane: Lane, next: Lane) -> f32 {
        dot(self.seg(lane, self.segs(lane) - 1).1, self.seg(next, 0).1).clamp(-1.0, 1.0).acos()
    }

    /// Picks the lane to take at the end of `lane` with `r` in 0..1: bigger roads and straight on are likelier;
    /// a U-turn only at a dead end.
    pub fn choose(&self, lane: Lane, r: f32) -> Lane {
        let back = Lane { edge: lane.edge, fwd: !lane.fwd };
        let exits = &self.exits[self.node(lane)];
        let weight = |x: &Lane| {
            if *x == back {
                return 0.0;
            }
            let big = [3.0, 2.0, 1.0][(self.kind(*x).clamp(1, 3) - 1) as usize];
            big * (0.2 + (PI - self.turn(lane, *x)) / PI)
        };
        let total: f32 = exits.iter().map(weight).sum();
        let mut t = r * total;
        let mut pick = back;
        for x in exits {
            let w = weight(x);
            if w > 0.0 {
                pick = *x;
                t -= w;
                if t < 0.0 {
                    break;
                }
            }
        }
        pick
    }

    /// Where an agent is `s` metres along its route's lane, `offs` metres left of the centre line (negative:
    /// right) on main, secondary and local roads: on a straight line beside each segment, easing from one
    /// segment's line onto the next over `round` metres either side of every corner and junction, so neither
    /// place nor heading ever jumps.
    pub fn point(&self, r: &Route, s: f32, offs: Offs, round: f32) -> P {
        let off = |l: Lane| offs[(self.kind(l).clamp(1, 3) - 1) as usize];
        let on = |g: (P, P, f32, f32), s: f32, off: f32| add(add(g.0, mul(g.1, s - g.2)), mul(left(g.1), off));
        let (n, i, here) = (self.segs(r.lane), self.seg_at(r.lane, s), off(r.lane));
        let cur = self.seg(r.lane, i);
        let mut p = on(cur, s, here);
        let (next, there) = if i + 1 < n {
            (self.seg(r.lane, i + 1), here)
        } else {
            let x = self.seg(r.next, 0);
            ((x.0, x.1, x.2 + self.len(r.lane), x.3), off(r.next))
        };
        let (h, end) = (round.min(cur.3 / 2.0).min(next.3 / 2.0), cur.2 + cur.3);
        if h > 1e-3 && s > end - h {
            p = lerp(p, on(next, s, there), smooth((s - end + h) / (2.0 * h)));
        }
        let prev = if i > 0 {
            Some((self.seg(r.lane, i - 1), here))
        } else {
            r.prev.map(|l| {
                let x = self.seg(l, self.segs(l) - 1);
                ((x.0, x.1, x.2 - self.len(l), x.3), off(l))
            })
        };
        if let Some((prev, was)) = prev {
            let h = round.min(cur.3 / 2.0).min(prev.3 / 2.0);
            if h > 1e-3 && s < cur.2 + h {
                p = lerp(on(prev, s, was), p, smooth((s - cur.2 + h) / (2.0 * h)));
            }
        }
        p
    }

    /// Place and heading at `s`: see `point`.
    pub fn pose(&self, r: &Route, s: f32, offs: Offs, round: f32) -> (P, f32) {
        let (a, b) = (self.point(r, s - 0.5, offs, round), self.point(r, s + 0.5, offs, round));
        (lerp(a, b, 0.5), heading(sub(b, a)))
    }

    /// A random spot on the roads between `near` and `far` metres from `around` (weighted by road kind:
    /// `weights` per metre of main, secondary, local road), as a lane and a distance along it. With `look`, the
    /// spot is out of the player's view if it can be (not straight ahead closer than `hidden`) and not behind.
    #[allow(clippy::too_many_arguments)]
    fn spot(&self, around: P, near: f32, far: f32, weights: [f32; 3], look: Option<P>, hidden: f32, r: (i32, i32, i32)) -> Option<(Lane, f32)> {
        let (mut total, mut pick, mut n) = (0.0, None, 0);
        for (e, edge) in self.edges.iter().enumerate() {
            let q = [around[0].clamp(edge.lo[0], edge.hi[0]), around[1].clamp(edge.lo[1], edge.hi[1])];
            if dist(q, around) > far {
                continue;
            }
            for k in 0..edge.pts.len() - 1 {
                let m = lerp(edge.pts[k], edge.pts[k + 1], 0.5);
                let d = dist(m, around);
                if d < near || d > far {
                    continue;
                }
                let mut w = (edge.cum[k + 1] - edge.cum[k]) * weights[(edge.kind.clamp(1, 3) - 1) as usize];
                if let Some(look) = look {
                    let c = dot(sub(m, around), look) / d.max(1e-3);
                    if c < -0.2 || (c > 0.77 && d < hidden) {
                        continue;
                    }
                    w *= if c > 0.0 { 2.0 } else { 1.0 };
                }
                total += w;
                n += 1;
                if w > 0.0 && hash(n, r.1, r.2.wrapping_add(r.0)) * total <= w {
                    pick = Some((e, k));
                }
            }
        }
        let (e, k) = pick?;
        let edge = &self.edges[e];
        let fwd = hash(r.0, r.1, r.2 + 1) < 0.5;
        let d = edge.cum[k] + hash(r.0, r.1, r.2 + 2) * (edge.cum[k + 1] - edge.cum[k]);
        Some((Lane { edge: e as u32, fwd }, if fwd { d } else { edge.cum[edge.cum.len() - 1] - d }))
    }
}

/// Where an agent is going: the lane it is on, the one it came from (to ease out of the junction) and the one it
/// will take next (to ease into it, and to see who is there).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Route {
    pub prev: Option<Lane>,
    pub lane: Lane,
    pub next: Lane,
}

/// What a vehicle is, in the mix seen on Pokhara's streets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Class {
    #[default]
    Scooter,
    Motorbike,
    Hatchback,
    Taxi,
    Microbus,
    Minibus,
    Tempo,
    CityBus,
    Tipper,
}

/// How common each class is.
const MIX: [(Class, f32); 9] =
    [(Class::Scooter, 0.33), (Class::Motorbike, 0.29), (Class::Hatchback, 0.14), (Class::Taxi, 0.09), (Class::Microbus, 0.05), (Class::Minibus, 0.025), (Class::Tempo, 0.025), (Class::CityBus, 0.025), (Class::Tipper, 0.025)];

impl Class {
    /// Length and width, metres.
    pub fn size(self) -> (f32, f32) {
        match self {
            Class::Scooter => (1.8, 0.75),
            Class::Motorbike => (2.0, 0.8),
            Class::Hatchback | Class::Taxi => (3.7, 1.6),
            Class::Microbus => (4.7, 1.75),
            Class::Minibus => (7.2, 2.2),
            Class::Tempo => (3.3, 1.4),
            Class::CityBus => (9.1, 2.5),
            Class::Tipper => (6.1, 2.4),
        }
    }

    pub fn two_wheeled(self) -> bool {
        matches!(self, Class::Scooter | Class::Motorbike)
    }

    /// Cruising pace against the road's speed, and acceleration (m/s²).
    fn pace(self) -> (f32, f32) {
        match self {
            Class::Scooter | Class::Motorbike => (1.05, 2.8),
            Class::Hatchback | Class::Taxi => (1.0, 2.0),
            Class::Microbus => (0.95, 1.6),
            Class::Minibus | Class::CityBus => (0.85, 1.1),
            Class::Tipper => (0.8, 0.9),
            Class::Tempo => (0.75, 1.2),
        }
    }
}

/// One vehicle or person.
#[derive(Clone, Debug, Default)]
pub struct Agent {
    pub active: bool,
    pub route: Route,
    /// Metres along the route's lane.
    pub s: f32,
    pub speed: f32,
    /// Distance from the centre line, positive to the left of travel: the left lane for vehicles, a shoulder
    /// for people (either side).
    pub off: f32,
    /// Metres travelled: turns wheels and steps legs.
    pub odo: f32,
    /// Where it is, which way it faces and how its path bends (radians per metre, positive to the left).
    pub at: P,
    pub heading: f32,
    pub bend: f32,
    pub class: Class,
    /// Standing in a group (people).
    pub stand: bool,
    /// Crossing the road toward this offset (people).
    pub crossing: Option<f32>,
    /// Cruising pace: a factor on the road's speed for vehicles, m/s for people.
    pace: f32,
    /// Vehicles: how far toward the road's edge (0..1); people: how far out on the shoulder (m).
    side: f32,
    turns: i32,
    cross_at: f32,
    /// How far toward the middle of the road (or past it) a vehicle has pulled out round something parked, metres.
    pub dodge: f32,
    /// Metres it moves across per metre along while doing so.
    veer: f32,
    /// People: how far they have stepped off their way to let a vehicle by, metres, and how fast they are stepping, m/s.
    pub aside: P,
    pub hop: f32,
    /// People: how far off their way they are walking round something, and how far to its left they want to be, metres.
    round: P,
    want: f32,
}

impl Agent {
    /// Where a person stands, stepped aside or gone round something or not.
    pub fn stands(&self) -> P {
        add(add(self.at, self.aside), self.round)
    }
}

/// What people in the street go round: house walls, and whatever stands about (its middle and radius).
#[derive(Clone, Copy, Default)]
pub struct Street<'a> {
    pub walls: Option<&'a Walls>,
    pub things: &'a [(P, f32)],
}

/// Vehicles stop this far behind the one ahead, and keep this many seconds of headway when moving.
pub const MIN_GAP: f32 = 2.0;
const HEADWAY: f32 = 1.1;
/// How far vehicles stay from a film camera, metres.
const SET: f32 = 14.0;
/// Comfortable braking that following distance is planned for, and the hardest braking, m/s².
const BRAKING: f32 = 4.0;
const HARD_BRAKING: f32 = 9.0;
/// How far round corners and junctions vehicles and people ease from one line onto the next, metres.
const ROUND_DRIVE: f32 = 5.0;
const ROUND_WALK: f32 = 2.0;
/// Room left beside something parked when passing it, and how far off the other lane must be clear to pull out.
const BERTH: f32 = 0.45;
const CLEAR: f32 = 45.0;
/// Vehicles live within this of the player; people within this.
const VEHICLE_REACH: f32 = 420.0;
const WALKER_REACH: f32 = 300.0;
/// People standing about in groups of these sizes (the first walkers), the rest walk.
const GROUPS: [usize; 8] = [3, 2, 4, 2, 3, 2, 4, 3];

/// All traffic and people around the player.
#[derive(Clone, Debug, Default)]
pub struct Traffic {
    pub vehicles: Vec<Agent>,
    pub walkers: Vec<Agent>,
    seed: i32,
    ticks: i32,
    last: Option<P>,
    /// People crossing a road this tick: where (reused every tick).
    crossers: Vec<(Lane, f32)>,
    /// Players in the way this tick: the player, unless flying, then everyone else (reused every tick).
    blockers: Vec<P>,
    /// Where the film's camera stands on the street, if it stands still (`film`).
    set: Option<P>,
    /// Where it last stood.
    shot: P,
}

impl Traffic {
    pub fn new(vehicles: usize, walkers: usize, seed: i32) -> Self {
        let vehicles = (0..vehicles as i32)
            .map(|i| {
                let mut t = hash(i, 0, seed);
                let class = MIX.iter().find(|(_, p)| {
                    t -= p;
                    t < 0.0
                });
                Agent { class: class.map_or(Class::Scooter, |c| c.0), pace: 0.88 + 0.24 * hash(i, 1, seed), side: hash(i, 2, seed), ..Default::default() }
            })
            .collect();
        let walkers = (0..walkers as i32).map(|i| Agent { pace: 1.05 + 0.45 * hash(i, 3, seed), side: 0.5 + 1.5 * hash(i, 4, seed), ..Default::default() }).collect();
        Traffic { vehicles, walkers, seed, ticks: 0, last: None, crossers: Vec::with_capacity(128), blockers: Vec::with_capacity(16), set: None, shot: [0.0; 2] }
    }

    /// Whether walker `i` is one of a group standing about, which never changes.
    pub fn stands(&self, i: usize) -> bool {
        i < GROUPS.iter().sum()
    }

    /// Clears the streets (a new city): everyone comes back around the player on the next step.
    pub fn reset(&mut self) {
        for a in self.vehicles.iter_mut().chain(self.walkers.iter_mut()) {
            a.active = false;
        }
        self.last = None;
    }

    /// Keeps vehicles from filling the picture of a camera standing still at `eye`: they wait `SET` metres off, and
    /// whoever is nearer when the picture cuts there is gone.
    pub fn film(&mut self, eye: Option<P>) {
        if let Some(p) = eye
            && dist(p, std::mem::replace(&mut self.shot, p)) > 5.0
        {
            self.vehicles.iter_mut().filter(|a| dist(a.at, p) < SET + 8.0).for_each(|a| a.active = false);
        }
        self.set = eye;
    }

    /// One tick: recycles who is out of reach or left behind to roads near the player (out of sight if it can),
    /// then moves everyone. Traffic stops for the player only when they are `in_the_way` (not flying over it), and
    /// for `others`: other players on the ground. Vehicles left `parked` in a lane are gone round when nothing is
    /// coming, and waited behind until then.
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, g: &Graph, player: P, heading: f32, speed: f32, in_the_way: bool, others: &[P], parked: Parked, dt: f32) {
        self.ticks = self.ticks.wrapping_add(1);
        if g.edges.is_empty() {
            return;
        }
        // A new city or a teleport fills the streets all round at once; after that, a few come back per tick.
        let jumped = self.last.is_none_or(|p| dist(p, player) > 60.0);
        self.last = Some(player);
        let look = facing(heading);
        let moving = speed.abs() > 3.0;
        let behind = |a: &Agent, far: f32| moving && dist(a.at, player) > far && dot(sub(a.at, player), look) < 0.0;
        let mut budget = if jumped { usize::MAX } else { 2 };
        for i in 0..self.vehicles.len() {
            let a = &self.vehicles[i];
            if (jumped || !a.active || dist(a.at, player) > VEHICLE_REACH || behind(a, 170.0)) && budget > 0 {
                budget -= 1;
                let (near, far, view) = if jumped { (25.0, 260.0, None) } else { (100.0, 320.0, Some(look)) }; // never on top of the player
                self.spawn_vehicle(g, i, player, near, far, view);
            }
        }
        let mut budget = if jumped { usize::MAX } else { 2 };
        let mut i = 0;
        while i < self.walkers.len() {
            let size = group_size(i).min(self.walkers.len() - i);
            let a = &self.walkers[i];
            if (jumped || !a.active || dist(a.at, player) > WALKER_REACH || behind(a, 120.0)) && budget > 0 {
                budget -= 1;
                let (near, far, view) = if jumped { (8.0, 200.0, None) } else { (90.0, 250.0, Some(look)) };
                self.spawn_walkers(g, i, size, player, near, far, view);
            }
            i += size;
        }
        let mut blockers = std::mem::take(&mut self.blockers);
        blockers.clear();
        blockers.extend(in_the_way.then_some(player).into_iter().chain(others.iter().copied()));
        self.advance(g, &blockers, parked, dt);
        self.blockers = blockers;
        self.step_aside(player, heading, if in_the_way { speed } else { 0.0 }, dt);
    }

    /// People get out of the way of whatever comes at them, and go back once it is by. Nobody is ever run into: with no
    /// time left they are simply quicker.
    // shortcut: they don't look for house walls behind them (at most `ROOM` metres), needs `Walls` here if it shows.
    fn step_aside(&mut self, player: P, heading: f32, speed: f32, dt: f32) {
        /// Metres from the middle of the vehicle's way to where they stand to let it by, and how long before, seconds.
        const ROOM: f32 = 1.7;
        const NOTICE: f32 = 1.6;
        let way = facing(if speed < 0.0 { heading + PI } else { heading });
        let v = speed.abs();
        for a in self.walkers.iter_mut().filter(|a| a.active) {
            let rel = sub(a.stands(), player);
            let (ahead, side) = (dot(rel, way), dot(rel, left(way)));
            let coming = v > 2.5 && ahead > -3.0 && ahead < 3.5 + v * NOTICE && side.abs() < ROOM;
            let was = a.aside;
            if coming {
                // To the side they are on already, in what time there is.
                let need = ROOM - side.abs();
                let quick = (need / ((ahead - 2.5) / v - 0.3).max(0.12)).clamp(1.4, 9.0);
                let go = (quick * dt).min(need) * if side < 0.0 { -1.0 } else { 1.0 };
                a.aside = add(a.aside, mul(left(way), go));
            } else {
                let far = a.aside[0].hypot(a.aside[1]);
                // Not back into its way while it is still going by.
                let back = add(sub(a.at, player), mul(a.aside, 0.8));
                let clear = v <= 2.5 || dot(back, way) < -3.0 || dot(back, way) > 3.5 + v * NOTICE || dot(back, left(way)).abs() > ROOM;
                if far > 0.0 && clear {
                    a.aside = mul(a.aside, 1.0 - (1.1 * dt / far).min(1.0));
                }
            }
            a.hop = dist(a.aside, was) / dt;
        }
    }

    /// People near the player go round what is in their way, each other too, and keep out of the houses: call it
    /// after `step`.
    pub fn go_round(&mut self, g: &Graph, player: P, street: &Street, dt: f32) {
        /// How near the player people take care, and how much room one takes, metres.
        const CARE: f32 = 60.0;
        const BODY: f32 = 0.27;
        for i in 0..self.walkers.len() {
            let a = &self.walkers[i];
            if !a.active || a.stand || dist(a.at, player) > CARE {
                continue;
            }
            // A new look at the way ahead ten times a second, in turn.
            if (self.ticks as usize + i).is_multiple_of(6) {
                let (way, across) = (facing(a.heading), left(facing(a.heading)));
                let half = half_width(g.kind(a.route.lane));
                let kerb = add(a.at, mul(across, -a.off.signum() * (a.off.abs() - half).max(0.0)));
                let own = add(a.at, a.aside);
                let taken = |p: P| {
                    street.things.iter().any(|&(c, r)| dist(c, p) < r + BODY)
                        || self.walkers.iter().enumerate().any(|(j, o)| j != i && o.active && dist(o.stands(), p) < 2.0 * BODY)
                };
                let mut best = (f32::INFINITY, 0.0);
                for k in 0..15 {
                    let to = ((k + 1) / 2) as f32 * if k % 2 == 0 { 0.4 } else { -0.4 };
                    let mut cost = to.abs() + 0.5 * (to - a.want).abs();
                    if a.crossing.is_none() && (a.off + to).abs() < half - 0.1 {
                        cost += 2.0; // on the asphalt
                    }
                    let at = add(own, mul(across, to));
                    if a.crossing.is_none() && street.walls.is_some_and(|w| w.sight(kerb, at, 0.0) < 1.0 || w.push(at, BODY, 0.0) != [0.0; 2]) {
                        cost += 100.0;
                    }
                    for step in 0..6 {
                        if cost < best.0 && taken(add(at, mul(way, step as f32 * 0.6))) {
                            cost += 10.0;
                        }
                    }
                    if cost < best.0 {
                        best = (cost, to);
                    }
                }
                self.walkers[i].want = best.1;
            }
            let a = &mut self.walkers[i];
            let to = sub(mul(left(facing(a.heading)), a.want), a.round);
            let far = to[0].hypot(to[1]);
            if far > 1e-4 {
                a.round = add(a.round, mul(to, (0.9 * dt / far).min(1.0)));
            }
            if let Some(w) = street.walls {
                a.round = add(a.round, w.push(a.stands(), BODY, 0.0)); // stepping aside, too
            }
        }
    }

    /// Moves everyone `dt` seconds along their routes, stopping for `players` in the way and going round
    /// what is `parked` there.
    pub fn advance(&mut self, g: &Graph, players: &[P], parked: Parked, dt: f32) {
        self.crossers.clear();
        self.crossers.extend(self.walkers.iter().filter(|w| w.active && w.crossing.is_some()).map(|w| (w.route.lane, w.s)));
        for i in 0..self.vehicles.len() {
            if !self.vehicles[i].active {
                continue;
            }
            let (aside, held) = self.round(g, i, parked);
            let gap = self.gap(g, i, players).min(held);
            let seed = self.seed;
            let a = &mut self.vehicles[i];
            let (kind, here) = (g.kind(a.route.lane), g.len(a.route.lane));
            let (pace, accel) = a.class.pace();
            let cruise = road_speed(kind) * a.pace * pace;
            // Slow for sharp turns and U-turns ahead, braking comfortably from where they start.
            let slow = (2.5 + (cruise - 2.5) * (1.0 - g.turn(a.route.lane, a.route.next) / PI)).min(cruise);
            let corner = (slow * slow + 2.0 * 3.0 * (here - a.s).max(0.0)).sqrt();
            let room = (gap - MIN_GAP).max(0.0);
            let follow = (room / HEADWAY).min((2.0 * BRAKING * room).sqrt());
            let target = cruise.min(corner).min(follow);
            a.speed = (a.speed + (target - a.speed).clamp(-HARD_BRAKING * dt, accel * dt)).max(0.0);
            a.s += a.speed * dt;
            a.odo += a.speed * dt;
            if a.s >= here {
                a.s -= here;
                a.turns += 1;
                a.route = Route { prev: Some(a.route.lane), lane: a.route.next, next: g.choose(a.route.next, hash(i as i32, a.turns, seed)) };
            }
            // Steers out, and back in, as it rolls: a gentler angle the faster it goes.
            let (go, most) = (a.speed * dt, 0.6 / (1.0 + a.speed * 0.15));
            a.veer += (((aside - a.dodge) * 0.8).clamp(-most, most) - a.veer) * (go * 1.6).min(1.0);
            a.dodge += a.veer * go;
            let offs = vehicle_offs(a.class, a.side).map(|o| o - a.dodge);
            a.off = offs[(g.kind(a.route.lane).clamp(1, 3) - 1) as usize];
            let was = a.heading;
            (a.at, a.heading) = g.pose(&a.route, a.s, offs, ROUND_DRIVE);
            a.heading -= a.veer.atan();
            if a.speed * dt > 1e-3 {
                let turn = (a.heading - was + PI).rem_euclid(TAU) - PI;
                a.bend += (turn / (a.speed * dt) - a.bend) * 0.2;
            }
        }

        for i in 0..self.walkers.len() {
            let a = &self.walkers[i];
            if !a.active || a.stand {
                continue;
            }
            let here = g.len(a.route.lane);
            if a.crossing.is_none() && a.s >= a.cross_at {
                // Across the road when nothing is coming.
                let (edge, fwd, s) = (a.route.lane.edge, a.route.lane.fwd, a.s);
                let coming = self.vehicles.iter().any(|v| {
                    let at = if v.route.lane.fwd == fwd { s } else { here - s };
                    v.active && v.route.lane.edge == edge && (-4.0..40.0).contains(&(at - v.s))
                });
                let a = &mut self.walkers[i];
                if coming {
                    a.cross_at += 3.0;
                } else {
                    a.crossing = Some(-a.off.signum() * (half_width(g.kind(a.route.lane)) + a.side));
                }
            }
            let seed = self.seed;
            let a = &mut self.walkers[i];
            if let Some(to) = a.crossing {
                let (step, d) = (a.pace * 1.3 * dt, to - a.off);
                a.off += d.clamp(-step, step);
                a.odo += step.min(d.abs());
                let (p, h) = g.pose(&a.route, a.s, [a.off; 3], ROUND_WALK);
                (a.at, a.heading) = (p, h + if d > 0.0 { PI / 2.0 } else { -PI / 2.0 });
                if d.abs() <= step {
                    (a.crossing, a.cross_at) = (None, f32::INFINITY);
                }
                continue;
            }
            // Wait for players to get out of the way.
            let f = facing(a.heading);
            let blocked = players.iter().any(|&p| {
                let rel = sub(p, a.stands());
                (0.0..1.8).contains(&dot(rel, f)) && dot(rel, left(f)).abs() < 0.7
            });
            a.speed = if blocked { 0.0 } else { a.pace };
            a.s += a.speed * dt;
            a.odo += a.speed * dt;
            if a.s >= here {
                a.s -= here;
                a.turns += 1;
                a.route = Route { prev: Some(a.route.lane), lane: a.route.next, next: g.choose(a.route.next, hash(i as i32, a.turns, seed + 5)) };
                a.cross_at = cross_at(g, a.route.lane, (i as i32, a.turns, seed));
            }
            let offs = walker_offs(a.off.signum(), a.side);
            a.off = offs[(g.kind(a.route.lane).clamp(1, 3) - 1) as usize];
            (a.at, a.heading) = g.pose(&a.route, a.s, offs, ROUND_WALK);
        }
    }

    /// Free road ahead of vehicle `i`, metres between bumpers: to the vehicle ahead in its lane (or just past the
    /// junction) that it can't slip past, players standing or riding in its way, people crossing.
    fn gap(&self, g: &Graph, i: usize, players: &[P]) -> f32 {
        let me = &self.vehicles[i];
        let (len, wide) = me.class.size();
        let here = g.len(me.route.lane);
        let mut gap = f32::INFINITY;
        for (j, o) in self.vehicles.iter().enumerate() {
            if j == i || !o.active {
                continue;
            }
            let ahead = if o.route.lane == me.route.lane {
                o.s - me.s
            } else if o.route.lane == me.route.next {
                here - me.s + o.s
            } else {
                continue;
            };
            let (l, w) = o.class.size();
            // Side by side, the lower index goes first, so two never wait for each other.
            if (ahead > 0.0 || (ahead == 0.0 && j < i)) && (o.off - me.off).abs() < (wide + w) / 2.0 + 0.3 {
                gap = gap.min(ahead - (len + l) / 2.0);
            }
        }
        let f = facing(me.heading);
        if let Some(rel) = self.set.map(|p| sub(p, me.at))
            && dot(rel, f) > 0.0
            && dot(rel, left(f)).abs() < SET * 0.75
        {
            // Whoever is well inside by now drives on out of it.
            let room = dot(rel, f) - len / 2.0 - SET;
            gap = gap.min(if room > -3.0 { room } else { f32::INFINITY });
        }
        for &p in players {
            let rel = sub(p, me.at);
            let ahead = dot(rel, f);
            if ahead > 0.0 && ahead < 30.0 && dot(rel, left(f)).abs() < wide / 2.0 + 0.9 {
                gap = gap.min(ahead - len / 2.0 - 3.5); // a player's vehicle is up to ~4 m long
            }
        }
        for &(lane, s) in &self.crossers {
            if lane.edge == me.route.lane.edge {
                let at = if lane.fwd == me.route.lane.fwd { s } else { here - s };
                if (0.0..30.0).contains(&(at - me.s)) {
                    gap = gap.min(at - me.s - len / 2.0 - 1.5);
                }
            }
        }
        gap
    }

    /// Whatever is `parked` in vehicle `i`'s way: how far to pull out toward the middle to pass it, and the free
    /// road up to it while something coming the other way keeps it from doing so.
    fn round(&self, g: &Graph, i: usize, parked: Parked) -> (f32, f32) {
        let me = &self.vehicles[i];
        let (len, wide) = me.class.size();
        let f = facing(me.heading + me.veer.atan()); // along the road, however it is steered
        let (mut aside, mut held) = (0.0f32, f32::INFINITY);
        for (p, class) in parked.into_iter().flatten() {
            let (l, w) = class.size();
            let rel = sub(p, me.at);
            let (ahead, past) = (dot(rel, f), (len + l) / 2.0 + 1.0);
            if !(-past..28.0).contains(&ahead) {
                continue;
            }
            // Where it stands across the road, against where this vehicle would be without pulling out.
            let left_of = dot(rel, left(f)) - me.dodge;
            let need = (wide + w) / 2.0 + BERTH - left_of;
            if left_of.abs() >= (wide + w) / 2.0 + BERTH {
                continue;
            }
            // Room on the asphalt, and nobody coming: checked until it has pulled out.
            let own = me.off + me.dodge;
            let room = own - need > -(half_width(g.kind(me.route.lane)) - wide / 2.0);
            let here = g.len(me.route.lane);
            let across = own - need < wide / 2.0; // into the other lane
            let coming = across && self.vehicles.iter().any(|o| {
                o.active && o.route.lane.edge == me.route.lane.edge && o.route.lane.fwd != me.route.lane.fwd && (-past..CLEAR).contains(&(here - o.s - me.s))
            });
            let out = me.dodge > need - 0.25;
            if room && (!coming || out) {
                aside = aside.max(need);
            }
            if !out && ahead > 0.0 {
                // Until it is out far enough to pass, it may only come up as close as it can still turn out from.
                held = held.min(ahead - (len + l) / 2.0 + if room && !coming { MIN_GAP - 1.0 } else { -3.5 });
            }
        }
        (aside, held)
    }

    fn spawn_vehicle(&mut self, g: &Graph, i: usize, around: P, near: f32, far: f32, look: Option<P>) {
        let r = (i as i32, self.ticks, self.seed.wrapping_add(11));
        self.vehicles[i].active = false;
        let Some((lane, s)) = g.spot(around, near, far, [20.0, 6.0, 1.0], look, 220.0, r) else { return };
        let (len, _) = self.vehicles[i].class.size();
        if self.set.is_some_and(|p| dist(p, g.point(&Route { prev: None, lane, next: lane }, s, [0.0; 3], ROUND_DRIVE)) < SET + 6.0) {
            return; // in the picture
        }
        if self.vehicles.iter().any(|o| o.active && o.route.lane == lane && (o.s - s).abs() < len + 8.0) {
            return; // someone is there: try again next tick
        }
        let a = &mut self.vehicles[i];
        a.route = Route { prev: None, lane, next: g.choose(lane, hash(r.0, r.1, r.2 + 3)) };
        a.s = s;
        a.off = lane_offset(g.kind(lane), a.class, a.side);
        a.speed = road_speed(g.kind(lane)) * a.pace * 0.7;
        a.active = true;
        a.bend = 0.0;
        (a.dodge, a.veer) = (0.0, 0.0);
        (a.at, a.heading) = g.pose(&a.route, s, vehicle_offs(a.class, a.side), ROUND_DRIVE);
    }

    /// Walker `from` alone, or with the next `size - 1` as a group standing together by the road.
    #[allow(clippy::too_many_arguments)]
    fn spawn_walkers(&mut self, g: &Graph, from: usize, size: usize, around: P, near: f32, far: f32, look: Option<P>) {
        let r = (from as i32, self.ticks, self.seed.wrapping_add(23));
        for a in &mut self.walkers[from..from + size] {
            (a.active, a.aside, a.hop, a.round, a.want) = (false, [0.0; 2], 0.0, [0.0; 2], 0.0);
        }
        // Groups gather where the shops are, on the bigger streets.
        let weights = if size > 1 { [15.0, 4.0, 0.3] } else { [10.0, 3.0, 1.0] };
        let Some((lane, s)) = g.spot(around, near, far, weights, look, 150.0, r) else { return };
        let route = Route { prev: None, lane, next: g.choose(lane, hash(r.0, r.1, r.2 + 3)) };
        let sign = if hash(r.0, r.1, r.2 + 4) < 0.5 { 1.0 } else { -1.0 };
        let edge = half_width(g.kind(lane));
        if size == 1 {
            let a = &mut self.walkers[from];
            (a.route, a.s, a.off, a.speed, a.stand, a.crossing, a.active) = (route, s, sign * (edge + a.side), a.pace, false, None, true);
            a.cross_at = cross_at(g, lane, r);
            (a.at, a.heading) = g.pose(&route, s, walker_offs(sign, a.side), ROUND_WALK);
            return;
        }
        let off = sign * (edge + 1.6);
        let (c, _) = g.pose(&route, s, [off; 3], ROUND_WALK);
        for k in 0..size {
            let a = &mut self.walkers[from + k];
            let angle = TAU * k as f32 / size as f32 + hash(r.0, k as i32, r.2 + 5) * 0.8;
            let reach = 0.42 + 0.2 * hash(r.0, k as i32, r.2 + 6);
            a.at = add(c, [angle.cos() * reach, angle.sin() * reach]);
            a.heading = heading(sub(c, a.at)) + (hash(r.0, k as i32, r.2 + 7) - 0.5) * 0.6;
            (a.route, a.s, a.off, a.speed, a.bend, a.stand, a.crossing, a.active) = (route, s, off, 0.0, 0.0, true, None, true);
        }
    }
}

/// How many walkers, from walker `i`, stand together (1 for those who walk).
fn group_size(i: usize) -> usize {
    let mut at = 0;
    for size in GROUPS {
        if i == at {
            return size;
        }
        at += size;
    }
    1
}

/// Where a vehicle drives across its road: cars in the middle of the left half, two-wheelers nearer the edge.
fn lane_offset(kind: u8, class: Class, side: f32) -> f32 {
    let half = half_width(kind);
    let (_, wide) = class.size();
    if class.two_wheeled() { (half - 0.7 - side * 0.9).max(0.8) } else { (half * 0.5).max(wide / 2.0 + 0.2) }
}

fn vehicle_offs(class: Class, side: f32) -> Offs {
    [1, 2, 3].map(|k| lane_offset(k, class, side))
}

/// People walk the shoulder on the `sign` side (+1 left of travel), `side` metres beyond the asphalt.
fn walker_offs(sign: f32, side: f32) -> Offs {
    [1, 2, 3].map(|k| sign * (half_width(k) + side))
}

/// Where along `lane` a walker crosses the road, if they do on this one (about one road in eight), briskly.
fn cross_at(g: &Graph, lane: Lane, r: (i32, i32, i32)) -> f32 {
    if hash(r.0, r.1, r.2 + 8) < 0.12 { (0.2 + 0.6 * hash(r.0, r.1, r.2 + 9)) * g.len(lane) } else { f32::INFINITY }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exits_at(g: &Graph, p: P) -> usize {
        let e = g.edges.iter().find_map(|e| [0, 1].into_iter().find(|&k| dist(if k == 0 { e.pts[0] } else { *e.pts.last().unwrap() }, p) < 0.5).map(|k| e.ends[k])).unwrap();
        g.exits[e as usize].len()
    }

    #[test]
    fn a_road_ending_beside_another_joins_it() {
        // B ends 1.5 m from the middle of A, where A has no vertex: A is cut there, B joins.
        let g = Graph::build(&[(1, vec![[0.0, 0.0], [100.0, 0.0]]), (3, vec![[50.0, 80.0], [50.0, 1.5]])]);
        assert_eq!(g.edges.len(), 3);
        let junction = g.edges.iter().find(|e| e.kind == 3).unwrap().ends[1];
        assert_eq!(g.exits[junction as usize].len(), 3);
        assert_eq!(exits_at(&g, [0.0, 0.0]), 1); // dead ends: only back the way they came
        assert_eq!(exits_at(&g, [50.0, 80.0]), 1);
    }

    #[test]
    fn crossing_roads_and_nearby_ends_join() {
        let g = Graph::build(&[
            (1, vec![[0.0, 0.0], [50.0, 0.0], [100.0, 0.0]]),
            (2, vec![[50.0, -50.0], [50.0, 0.0], [50.0, 50.0]]),
            (3, vec![[100.0, 2.0], [160.0, 2.0]]), // continues A's end, 2 m off
            (3, vec![[0.0, 200.0], [100.0, 200.0]]),
        ]);
        assert_eq!(g.edges.len(), 6);
        assert_eq!(exits_at(&g, [50.0, 0.0]), 4);
        assert_eq!(g.exits[g.edges[1].ends[1] as usize].len(), 2); // A's end and its continuation
        assert_eq!(exits_at(&g, [0.0, 200.0]), 1); // alone
    }

    #[test]
    fn choices_go_on_and_turn_round_only_at_dead_ends() {
        let g = Graph::build(&[(1, vec![[0.0, 0.0], [50.0, 0.0], [100.0, 0.0]]), (3, vec![[50.0, -50.0], [50.0, 0.0]])]);
        let east = Lane { edge: 0, fwd: true }; // (0,0) → (50,0)
        for k in 0..50 {
            let next = g.choose(east, k as f32 / 50.0);
            assert_ne!(next, Lane { edge: 0, fwd: false });
        }
        let to_end = Lane { edge: 1, fwd: true }; // (50,0) → (100,0), a dead end
        assert_eq!(g.choose(to_end, 0.3), Lane { edge: 1, fwd: false });
    }

    #[test]
    fn vehicles_keep_left() {
        // A road running north: driving north, the left is west (-x); driving south, east.
        let g = Graph::build(&[(1, vec![[0.0, 100.0], [0.0, 0.0]])]);
        let north = Route { prev: None, lane: Lane { edge: 0, fwd: true }, next: Lane { edge: 0, fwd: false } };
        let (p, h) = g.pose(&north, 30.0, [2.0; 3], ROUND_DRIVE);
        assert!((p[0] + 2.0).abs() < 1e-4 && (p[1] - 70.0).abs() < 1e-4, "{p:?}");
        assert!(h.abs() < 1e-4);
        let south = Route { prev: None, lane: Lane { edge: 0, fwd: false }, next: Lane { edge: 0, fwd: true } };
        let (p, h) = g.pose(&south, 30.0, [2.0; 3], ROUND_DRIVE);
        assert!((p[0] - 2.0).abs() < 1e-4 && (p[1] - 30.0).abs() < 1e-4, "{p:?}");
        assert!((h.abs() - PI).abs() < 1e-4);
        assert!(lane_offset(1, Class::Hatchback, 0.5) > 1.0 && lane_offset(3, Class::Scooter, 1.0) > 0.0);
    }

    #[test]
    fn paths_never_jump_round_corners_junctions_and_u_turns() {
        // A main road bending right into a short stub, joining a local road (narrower: the lane moves in).
        let g = Graph::build(&[(1, vec![[0.0, 0.0], [40.0, 0.0], [40.0, 3.0]]), (3, vec![[40.0, 3.0], [40.0, 60.0]])]);
        let offs = vehicle_offs(Class::Hatchback, 0.5);
        let (a, b) = (Lane { edge: 0, fwd: true }, Lane { edge: 1, fwd: true });
        for (route, len) in [
            (Route { prev: None, lane: a, next: b }, g.len(a)),                                       // a corner, then a junction
            (Route { prev: Some(a), lane: b, next: Lane { edge: 1, fwd: false } }, g.len(b)),          // dead end: U-turn
        ] {
            let mut last = g.pose(&route, 0.0, offs, ROUND_DRIVE);
            let mut s = 0.0;
            while s < len + 3.0 {
                s += 0.05;
                let now = g.pose(&route, s, offs, ROUND_DRIVE);
                assert!(dist(now.0, last.0) < 0.15, "jump at {s}: {:?} → {:?}", last.0, now.0);
                let turn = (now.1 - last.1 + PI).rem_euclid(TAU) - PI;
                assert!(turn.abs() < 0.12, "heading jumps at {s}");
                last = now;
            }
        }
        // Coming out of the junction matches going into it.
        let into = g.point(&Route { prev: None, lane: a, next: b }, g.len(a) + 1.0, offs, ROUND_DRIVE);
        let out = g.point(&Route { prev: Some(a), lane: b, next: b }, 1.0, offs, ROUND_DRIVE);
        assert!(dist(into, out) < 1e-3);
    }

    /// A long road north with two cars on it, the player standing in their lane ahead.
    fn queue() -> (Graph, Traffic, P) {
        let g = Graph::build(&[(1, vec![[0.0, 2000.0], [0.0, 0.0]])]);
        let mut t = Traffic::new(2, 0, 7);
        let lane = Lane { edge: 0, fwd: true };
        for (i, s) in [(0, 60.0), (1, 30.0)] {
            let a = &mut t.vehicles[i];
            (a.class, a.active, a.s, a.speed, a.pace) = (Class::Hatchback, true, s, 10.0, 1.0);
            a.route = Route { prev: None, lane, next: Lane { edge: 0, fwd: false } };
            a.off = lane_offset(1, a.class, a.side);
            (a.at, a.heading) = g.pose(&a.route, s, vehicle_offs(a.class, a.side), ROUND_DRIVE);
        }
        (g, t, [-2.0, 2000.0 - 200.0]) // the player, 200 m up the road, in the left lane
    }

    #[test]
    fn vehicles_keep_their_distance_and_stop_for_the_player() {
        let (g, mut t, player) = queue();
        for _ in 0..60 * 60 {
            t.advance(&g, &[player], [None; 2], 1.0 / 60.0);
            let (lead, follow) = (&t.vehicles[0], &t.vehicles[1]);
            assert!(lead.s - follow.s - 3.7 > MIN_GAP - 0.3, "too close: {} {}", lead.s, follow.s);
            assert!(200.0 - lead.s - 1.85 > 0.5, "into the player at {}", lead.s);
        }
        let (lead, follow) = (&t.vehicles[0], &t.vehicles[1]);
        assert!(lead.speed < 0.01 && follow.speed < 0.01);
        assert!(lead.s > 190.0, "stopped short at {}", lead.s); // close behind the player, not far back
        assert!(lead.s - follow.s - 3.7 < MIN_GAP + 1.0);
    }

    #[test]
    fn vehicles_stay_out_of_a_still_cameras_picture() {
        let (g, mut t, eye) = queue();
        t.film(Some([eye[0], 2000.0 - 32.0])); // a cut to the second car
        assert!(t.vehicles[0].active && !t.vehicles[1].active);
        for k in 0..60 * 40 {
            t.film(Some([eye[0], eye[1] + 0.001 * k as f32]));
            t.advance(&g, &[], [None; 2], 1.0 / 60.0);
            assert!(dist(t.vehicles[0].at, eye) > SET - 3.0, "in the picture at {:?}", t.vehicles[0].at);
        }
        t.film(None);
        for _ in 0..60 * 20 {
            t.advance(&g, &[], [None; 2], 1.0 / 60.0);
        }
        assert!(t.vehicles[0].s > 220.0, "never went on");
    }

    #[test]
    fn vehicles_wait_for_people_crossing_and_people_reach_the_far_side() {
        let (g, mut t, _) = queue();
        // Someone 120 m up the road starts across from the right-hand shoulder (walking north, on their left).
        let mut w = Agent { pace: 0.6, side: 1.0, active: true, s: 120.0, off: half_width(1) + 1.0, cross_at: 120.0, ..Default::default() };
        w.route = Route { prev: None, lane: Lane { edge: 0, fwd: true }, next: Lane { edge: 0, fwd: false } };
        t.walkers.push(w);
        let far = [0.0, 10_000.0]; // the player is nowhere near
        let mut waited = false;
        for _ in 0..60 * 30 {
            t.advance(&g, &[far], [None; 2], 1.0 / 60.0);
            let (lead, w) = (&t.vehicles[0], &t.walkers[0]);
            assert!(w.crossing.is_none() || lead.s + 1.85 < w.s - 0.5, "ran into the crossing at {}", lead.s);
            waited |= w.crossing.is_some() && lead.speed < 0.1;
        }
        assert!(waited, "nobody waited");
        assert!(t.walkers[0].crossing.is_none() && t.walkers[0].off < -half_width(1), "stuck mid-road at {}", t.walkers[0].off);
        assert!(t.vehicles[0].s > 200.0, "never went on");
    }

    #[test]
    fn a_player_beside_the_lane_is_passed() {
        let (g, mut t, _) = queue();
        let beside = [4.5, 2000.0 - 120.0]; // on the other side of the road
        for _ in 0..60 * 30 {
            t.advance(&g, &[beside], [None; 2], 1.0 / 60.0);
        }
        assert!(t.vehicles[0].s > 300.0 && t.vehicles[0].speed > 5.0);
    }

    #[test]
    fn an_empty_scooter_in_the_lane_is_gone_round() {
        let (g, mut t, _) = queue();
        let spot = [-t.vehicles[0].off, 2000.0 - 150.0]; // left standing in the middle of their lane
        let parked = [Some((spot, Class::Scooter)), None];
        let mut widest = 0.0f32;
        for _ in 0..60 * 30 {
            t.advance(&g, &[], parked, 1.0 / 60.0);
            for a in &t.vehicles {
                let rel = sub(spot, a.at);
                let (along, across) = (dot(rel, facing(a.heading)).abs(), dot(rel, left(facing(a.heading))).abs());
                assert!(along > (3.7 + 1.8) / 2.0 || across > (1.6 + 0.75) / 2.0, "through it at {:?}", a.at);
                widest = widest.max(a.dodge);
            }
        }
        assert!(t.vehicles.iter().all(|a| a.s > 200.0 && a.dodge < 0.01), "past it and back in lane");
        assert!(widest > 1.0);
    }

    #[test]
    fn they_wait_behind_an_empty_car_while_someone_is_coming() {
        let (g, mut t, _) = queue();
        let spot = [-t.vehicles[0].off, 2000.0 - 150.0];
        let parked = [None, Some((spot, Class::Hatchback))];
        // Someone standing in the other lane just past it never lets them out.
        let a = &mut t.vehicles[1];
        (a.route.lane.fwd, a.s, a.pace, a.speed) = (false, 2000.0 - 165.0, 0.0, 0.0);
        a.route.next.fwd = true;
        for _ in 0..60 * 30 {
            t.advance(&g, &[], parked, 1.0 / 60.0);
        }
        let lead = &t.vehicles[0];
        assert!(lead.speed < 0.01 && lead.s + 3.7 < 150.0 && lead.s > 132.0, "waiting at {}", lead.s);
        t.vehicles[1].active = false;
        for _ in 0..60 * 20 {
            t.advance(&g, &[], parked, 1.0 / 60.0);
        }
        assert!(t.vehicles[0].s > 170.0, "went round once clear: {}", t.vehicles[0].s);
    }

    #[test]
    fn traffic_stops_for_other_players_too() {
        // The player flying over (not in the way), another player standing in the lane 200 m up the road.
        let (g, mut t, other) = queue();
        let me = [-2.0, 1900.0];
        t.last = Some(me); // not a new city: the queue stays as it is
        for _ in 0..60 * 60 {
            t.step(&g, me, 0.0, 0.0, false, &[other], [None; 2], 1.0 / 60.0);
            assert!(200.0 - t.vehicles[0].s - 1.85 > 0.5, "into the other player at {}", t.vehicles[0].s);
        }
        assert!(t.vehicles[0].speed < 0.01 && t.vehicles[0].s > 190.0, "waiting behind them at {}", t.vehicles[0].s);
        // People on the shoulder wait for them too.
        let mut w = Agent { pace: 1.2, side: 1.0, active: true, s: 50.0, off: 5.5, cross_at: f32::INFINITY, ..Default::default() };
        w.route = Route { prev: None, lane: Lane { edge: 0, fwd: true }, next: Lane { edge: 0, fwd: false } };
        (w.at, w.heading) = g.pose(&w.route, w.s, [w.off; 3], ROUND_WALK);
        t.walkers.push(w);
        let ahead = add(t.walkers[0].at, mul(facing(t.walkers[0].heading), 1.0));
        t.advance(&g, &[[0.0, 0.0], ahead], [None; 2], 1.0 / 60.0);
        assert_eq!(t.walkers[0].speed, 0.0, "stopped short of them");
        t.advance(&g, &[[0.0, 0.0]], [None; 2], 1.0 / 60.0);
        assert!(t.walkers[0].speed > 1.0, "and on once they are gone");
    }

    /// Streets in a 500 m grid every 100 m, main roads every 200.
    fn grid() -> Graph {
        let mut roads = Vec::new();
        for k in 0..=5 {
            let (c, kind) = (k as f32 * 100.0, if k % 2 == 0 { 1 } else { 3 });
            let at: Vec<f32> = (0..=5).map(|j| j as f32 * 100.0).collect();
            roads.push((kind, at.iter().map(|&z| [c, z]).collect()));
            roads.push((kind, at.iter().map(|&x| [x, c]).collect()));
        }
        Graph::build(&roads)
    }

    #[test]
    fn streets_fill_round_the_player_and_people_keep_to_the_shoulders() {
        let g = grid();
        let mut t = Traffic::new(60, 80, 3);
        let player = [250.0, 250.0];
        let run = |t: &mut Traffic| {
            for _ in 0..600 {
                t.step(&g, player, 0.0, 0.0, true, &[], [None; 2], 1.0 / 60.0);
            }
        };
        run(&mut t);
        assert!(t.vehicles.iter().filter(|a| a.active).count() >= 50);
        assert!(t.walkers.iter().filter(|a| a.active).count() >= 70);
        for a in t.vehicles.iter().filter(|a| a.active) {
            assert!(dist(a.at, player) < VEHICLE_REACH);
            assert!(a.off > 0.5 && a.off < half_width(g.kind(a.route.lane)) + 0.01, "lane offset {}", a.off);
        }
        for a in t.walkers.iter().filter(|a| a.active && a.crossing.is_none() && !a.stand) {
            let edge = half_width(g.kind(a.route.lane));
            assert!(a.off.abs() > edge && a.off.abs() < edge + 2.5, "walker at {} beside a {edge} m half-road", a.off);
        }
        // The same seed, the same streets.
        let mut again = Traffic::new(60, 80, 3);
        run(&mut again);
        assert!(t.vehicles.iter().zip(&again.vehicles).all(|(a, b)| a.at == b.at && a.heading == b.heading));
        assert!(t.walkers.iter().zip(&again.walkers).all(|(a, b)| a.at == b.at));
    }

    #[test]
    fn people_step_aside_for_a_car_and_come_back() {
        const DT: f32 = 1.0 / crate::TICK_HZ as f32;
        for speed in [6.0, 14.0, 24.0] {
            let g = grid();
            let mut t = Traffic::new(0, 40, 3);
            t.step(&g, [0.0, 0.0], 0.0, 0.0, true, &[], [None, None], DT);
            // Straight at everyone in turn, over the shoulder where they stand and walk.
            for i in 0..t.walkers.len() {
                let (to, way) = (t.walkers[i].at, facing(1.3 * i as f32));
                let mut p = sub(to, mul(way, speed * 2.0));
                for k in 0..(4.0 / DT) as usize {
                    p = add(p, mul(way, speed * DT));
                    t.advance(&g, &[p], [None, None], DT);
                    t.step_aside(p, heading(way), speed, DT);
                    let under_way = k as f32 * DT * speed > 6.0; // it was put down on whoever is nearer
                    for w in t.walkers.iter().filter(|w| w.active && under_way) {
                        let rel = sub(w.stands(), p);
                        assert!(dot(rel, way).abs() > 1.7 || dot(rel, left(way)).abs() > 0.95, "run into at {speed} m/s: {rel:?}");
                    }
                }
            }
            for _ in 0..240 {
                t.step_aside([1e4, 1e4], 0.0, 0.0, DT);
            }
            assert!(t.walkers.iter().all(|w| w.aside == [0.0; 2]), "all back where they were");
        }
    }

    #[test]
    fn people_go_round_what_stands_in_their_way() {
        const DT: f32 = 1.0 / crate::TICK_HZ as f32;
        let g = grid();
        // Machines parked every 7 m along both sides of every main road, over the middle of its footpath, and a house on a corner.
        let mut things = Vec::new();
        for road in [0.0, 200.0, 400.0] {
            for k in 0..70 {
                for side in [-1.0f32, 1.0] {
                    let (across, along) = (road + side * (half_width(1) + 1.2), k as f32 * 7.0 + 3.0);
                    things.extend([([across, along], 0.42), ([along, across], 0.42)]);
                }
            }
        }
        let house = Walls::new(&[(vec![[206.0, 206.0], [206.0, 240.0], [240.0, 240.0], [240.0, 206.0]], 9.0)]);
        let street = Street { walls: Some(&house), things: &things };
        let mut t = Traffic::new(0, 80, 3);
        let (mut bumps, mut steps) = (0, 0);
        for k in 0..3000 {
            t.step(&g, [210.0, 200.0], 0.0, 0.0, false, &[], [None; 2], DT);
            t.go_round(&g, [210.0, 200.0], &street, DT);
            if k < 300 {
                continue;
            }
            for w in t.walkers.iter().filter(|w| w.active && !w.stand && dist(w.at, [210.0, 200.0]) < 50.0) {
                steps += 1;
                bumps += things.iter().any(|&(c, r)| dist(c, w.stands()) < r) as usize;
                assert!(!house.inside(w.stands()), "in the house at {:?}", w.stands());
            }
        }
        assert!(steps > 5000 && bumps * 100 < steps, "{bumps} of {steps} inside something");
    }

    #[test]
    fn riding_away_brings_traffic_along() {
        let g = grid();
        let mut t = Traffic::new(30, 40, 9);
        let mut player: P = [250.0, 480.0];
        for _ in 0..60 * 40 {
            player[1] -= 10.0 / 60.0; // north at 36 km/h, then stand at the top
            player[1] = player[1].max(20.0);
            t.step(&g, player, 0.0, if player[1] > 20.0 { 10.0 } else { 0.0 }, true, &[], [None; 2], 1.0 / 60.0);
        }
        let near = t.vehicles.iter().filter(|a| a.active && dist(a.at, player) < VEHICLE_REACH).count();
        assert!(near >= 25, "{near} vehicles near");
        assert!(t.walkers.iter().filter(|a| a.active && dist(a.at, player) < WALKER_REACH).count() >= 30);
    }
}
