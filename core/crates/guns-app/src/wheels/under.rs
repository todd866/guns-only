//! What there is under a wheel, and what stands in the way, out of everything on the map. The map is large and a car is
//! small, so what is near is found now and then and kept.

use crate::land::Land;
use guns_core::math::sq;
use guns_core::{V3, v3};
use guns_flight::car::Footing;
use guns_render::guns_life::Country;
use guns_render::guns_world::roads::{self, Kind, Lie, Roads, Surface};
use guns_render::guns_world::shoulder::{BEVEL, ROCK_DRAG, ROCK_GRIP};
use guns_render::land::{PARKED_CAR, has_cars, parked_cars};
use guns_render::guns_world::towns::{Build, Towns};
use guns_render::guns_world::{Paving, base, maps};
use std::sync::Arc;

/// What people have made of the land.
#[derive(Clone)]
pub struct Built {
    pub roads: Arc<Roads>,
    pub towns: Arc<Towns>,
    pub(crate) kerb: Arc<[Solid]>,
    pub(crate) curbside: Arc<[(guns_render::guns_life::Body, Solid)]>,
}

/// A panel that gives way to vehicles. It still blocks a pedestrian.
pub(super) const FENCE: u32 = 3;
/// How far round it looks, metres, and how far it goes before it looks again.
const ROUND: f64 = 90.0;
const AGAIN: f64 = 30.0;
/// The road is drawn so much over the ground.
const CROWN: f64 = roads::PAVING;

// Game tuning for a winter tyre. The same broad frozen drainage patches
// appear in made.wgsl. Sample each wheel so one side can find better grip.
fn winter_contact(road: &mut Footing, [x,z]: [f64;2], cover:f64, kind:Kind, surface:Surface, deck:bool) {
    if matches!(kind,Kind::Taxiway | Kind::Rail) { return; }
    let ice = guns_render::guns_world::water::pool([x*0.25,z*0.25]);
    let (grip,drag) = if matches!(surface,Surface::Gravel | Surface::Dirt) {
        // Keep the packed wheel tracks on unsealed climbs.
        (road.grip*(0.91-0.12*ice),0.014)
    } else {
        let (packed,loss,drag) = match kind {
            Kind::Motorway | Kind::Trunk | Kind::Primary | Kind::Link => (0.95,0.14,0.002),
            Kind::Secondary | Kind::Tertiary => (0.84,0.19,0.006),
            Kind::Street => (0.74,0.21,0.010),
            _ => (0.68,0.18,0.016),
        };
        let bridge_loss = if deck { 0.04 } else { 0. };
        (packed - loss*ice - bridge_loss, drag)
    };
    road.grip += cover*(grip-road.grip);
    road.soft += cover*drag;
}

struct Strip {
    way: usize,
    a: [f64; 2],
    b: [f64; 2],
    half: f64,
    surface: Surface,
    kind: Kind,
    rumble: Option<f64>,
    // Negative lane counts mark a one-way carriageway.
    lanes: i8,
    station: f64,
    /// Can a vehicle travel under this strip, and which ends meet the bank?
    deck: bool,
    ends: [bool; 2],
    /// How it lies at each cut across it and at the one before it on its way, if it is not on a bridge: the surface that is drawn.
    lies: Vec<(f64,Lie)>,
    /// Along-strip displacement of each end per metre to the right, in fractions of the strip.
    skew: [f64;2],
}

/// A box on the ground that is not driven through: its middle, the way its long side runs, and half its sides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solid {
    pub at: [f64; 2],
    pub heading: f64,
    pub half: [f64; 2],
    /// Height above the sea of its top. A bridge goes over it.
    pub top: f64,
    /// Metres a second, for those that go somewhere.
    pub vel: V3,
    /// Its own number, when it matters whom it is.
    pub who: u32,
}

impl Solid {
    pub(crate) fn parked(at: [f64;2], heading: f64, height: f64) -> Solid {
        Solid { at, heading, half: [0.5*PARKED_CAR[0],0.5*PARKED_CAR[1]], top: height+1.5, vel: V3::ZERO, who: 2 }
    }

    pub fn post(at: [f64; 2], round: f64) -> Solid {
        Solid { at, heading: 0.0, half: [round; 2], top: f64::MAX, vel: V3::ZERO, who: 0 }
    }

    /// How deep a place is inside, and the way out. Nothing if it is not.
    pub fn holds(&self, p: V3) -> Option<(f64, V3)> {
        let (s, c) = guns_core::math::sin_cos(self.heading);
        let (x, z) = (p.x - self.at[0], p.z - self.at[1]);
        // Along the long side, and to the right of it.
        let (along, right) = (x * s + z * c, x * c - z * s);
        let (a, r) = (self.half[1] - along.abs(), self.half[0] - right.abs());
        if a <= 0.0 || r <= 0.0 {
            return None;
        }
        Some(if a < r { (a, v3(s, 0.0, c) * along.signum()) } else { (r, v3(c, 0.0, -s) * right.signum()) })
    }
    /// Its four corners.
    pub fn corners(&self) -> [V3; 4] {
        let (s, c) = guns_core::math::sin_cos(self.heading);
        [[1.0, 1.0], [1.0, -1.0], [-1.0, -1.0], [-1.0, 1.0]].map(|[r, a]| {
            let (r, a) = (r * self.half[0], a * self.half[1]);
            v3(self.at[0] + s * a + c * r, 0.0, self.at[1] + c * a - s * r)
        })
    }
}

impl Strip {
    /// Metres to the right and fraction along the piece. The extra cuts at
    /// intersections mean the samples need not be equally spaced.
    fn surface(&self, t: f64, off: f64) -> Option<(f64, V3)> {
        let last = self.lies.len().checked_sub(1).filter(|last| *last > 0)?;
        let k = self.lies.partition_point(|p| p.0 <= t).clamp(1,last);
        let ((start,a),(end,b)) = (&self.lies[k-1],&self.lies[k]);
        let span = (end-start).max(1e-8);
        let near = if k==1 { self.skew[0] } else { 0. };
        let far = if k==last { self.skew[1] } else { 0. };
        let f = ((t-start)/span).clamp(0.,1.);
        let d = [self.b[0] - self.a[0], self.b[1] - self.a[1]];
        let long = (sq(d[0]) + sq(d[1])).sqrt();
        let d = d.map(|v| v / long.max(1e-9));
        if off.abs() <= self.half || self.deck {
            // The mesh splits the quad from the near right corner to the far left.
            // Evaluate that triangle and its gradient at the tyre, including camber.
            let across = (0.5+0.5*off/self.half).clamp(0.,1.);
            let (y,climb,lean) = if near==0. && far==0. {
                let i = usize::from(f+across>1.);
                let row = if i==0 { a } else { b };
                let rise = b.high[i]-a.high[i];
                let cross = row.high[1]-row.high[0];
                let y = row.high[i] + (f-i as f64)*rise + (across-i as f64)*cross;
                (y,rise/(long*span).max(0.001),cross/(2.*self.half))
            } else {
                // On a mitre the left and right edges have different runs.
                // Measure rise along the appropriate edge, then subtract the
                // longitudinal component of the skew from the cross slope.
                let diagonal = (end-far*self.half)*(1.-across)+(start+near*self.half)*across;
                let (i,row,edge,skew,origin) = if t<=diagonal {
                    (0,a,-self.half,near,*start)
                } else {
                    (1,b,self.half,far,*end)
                };
                let grade = (b.high[i]-a.high[i])/(span+(far-near)*edge);
                let cross = row.high[1]-row.high[0];
                let y = row.high[i]+(t-origin-skew*off)*grade+(across-i as f64)*cross;
                (y,grade/long.max(0.001),cross/(2.*self.half)-grade*skew)
            };
            return Some((y,v3(-climb*d[0]-lean*d[1],1.,-climb*d[1]+lean*d[0]).unit()));
        }
        let run = span+(far-near)*off;
        if run <= 1e-8 { return None; }
        let f = ((t-start-near*off)/run).clamp(0.,1.);
        let [y, lean, climb] = guns_render::guns_world::shoulder::bank([a, b], self.half, long * run, f, off)?;
        let lean = lean-climb*long*(near+(far-near)*f);
        Some((y, v3(-climb * d[0] - lean * d[1], 1., -climb * d[1] + lean * d[0]).unit()))
    }
}

#[derive(Default)]
pub struct Near {
    pub(super) fence_revision: u64,
    gaps: Vec<[f64;2]>,
    from: Option<[f64; 2]>,
    strips: Vec<Strip>,
    runway: Option<([V3;2],f64)>,
    lots: Vec<[[f64; 2]; 3]>,
    forecourt: Option<guns_render::guns_world::access::FuelStop>,
    pub solids: Vec<Solid>,
    /// Of bridges. Apart from the rest, because they are up in the air: see [`Near::rails_at`].
    rails: Vec<Solid>,
}

fn apart(a: [f64; 2], b: [f64; 2]) -> f64 {
    (sq(a[0] - b[0]) + sq(a[1] - b[1])).sqrt()
}

// A paved runway is drawn as a single sheet outside the road network.
// Cache its plane with the local road cuts so mirrors see asphalt here.
fn runway_plane(at: V3, map: &maps::Map) -> Option<([V3;2],f64)> {
    let mut nearest = f64::INFINITY;
    let mut plane = None;
    for r in map.runways.iter().filter(|r| r.paving == Paving::Paved) {
        let a = r.point(0.,0.);
        let b = r.point(r.length,0.);
        let along = ((at-a).dot(b-a)/sq(r.length)).clamp(0.,1.);
        let d = (at-a-(b-a)*along).flat().length_sq();
        if d < nearest && d < sq(ROUND+0.5*r.width) {
            nearest = d;
            plane = Some(([a,b],0.5*r.width));
        }
    }
    plane
}

#[test]
fn closed_strip_under_the_rc_lane_is_paved_in_the_mirror() {
    let [x,z] = maps::ALASKA.runways.iter().find(|r|r.closed && r.paving == Paving::Paved)
        .map(|r| {let p=r.point(r.length*0.5,0.);[p.x,p.z]}).unwrap();
    assert!(runway_plane(v3(x,65.,z),&maps::ALASKA).is_some());
    let [x,z] = guns_render::guns_world::base::RC_START;
    let ([a,b],half) = runway_plane(v3(x,65.,z),&maps::ALASKA).unwrap();
    assert!(half>10. && (b-a).length()>110.);
    assert!(runway_plane(v3(1e6,0.,1e6),&maps::ALASKA).is_none());
}

/// The two rails of a bridge. The inner face is where the rail
/// is drawn, and the rest of the thickness lies outside it, so that a fast car cannot get past the middle in one step.
fn rails(net: &roads::Roads, way: usize, ground: &guns_render::guns_world::Ground, at: [f64; 2]) -> Vec<Solid> {
    const HALF: f64 = 0.5;
    let w = &net.ways[way];
    let steps = (w.length / 12.0).ceil().max(1.0);
    let long = w.length / steps;
    let mut out = Vec::new();
    for i in 0..steps as usize {
        let along = (i as f64 + 0.5) * long;
        let (middle, heading) = net.along(way, along);
        let deck = net.deck(way, along, ground);
        if apart(middle, at) > ROUND { continue; }
        let (s, c) = guns_core::math::sin_cos(heading);
        for side in [-1.0, 1.0] {
            let off = side * (w.width * 0.5 + 0.05 + HALF);
            // Each runs a little into the next, so that a car sliding along finds no edge.
            out.push(Solid { heading, half: [HALF, 0.5 * long + 1.0], top: deck + 0.85, ..Solid::post([middle[0] + c * off, middle[1] - s * off], 0.0) });
        }
    }
    out
}

impl Near {
    pub(super) fn open_gaps(&mut self, gaps: impl Iterator<Item=[f64;2]>, revision: u64) {
        // Rebuild once when the oldest panel leaves the bounded history.
        if self.gaps.len()==32 { self.from = None; }
        self.gaps.clear();
        self.gaps.extend(gaps);
        self.fence_revision = revision;
        self.solids.retain(|p| p.who!=FENCE || !self.gaps.contains(&p.at));
    }

    /// Reuse the cuts that carry the tyres. A mirror needs just one
    /// plane per cut, with average camber between the two ends.
    pub(crate) fn mirror(&self, road: &mut guns_render::life::MirrorRoad, eye: V3, forward: V3) {
        if let Some(([a,b],half)) = self.runway {
            road.add([a-eye,b-eye],forward,half,0.,Some(0.),0);
        }
        for strip in &self.strips {
            let centre = |(t,lie): &(f64,Lie)| {
                let [x,z] = std::array::from_fn(|i| strip.a[i]+(strip.b[i]-strip.a[i])*t);
                v3(x,0.5*(lie.high[0]+lie.high[1])+CROWN,z)-eye
            };
            let marked = matches!(strip.kind,Kind::Motorway|Kind::Trunk|Kind::Primary|Kind::Secondary|Kind::Tertiary|Kind::Link);
            let mut station = strip.station;
            for pair in strip.lies.windows(2) {
                let bank = pair.iter().map(|(_,l)| l.high[1]-l.high[0]).sum::<f64>()/(4.*strip.half);
                let ends = [centre(&pair[0]),centre(&pair[1])];
                road.add(ends,forward,strip.half,bank,(!strip.surface.dusty()).then_some(station),if marked { strip.lanes } else { 0 });
                let d = ends[1]-ends[0];
                station += (d.x*d.x+d.z*d.z).sqrt();
            }
        }
    }

    /// The rails of a bridge for somebody whose feet or wheels are this high. Whoever is below the deck goes between the piers.
    pub fn rails_at(&self, high: f64) -> impl Iterator<Item = &Solid> {
        self.rails.iter().filter(move |r| (r.top - 3.5..r.top + 0.5).contains(&high))
    }

    pub(super) fn remove_taken(&mut self, taken: &[[f64;2]]) {
        if !taken.is_empty() {
            self.solids.retain(|s| s.who != 2 || !taken.contains(&s.at));
        }
    }

    /// Look round, if it has gone far enough for that.
    pub fn look(&mut self, at: V3, land: &dyn Land) {
        let here = [at.x, at.z];
        if self.from.is_some_and(|f| apart(f, here) < AGAIN) {
            return;
        }
        self.from = Some(here);
        self.runway = runway_plane(at,land.map());
        (self.strips, self.lots, self.solids, self.rails) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        if *land.map() == maps::ALASKA && apart(here, base::MIDDLE) < base::REACH + 500.0 {
            self.solids.extend(base::MASTS.iter().filter(|m| apart(**m, here) < ROUND).map(|m| Solid::post(*m, 0.35)));
        }
        super::odyssey::obstacles(here,ROUND,land,&mut self.solids);
        self.forecourt = (*land.map()==maps::ALASKA).then(|| {
            guns_render::guns_world::access::FUEL_STOPS.into_iter().find(|f| apart(here,f.island())<ROUND)
        }).flatten();
        let Some(built) = land.built() else { return };
        self.solids.extend(built.kerb.iter().filter(|car| apart(car.at,here)<ROUND).copied());
        self.solids.extend(built.curbside.iter().filter_map(|(_,car)|
            (apart(car.at,here) < ROUND).then_some(*car)));
        let (net, towns) = (&built.roads, &built.towns);
        for way in net.near(here, ROUND) {
            let w = &net.ways[way];
            if w.tunnel || w.kind == Kind::Rail {
                continue;
            }
            if w.bridge && *land.map() == maps::PACIFIC && let Some(ground) = land.ground() {
                self.rails.extend(rails(net, way, ground, here));
            }
            let walked = net.walked(way);
            // Where it is cut across, as it is drawn, once a piece of it is near enough to matter.
            let mut cut: Option<roads::Cuts> = None;
            for (k, pair) in net.line(way).windows(2).enumerate() {
                let [a, b] = [pair[0], pair[1]].map(|p| p.map(f64::from));
                if roads::to_line(here, a, b) > ROUND {
                    continue;
                }
                let cuts = cut.get_or_insert_with(|| net.way_cuts(way, &net.paint_limits(way)));
                let (i,j) = (cuts.at[k],cuts.at[k+1]);
                let start = cuts.places[i].along;
                let length = (cuts.places[j].along-start).max(1e-8);
                let station = |n: usize| (cuts.places[n].along-start)/length;
                let bridge = w.bridge.then(|| land.ground()).flatten();
                let deck = bridge.is_some();
                let lies = if let Some(g) = bridge {
                    (i..=j).map(|n| (station(n),net.deck_section(way,cuts.places[n],g))).collect()
                } else {
                    let lo = i.saturating_sub(1);
                    let hi = (j+2).min(cuts.places.len());
                    let bed = roads::way_bed(cuts,lo..hi,w,&|x,z| land.height(x,z));
                    (i..=j).map(|n| (station(n),bed[n-lo])).collect()
                };
                let skew = if w.surface == Surface::Gravel && !deck && w.kind != Kind::Track {
                    let skew = [i,j].map(|n| {
                        let side = cuts.places[n].side;
                        ((b[0]-a[0])*side[0]+(b[1]-a[1])*side[1])/sq(length)
                    });
                    // Very sharp folds can invert a triangle. Retain the
                    // square fallback if either edge has no usable run.
                    let half = w.width*0.5;
                    let clear = if j==i+1 {
                        (skew[1]-skew[0]).abs()*half < 0.99
                    } else {
                        skew[0].abs()*half < station(i+1)*0.99 && skew[1].abs()*half < (1.-station(j-1))*0.99
                    };
                    if clear { skew } else { [0.;2] }
                } else { [0.;2] };
                self.strips.push(Strip { way, skew, a, b, half: 0.5 * w.width, surface: w.surface, kind: w.kind, station: start, lanes: (w.lanes.clamp(1,7) as i8)*if w.one_way { -1 } else { 1 }, rumble: w.rumble_offset(), deck, ends: [k == 0, k + 2 == walked.len()], lies });
            }
        }
        for lot in &towns.lots {
            for t in lot.corners.as_chunks::<3>().0 {
                let near = [0, 1].iter().all(|i| t.iter().map(|p| p[*i]).fold(f64::MAX, f64::min) < here[*i] + ROUND && t.iter().map(|p| p[*i]).fold(f64::MIN, f64::max) > here[*i] - ROUND);
                if near {
                    self.lots.push(*t);
                    if has_cars(lot) {
                        parked_cars(t, net, |at, heading| {
                            if apart(at, here) < ROUND {
                                self.solids.push(Solid::parked(at,heading,land.height(at[0],at[1])));
                            }
                        });
                    }
                }
            }
        }
        for b in towns.near(here, 260.0) {
            let at = b.at.map(f64::from);
            let half = [f64::from(b.width) * 0.5, f64::from(b.length) * 0.5];
            if apart(at, here) > ROUND + half[0].max(half[1]) {
                continue;
            }
            if b.build == Build::Fence {
                // In short lengths, because where a road goes through there is a gate, and it is open.
                let parts = (b.length / 4.0).ceil().max(1.0);
                let long = f64::from(b.length / parts);
                let (s, c) = guns_core::math::sin_cos(b.heading.into());
                for k in 0..parts as i32 {
                    let d = (f64::from(k) + 0.5) * long - half[1];
                    let at = [at[0] + s * d, at[1] + c * d];
                    if base::strip_gate(at) { continue }
                    if !self.gaps.contains(&at) && !self.strips.iter().any(|s| roads::to_line(at, s.a, s.b) < s.half + 0.5 * long + 0.5) {
                        self.solids.push(Solid { at, heading: b.heading.into(), half: [0.3, 0.5 * long], top: land.height(at[0], at[1]) + 2.5, vel: V3::ZERO, who: FENCE });
                    }
                }
                continue;
            }
            // The body of an aircraft that is tied down. Its wings are over a car, or thin enough to stop short of.
            let half = match b.build {
                Build::Pier => continue,
                Build::LightPlane | Build::FloatPlane => [0.6, half[1]],
                Build::Airliner => [2.2, half[1]],
                Build::Freighter => [3.3, half[1]],
                _ => half,
            };
            let half = if b.build == Build::Mast || b.build == Build::Pylon { half.map(|h| h.max(0.3)) } else { half };
            let roads_for_floor = (*land.map() != guns_render::guns_world::maps::PACIFIC).then_some(net.as_ref());
            let top = if matches!(b.build, Build::Block | Build::Tower | Build::House) {
                b.floor_from_fn(|x, z| land.height(x, z), roads_for_floor) + f64::from(b.height)
            } else {
                land.height(at[0], at[1]) + f64::from(b.height)
            };
            self.solids.push(Solid { at, heading: b.heading.into(), half, top, vel: V3::ZERO, who: 0 });
            if b.build == Build::House && guns_render::guns_life::streets::furnished_house(b) {
                for item in guns_render::guns_life::streets::house_yard_items(b, |x, z| land.height(x, z), net, towns) {
                    if let Some(yhalf) = item.solid_half {
                        self.solids.push(Solid {
                            at: item.at,
                            heading: item.heading,
                            half: yhalf,
                            top: land.height(item.at[0], item.at[1]) + item.solid_height,
                            vel: V3::ZERO,
                            who: 0,
                        });
                    }
                }
            }
        }
    }

    /// What a wheel finds here. `high` is about where the wheel is, because a road may go over another.
    pub fn footing(&self, point: [f64; 2], high: f64, land: &dyn Land, country: Option<&dyn Country>) -> Footing {
        self.patch(point, high, land, country).0
    }

    pub(super) fn patch(&self, point: [f64; 2], high: f64, land: &dyn Land, country: Option<&dyn Country>) -> (Footing, f64) {
        self.driven_patch(point,high,land,country,|_| 0.,0.)
    }

    pub(super) fn driven_patch(&self, [x,z]: [f64;2], high: f64, land: &dyn Land, country: Option<&dyn Country>,
                               packed: impl FnOnce(V3) -> f64, snow: f64) -> (Footing,f64) {
        let mut winter_road = None;
        let mut gravel = false;
        let ground = land.height(x, z);
        let normal = || {
            const STEP: f64 = 1.5;
            v3((land.height(x - STEP, z) - land.height(x + STEP, z)) / (2.0 * STEP), 1.0, (land.height(x, z - STEP) - land.height(x, z + STEP)) / (2.0 * STEP)).unit()
        };
        let mut best: Option<Footing> = None;
        let mut outside = 0.;
        let mut chosen_way = usize::MAX;
        let mut chosen_cap = false;
        let mut axis = [0_f64; 2];
        let mut loose = 0.;
        for s in &self.strips {
            let (d, q) = ([s.b[0] - s.a[0], s.b[1] - s.a[1]], [x - s.a[0], z - s.a[1]]);
            let long = (sq(d[0]) + sq(d[1])).max(1e-6);
            let along = (q[0] * d[0] + q[1] * d[1]) / long;
            // A deck stops where the bridge does.
            let mut past = (along.max(1.0) - 1.0).max(-along) * long.sqrt();
            if s.deck && past > 0.6 && s.ends[usize::from(along > 0.5)] {
                continue;
            }
            let right = q[0] * d[1] - q[1] * d[0];
            let mut t = along.clamp(0.0, 1.0);
            // Adjacent gravel pieces share a slanted end cut. Rounded
            // end caps here would raise the tyre onto the uphill piece
            // before it reached the join. Keep caps at actual way ends.
            if s.skew != [0.;2] {
                let across = right/long.sqrt();
                let [a,b] = s.skew.map(|m| m*across);
                if (along < a-1e-8 && !s.ends[0]) || (along > 1.+b+1e-8 && !s.ends[1]) { continue; }
                if (a-1e-8..=1.+b+1e-8).contains(&along) {
                    past = 0.;
                    t = along;
                }
            }
            let off = (sq(q[0] - d[0] * t) + sq(q[1] - d[1] * t)).sqrt();
            // Its edge is a slope of half a metre and not a kerb. The fill under a way that stands over a hillside goes on past it.
            let edge = ((s.half + BEVEL - off) / BEVEL).clamp(0.0, 1.0);
            if s.deck && edge <= 0. { continue; }
            // A fill is a strip, not a disc around each survey station.
            // Behind an endpoint its slope belongs to the adjoining segment.
            if past > 0. && off > s.half && !s.deck {
                continue;
            }
            let lies = s.surface(t, if right < 0.0 { -off } else { off });
            if edge <= 0.0 && lies.is_none() {
                continue;
            }
            let (height, normal) = match lies {
                Some((y,_)) if s.deck && high < y-1.5 => continue,
                Some((y,n)) if s.deck => (y+CROWN,n),
                Some((y,n)) if y >= ground => (y+CROWN*edge,n),
                _ => (ground+CROWN*edge,normal()),
            };
            let (grip, soft, rough) = match s.surface {
                Surface::Asphalt | Surface::Concrete => (1.0, 0.012, 0.0015),
                Surface::Gravel if s.kind != Kind::Track => {
                    // Use perpendicular distance even across a segment cap. The
                    // radial distance to its endpoint would curl both ruts around it.
                    use guns_render::guns_world::gravel;
                    let across = right / long.sqrt();
                    let worn = gravel::packed(s.half, across);
                    let fringe = gravel::fringe(s.half, across);
                    (0.65 + 0.11*worn - 0.055*fringe, 0.034 - 0.012*worn + 0.015*fringe, gravel::roughness(worn,fringe))
                }
                Surface::Gravel => (0.68, 0.03, 0.010),
                _ => (0.60, 0.05, 0.018),
            };
            // A tyre spans several cuts at speed. Feed the suspension a bounded
            // roughness envelope instead of sampling each narrow notch at 120 Hz.
            let band = s.rumble.filter(|_| past <= 0. && (s.deck || !self.forecourt.is_some_and(|f| f.paved([x,z]))))
                .map_or(0., |centre| {
                ((0.26 - (off - centre).abs()) / 0.12).clamp(0., 1.)
            });
            let rough = rough + 0.006 * band;
            // A bank must never cover the neighbouring lane on a switchback.
            // A bridge is already selected by its height above the vehicle.
            let spill = if s.deck { 0. } else { (off - s.half).max(0.) };
            let cap = past > 0. && !s.deck;
            if best.is_none_or(|b| {
                // A rounded cap fills the wedge outside a bend. On the same
                // road it must not lift a wheel still on the approach slope.
                if spill == 0. && outside == 0. && chosen_way == s.way && cap != chosen_cap {
                    // At a tight corner both pieces support the mitred join.
                    let dot = d[0]*axis[0] + d[1]*axis[1];
                    let cross = d[0]*axis[1] - d[1]*axis[0];
                    const TAN_25_DEG: f64 = 0.4663;
                    if cross.abs() < TAN_25_DEG * dot { return !cap; }
                }
                if (spill == 0.) != (outside == 0.) { spill == 0. } else { height > b.height || (height == b.height && spill < outside) }
            }) {
                loose = if s.surface.dusty() { 1. } else { 0. };
                gravel = s.surface == Surface::Gravel;
                winter_road = Some((s.kind,s.surface,s.deck));
                chosen_way = s.way;
                chosen_cap = cap;
                axis = d;
                outside = spill;
                best = Some(Footing { height, normal, grip, soft, rough });
            }
        }
        // Only the selected gravel sheet can take a tyre imprint.
        // Apply it before blending the bevel and before the rain response.
        if gravel && outside < BEVEL && let Some(road) = &mut best {
            let pack = packed(v3(x,road.height,z));
            (road.grip,road.soft) = guns_render::guns_world::gravel::compact(road.grip,road.soft,pack);
        }
        // All road cars wear winter tyres. Tune the contact, leaving
        // suspension geometry and the loose-surface tread bonus intact.
        if snow > 0. && outside < BEVEL && let Some(road) = &mut best
            && let Some((kind,surface,deck)) = winter_road {
            winter_contact(road,[x,z],snow,kind,surface,deck);
        }
        if let Some(road) = best && outside == 0. {
            return (road, loose);
        }
        // Keep the height of any supporting bank. The material changes
        // progressively as the tyre rolls across the half-metre bevel.
        let blend = |mut verge: Footing, soil: f64| {
            let Some(road) = best else { return (verge, soil) };
            if road.height > verge.height {
                verge.height = road.height;
                verge.normal = road.normal;
            }
            let f = guns_core::math::smoothstep(outside, 0., BEVEL);
            verge.grip = road.grip + f * (verge.grip - road.grip);
            verge.soft = road.soft + f * (verge.soft - road.soft);
            verge.rough = road.rough + f * (verge.rough - road.rough);
            (verge, loose + f * (soil - loose))
        };
        if self.forecourt.is_some_and(|f| f.paved([x,z])) || self.is_laid([x, z], land) {
            return blend(Footing { height: ground + CROWN, normal: normal(), grip: 1., soft: 0.012, rough: 0.001 }, 0.);
        }
        if let Some(bank) = best
            && bank.height > ground + CROWN
        {
            return blend(Footing { grip: ROCK_GRIP, soft: ROCK_DRAG, rough: 0.018, ..bank }, 1.);
        }
        if *land.map() == maps::ALASKA && super::rough::leg(x,z,4.).is_some() {
            let mut foot = Footing { height:ground, normal:normal(), grip:0.88-0.09*snow, soft:0.025, rough:0.012 };
            super::rough::patch(x,z,land,&mut foot);
            return blend(foot,1.);
        }
        let cover = country.map(|c| c.cover(x, z)).unwrap_or_default();
        let (grip, soft, rough) = if cover.water > 0.5 { (0.4, 0.55, 0.01) } else if cover.gravel > 0.5 { (0.62, 0.05, 0.02) } else if cover.forest > 0.5 { (0.55, 0.14, 0.045) } else { (0.60, 0.055, 0.022) };
        let mut foot = Footing { height:ground, normal:normal(), grip, soft, rough };
        if *land.map()==maps::ALASKA { super::rough::patch(x,z,land,&mut foot); }
        let mut out = blend(foot, 1.);
        if *land.map() == maps::ALASKA {
            super::jumps::alaska_patch(x, z, land, snow, &mut out);
            super::derby::course::alaska_patch(x, z, land, snow, &mut out);
        }
        out
    }

    /// Runways and the great areas of concrete.
    fn is_laid(&self, p: [f64; 2], land: &dyn Land) -> bool {
        let turn = |a: [f64; 2], b: [f64; 2]| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        let inside = |[a, b, c]: &[[f64; 2]; 3]| {
            let sides = [turn(*a, *b), turn(*b, *c), turn(*c, *a)];
            sides.iter().all(|s| *s <= 0.0) || sides.iter().all(|s| *s >= 0.0)
        };
        self.lots.iter().any(inside)
            || land.map().runways.iter().filter(|r| r.paving == Paving::Paved).any(|r| {
                let d = v3(p[0], 0.0, p[1]) - r.point(0.0, 0.0);
                let way = V3::from_heading(r.heading(), 0.0);
                let (along, right) = (d.dot(way), d.x * way.z - d.z * way.x);
                (-60.0..r.length + 60.0).contains(&along) && right.abs() < 0.5 * r.width + 3.0
            })
    }

    /// Whether a point stands on paving: a road, a runway or the great areas of concrete. A car at rest there is not lost
    /// among trees, whatever the map says grows over the road: see `stuck`.
    pub(super) fn paved_here(&self, p: [f64; 2], land: &dyn Land) -> bool {
        self.forecourt.is_some_and(|f| f.paved(p)) || self.is_laid(p, land) || self.road(p).is_some()
    }

    /// The road it is on, if it is on one: which, and how far from its middle.
    pub fn road(&self, p: [f64; 2]) -> Option<usize> {
        self.strips
            .iter()
            .map(|s| (roads::to_line(p, s.a, s.b) - s.half, s.way))
            .filter(|(d, _)| *d < BEVEL)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, w)| w)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unevenly_spaced_cross_sections_follow_the_two_paving_triangles() {
        let row = |t,high| (t,Lie { high,cut:0.,fill:[None;2] });
        let mut s = Strip {
            skew:[0.;2], way:0, a:[0.,0.], b:[0.,20.], half:5., surface:Surface::Asphalt, kind:Kind::Primary, station:0., lanes:2, rumble:None, deck:false, ends:[true;2],
            lies:vec![row(0.,[1.,1.5]),row(0.25,[1.5,1.7]),row(1.,[1.5,1.7])],
        };
        for (off,t,y,lean,climb) in [(-2.5,0.0625,1.25,0.05,0.1),(2.5,0.1875,1.6,0.02,0.04),(0.,0.9,1.6,0.02,0.)] {
            let (height,n) = s.surface(t,off).unwrap();
            assert!((height-y).abs()<1e-9);
            assert!((n-v3(-lean,1.,-climb).unit()).length()<1e-9);
        }
        assert!(s.surface(0.1,5.1).is_none());
        s.deck = true;
        assert_eq!(s.surface(0.1,5.1),s.surface(0.1,5.));
    }

    fn straight() -> Near {
        let row = |t| (t, Lie { high: [0.; 2], cut: 0., fill: [None; 2] });
        let mut near = Near::default();
        near.strips.push(Strip {
            skew:[0.;2], way: 0,
            a: [0., -150.],
            b: [0., 150.],
            half: 5.,
            surface: Surface::Asphalt,
            kind: Kind::Primary,
            station: 0., lanes: 2, rumble: None,
            deck: false,
            ends: [true; 2],
            lies: vec![row(0.), row(1.)],
        });
        near
    }

    #[test]
    fn both_mitred_faces_follow_their_slanted_edges() {
        let mut s = straight().strips.pop().unwrap();
        s.a = [0.,0.];
        s.b = [0.,10.];
        s.skew = [0.04,-0.02];
        // A plane rising 10% along and 5% across the road, sampled at
        // the displaced corners (-5,-2), (5,2), (-5,11), (5,9).
        s.lies[0].1.high = [0.55,1.45];
        s.lies[1].1.high = [1.85,2.15];
        for (x,z) in [(-4.,-1.),(4.,2.),(0.,5.),(-4.,10.5),(4.,9.)] {
            let (y,n) = s.surface(z/10.,x).unwrap();
            assert!((y-(1.+0.1*z+0.05*x)).abs()<1e-9);
            assert!((n-v3(-0.05,1.,-0.1).unit()).length()<1e-9);
        }
    }

    #[test]
    fn an_uphill_join_does_not_make_a_step_one_radius_early() {
        let mut n = straight();
        n.strips[0].a[1] = -20.;
        n.strips[0].b[1] = 0.;
        n.strips[0].lies[1].1.high = [2.;2];
        let mut next = straight().strips.pop().unwrap();
        next.a[1] = 0.;
        next.b[1] = 20.;
        next.lies[0].1.high = [2.;2];
        next.lies[1].1.high = [4.;2];
        n.strips.push(next);
        for _ in 0..2 {
            for z in [-5.,-4.,-1.,0.,1.,4.,5.] {
                let y = n.patch([0.,z],0.,&crate::land::Plain,None).0.height;
                assert!((y-(CROWN+2.+0.1*z)).abs()<1e-8);
            }
            n.strips.reverse();
        }
    }

    #[test]
    fn gravel_tracks_follow_the_sheet_width_and_continue_past_a_cut() {
        let mut n = straight();
        n.strips[0].surface = Surface::Gravel;
        for (half, centre) in [(2.5,0.), (2.87,0.), (2.88,1.32), (4.,1.76)] {
            n.strips[0].half = half;
            let sample = |x,z| n.patch([x,z], 0., &crate::land::Plain, None);
            for hand in [-1.,1.] {
                let (stones, soil) = sample(hand*centre,0.);
                assert_eq!(soil,1.);
                for offset in [-0.82,0.82] {
                    let x = hand*(centre+offset);
                    let (rut, loose) = sample(x,0.);
                    assert_eq!(loose,1.);
                    assert!(rut.grip > stones.grip && rut.soft < stones.soft && rut.rough < stones.rough);
                    assert_eq!(sample(x,151.).0.grip, rut.grip);
                    assert_eq!(sample(x,-151.).0.grip, rut.grip);
                }
            }
        }
        n.strips[0].kind = Kind::Track;
        let at = |x| n.patch([x,0.],0.,&crate::land::Plain,None).0.grip;
        assert_eq!(at(0.),at(1.76+0.82));
    }

    #[test]
    fn graded_edges_progressively_yield_without_an_extra_step_at_the_bevel() {
        let mut n = straight();
        n.strips[0].surface = Surface::Gravel;
        for half in [2.5,3.,4.] {
            n.strips[0].half = half;
            for hand in [-1.,1.] {
                let sample = |d| n.patch([hand*(half-d),0.],0.,&crate::land::Plain,None).0;
                let mut last = sample(0.375);
                for i in 1..=15 {
                    let next = sample(0.375 - i as f64*0.025);
                    assert!(next.grip < last.grip && next.rough > last.rough && next.soft > last.soft);
                    assert!(last.grip-next.grip < 0.006);
                    last = next;
                }
                assert!((sample(-0.001).grip-last.grip).abs()<0.0001);
            }
        }
    }

    #[test]
    fn a_second_car_brakes_on_the_first_cars_gravel_line() {
        use guns_flight::car::{Car, Pedals, makes::RALLY};
        let mut n = straight();
        let mut tracks = super::super::trail::Trail::default();
        let mut lead = Car::new(&RALLY,[0.75,0.],0.,CROWN);
        lead.vel = V3::FORWARD*20.;
        // Lay a rolling pair off the established line, including both
        // sides of zero so the following car starts on the tracks.
        for i in 0..220 {
            for (k,w) in lead.wheels.iter_mut().enumerate() {
                w.load = RALLY.weight*guns_core::math::G0*0.25;
                w.support = V3::UP;
                w.at = v3(0.75 + if k%2==0 { -0.79 } else { 0.79 },CROWN,f64::from(i)/6.-3.);
            }
            tracks.tick(&lead,[1.;4],f64::from(i)/120.,0.);
        }
        let road = |n:&Near,x,z,time| n.driven_patch([x,z],0.,&crate::land::Plain,None,|p| tracks.packed(p,time),0.);
        let x = 0.75+0.79;
        assert_eq!(road(&n,x,0.,3.),n.patch([x,0.],0.,&crate::land::Plain,None));
        n.strips[0].surface = Surface::Gravel;
        n.strips[0].half = 2.5;
        // Exercise the actual second pad path. Its own trail is empty.
        let guest = |time| {
            use super::super::{Companion,Which};
            let land = &crate::land::Plain;
            let mut other = Companion::at(Which::Rally,[0.75,0.],0.,land);
            other.near = straight();
            other.near.from = Some([0.75,0.]);
            other.near.strips[0].surface = Surface::Gravel;
            other.near.strips[0].half = 2.5;
            other.car = Car::new(&RALLY,[0.75,0.],0.,CROWN);
            other.tick(land,None,&[],&[],(time,&tracks),Default::default());
            other.car.wheels.map(|w| w.surface_grip)
        };
        let before = guest(30.);
        for (now,then) in guest(3.).into_iter().zip(before) { assert!(now > then); }
        let old = road(&n,x,0.,30.).0;
        let fresh = road(&n,x,0.,3.).0;
        assert!(fresh.grip > old.grip && fresh.soft < old.soft);
        assert_eq!((fresh.height,fresh.normal,fresh.rough),(old.height,old.normal,old.rough));
        let stop = |time| {
            let mut car = Car::new(&RALLY,[0.75,0.],0.,CROWN);
            let brake = Pedals { go:-1., ..Default::default() };
            for _ in 0..120 { car.step_on(&brake,&|x,z| road(&n,x,z,time)); }
            car.vel = V3::FORWARD*20.;
            car.pressure = 0.;
            for i in 0..720 {
                car.step_on(&brake,&|x,z| road(&n,x,z,time+f64::from(i)/120.));
                if car.vel.length()<0.25 { break; }
            }
            assert!(car.vel.length()<0.25);
            car.pos.z
        };
        let (fresh,old) = (stop(3.),stop(30.));
        println!("gravel stop fresh {fresh:.3} expired {old:.3}");
        assert!(fresh < old-0.25 && fresh > 0.90*old);
    }

    #[test]
    fn winter_tyres_keep_ice_recoverable_and_ploughed_roads_quicker_to_stop_on() {
        use guns_flight::car::{Car, Pedals, makes::{RALLY, PICKUP, BUGGY}};
        let mut near = straight();
        let mut ice = 0.;
        let mut snow = 1.;
        for z in -140..140 {
            near.strips[0].kind = Kind::Street;
            let at = [1.,f64::from(z)];
            let sample = |cover| near.driven_patch(at,0.,&crate::land::Plain,None,|_|0.,cover);
            let (foot,loose) = sample(1.);
            assert_eq!(loose,0.);
            assert_eq!(sample(0.),near.patch(at,0.,&crate::land::Plain,None));
            assert_eq!(sample(0.5).0.height,foot.height);
            assert!((0.529..=0.74).contains(&foot.grip));
            if foot.grip<0.55 { ice = foot.grip; }
            if foot.grip>0.73 { snow = foot.grip; }
        }
        assert!(ice>0. && snow<1.);
        for make in [&RALLY,&PICKUP,&BUGGY] {
            let stop = |kind,cover| {
                let mut road = straight();
                road.strips[0].kind = kind;
                let sample = |x,z| road.driven_patch([x,z],0.,&crate::land::Plain,None,|_|0.,cover);
                let mut car = Car::new(make,[0.,0.],0.,CROWN);
                let brake = Pedals { go:-1., ..Default::default() };
                for _ in 0..120 { car.step_on(&brake,&sample); }
                car.vel = V3::FORWARD*20.;
                car.pressure = 0.;
                for _ in 0..840 {
                    car.step_on(&brake,&sample);
                    if car.vel.length()<0.25 { break; }
                }
                assert!(car.vel.length()<0.25 && car.pos.x.abs()<1.);
                car.pos.z
            };
            let bare = stop(Kind::Street,0.);
            let main = stop(Kind::Trunk,1.);
            let side = stop(Kind::Street,1.);
            println!("{} at 72 km/h: bare {bare:.1}, ploughed {main:.1}, street {side:.1} m",make.name);
            assert!(bare<main && main<side*0.9 && side<bare*2.);
        }
    }

    #[test]
    fn braking_on_packed_gravel_beats_the_loose_line() {
        use guns_flight::car::{Car, Pedals, makes::{RALLY, PICKUP, BUGGY}};
        let mut n = straight();
        n.strips[0].surface = Surface::Gravel;
        n.strips[0].half = 2.5;
        for make in [&RALLY, &PICKUP, &BUGGY] {
            let stop = |line: f64, rain: f64| {
                let mut car = Car::new(make, [line,0.], 0., CROWN);
                let sample = |x,z| {
                    let patch = n.patch([x,z],0.,&crate::land::Plain,None);
                    // Full gravel never invokes the high-speed paved pool model.
                    assert_eq!(patch.1,1.);
                    super::super::contact(patch,rain,20.,[x,z])
                };
                let brake = Pedals { go: -1., ..Default::default() };
                for _ in 0..120 { car.step_on(&brake,&sample); }
                car.vel = V3::FORWARD * 20.;
                car.pressure = 0.;
                for _ in 0..720 {
                    car.step_on(&brake,&sample);
                    if car.vel.length() < 0.25 { break; }
                }
                assert!(car.vel.length() < 0.25 && (car.pos.x-line).abs() < 0.5);
                car.pos.z
            };
            let mut last = [0.;3];
            for rain in [0.,0.5,1.] {
                let now = [0.,-0.75,0.75].map(|line| stop(line,rain));
                let [packed,left,right] = now;
                println!("{} from 72 km/h rain {rain}: packed {packed:.2} m, loose {left:.2}/{right:.2} m",make.name);
                assert!(packed > 15. && packed < left.min(right)*0.97);
                assert!(now.iter().zip(last).all(|(distance,previous)| *distance>previous));
                last = now;
            }
        }
    }

    #[test]
    fn shoulder_grooves_break_at_both_driveways_only_on_the_station_side() {
        let mut near = straight();
        near.strips[0].rumble = Some(4.);
        near.forecourt = Some(guns_render::guns_world::access::FuelStop {
            at: [0., 0.], along: 0., heading_deg: 0., ..guns_render::guns_world::access::FUEL_STOPS[0]
        });
        let rough = |x,z| near.patch([x,z], 0., &crate::land::Plain, None).0.rough;
        for z in [-18.,18.] {
            assert_eq!(rough(4.,z), rough(1.,z));
            assert!(rough(-4.,z) > rough(4.,z));
        }
        assert_eq!(rough(4.,0.), rough(-4.,0.));
        assert!(rough(4.,0.) > rough(4.,18.));
    }

    #[test]
    fn bevel_changes_one_tyre_at_a_time_and_keeps_the_deck_paved() {
        let mut near = straight();
        let sample = |n: &Near, x| n.patch([x, 0.], 0., &crate::land::Plain, None);
        for hand in [-1., 1.] {
            let mut last = sample(&near, hand * 5.);
            for i in 1..=50 {
                let now = sample(&near, hand * (5. + i as f64 * 0.01));
                assert!(now.0.grip < last.0.grip && now.1 > last.1);
                assert!(now.0.soft > last.0.soft && now.0.rough > last.0.rough);
                assert!(last.0.grip - now.0.grip < 0.013);
                last = now;
            }
            assert_eq!(last.1, 1.);
        }
        near.strips[0].deck = true;
        let edge = sample(&near, 5.4);
        assert_eq!((edge.0.grip, edge.1), (1., 0.));
        assert_eq!(near.patch([5.4, 0.], -3., &crate::land::Plain, None).1, 1.);
    }

    #[test]
    fn rocky_banks_push_outwards_on_both_sides() {
        let mut near = straight();
        for (_, row) in &mut near.strips[0].lies {
            row.high = [3.; 2];
            row.fill = [Some([8., 0.]); 2];
        }
        for hand in [-1., 1.] {
            let (foot, loose) = near.patch([6. * hand, 0.], 3., &crate::land::Plain, None);
            assert!(foot.normal.x * hand > 0.7);
            assert_eq!((foot.height, loose), (2., 1.));
            assert!(foot.grip < 0.7 && foot.rough >= 0.01);
        }
    }

    #[test]
    fn a_high_banks_end_cannot_push_a_car_on_the_next_lane() {
        let mut near = straight();
        let mut upper = straight().strips.pop().unwrap();
        upper.a = [-7., 0.];
        upper.b = [-7., 20.];
        for (_, row) in &mut upper.lies {
            row.high = [4.; 2];
            row.fill = [Some([9., 0.]); 2];
        }
        near.strips.push(upper);
        for _ in 0..2 {
            let lane = near.footing([0., 2.], 0., &crate::land::Plain, None);
            assert_eq!((lane.normal, lane.height, lane.grip), (V3::UP, CROWN, 1.));
            near.strips.reverse();
        }
        let behind = near.footing([-7., -6.], 0., &crate::land::Plain, None);
        assert_eq!(behind.height, 0.);
    }

    #[test]
    fn steering_through_standing_water_widens_the_turn_then_recovers() {
        use guns_flight::car::{Car, Pedals, makes::{COUPE, RALLY, PICKUP}};
        use guns_render::guns_world::water;
        for make in [&COUPE, &RALLY, &PICKUP] {
            let turn = |depth: f64| {
                let mut car = Car::new(make, [0.,0.], 0., 0.);
                for _ in 0..120 { car.step(&Pedals::default(), &|_,_| Footing::paved(0.,V3::UP)); }
                car.vel = V3::FORWARD * 30.;
                let mut reach = 0.;
                let mut yaw = 0.0_f64;
                for tick in 0..360 {
                    let speed = car.vel.length();
                    let input = Pedals { steer: if tick < 80 { 0.85 } else { 0. }, ..Default::default() };
                    car.step_on(&input, &|_,z| {
                        let mut foot = Footing::paved(0.,V3::UP);
                        let (mu,drag) = water::response(1.,0.,if z < 20. { depth } else { 0. },speed);
                        foot.grip *= mu;
                        foot.soft += drag;
                        (foot,0.)
                    });
                    if tick == 80 { reach = car.pos.x; }
                    yaw = yaw.max(car.spin.y.abs());
                }
                let slip = car.att.right().dot(car.vel).abs();
                println!("{} pool {depth}: turned {reach:.3} m, peak yaw {yaw:.3}, final slip {slip:.3} forward {:.3} final yaw {:.3}",make.name,car.att.forward().z,car.spin.y);
                assert!(car.att.forward().z > 0.8 && yaw < 0.9 && slip < 0.10 && car.spin.y.abs() < 0.02);
                reach
            };
            let damp = turn(0.);
            let pool = turn(1.);
            assert!(pool > 0.5*damp && pool < 0.97*damp);
        }
    }

    #[test]
    fn emergency_stop_on_standing_water_keeps_the_car_in_its_lane() {
        use guns_flight::car::{Car, Pedals, makes::{PICKUP, COUPE, TOURER, RALLY, BUGGY}};
        use guns_render::guns_world::water;
        for make in [&PICKUP, &COUPE, &TOURER, &RALLY, &BUGGY] {
            // Replay identical stops on a level surface. The last three
            // passes sample the real field, then a long pool on either side.
            let stop = |rain: f64, mode: i32| {
                let mut car = Car::new(make, [0.,0.], 0., 0.);
                let brake = Pedals { go: -1., ..Default::default() };
                for _ in 0..120 { car.step(&brake, &|_,_| Footing::paved(0.,V3::UP)); }
                car.vel = V3::FORWARD * 30.;
                car.pressure = 0.;
                let mut yaw = 0.0_f64;
                let mut drift = 0.0_f64;
                for _ in 0..900 {
                    let speed = car.vel.length();
                    car.step_on(&brake, &|x,z| {
                        let mut foot = Footing::paved(0.,V3::UP);
                        if mode == 2 { return super::super::contact((foot,0.), rain, speed, [x+2.5,z-410.]); }
                        let depth = if x*f64::from(mode) > 0. { 1. } else { 0. };
                        let (mu, drag) = water::response(rain, 0., depth, speed);
                        foot.grip *= mu;
                        foot.soft += drag;
                        (foot,0.)
                    });
                    yaw = yaw.max(car.spin.y.abs());
                    drift = drift.max(car.pos.x.abs());
                    if car.vel.length() < 0.25 { break; }
                }
                println!("{} rain {rain} pool {mode}: {:.2} m, drift {drift:.3} yaw {yaw:.3}",make.name,car.pos.z);
                assert!(car.vel.length() < 0.25 && yaw < 0.16 && drift < 1.25);
                car.pos.z
            };
            let dry = stop(0.,0);
            let damp = stop(1.,0);
            let road = stop(1.,2);
            let left = stop(1.,-1);
            let right = stop(1.,1);
            assert!(dry < damp && damp < road && road < dry * 1.40);
            assert!(left > damp && right > damp && (left - right).abs() < 0.05);
        }
    }

    #[test]
    fn brake_with_two_tyres_off_the_pavement() {
        use guns_flight::car::{
            Car, Pedals,
            makes::{PICKUP, COUPE, RALLY, BUGGY, KART, TOURER},
        };
        let near = straight();
        for make in [&PICKUP, &COUPE, &RALLY, &BUGGY, &KART, &TOURER] {
            let mut dry = [0.; 2];
            for wet in [0., 1.] {
                for side in [-1., 1.] {
                    let x = 5.25 * side;
                    let mut car = Car::new(make, [x, 0.], 0., 0.12);
                    let patch = |speed, x, z| {
                        super::super::contact(near.patch([x, z], 0., &crate::land::Plain, None), wet, speed, [x,z])
                    };
                    let brake = Pedals { go: -1., ..Default::default() };
                    for _ in 0..120 {
                        car.step_on(&brake, &|x,z| patch(0., x, z));
                    }
                    car.vel = V3::from_heading(0., 0.) * 25.;
                    car.pressure = 0.;
                    let mut yaw: f64 = 0.;
                    let mut offset: f64 = 0.;
                    let mut split = false;
                    for _ in 0..840 {
                        let speed = car.vel.length();
                        car.step_on(&brake, &|x,z| patch(speed, x, z));
                        yaw = yaw.max(car.spin.y.abs());
                        offset = offset.max((car.pos.x - x).abs());
                        split |= car.wheels.iter().filter(|w| w.load > 0. && w.loose > 0.9).count() == 2;
                        if car.vel.length() < 0.25 {
                            break;
                        }
                    }
                    println!(
                        "{} wet {wet} side {side} stop {:.2} offset {offset:.2} yaw {yaw:.3} speed {:.3}",
                        make.name,
                        car.pos.z,
                        car.vel.length()
                    );
                    assert!(split && car.vel.length() < 0.25 && (32.0..55.0).contains(&car.pos.z));
                    assert!(offset < 1.45 && yaw < 0.19, "{} side {side}: {offset} m, yaw {yaw}", make.name);
                    let i = usize::from(side > 0.);
                    if wet == 0. {
                        dry[i] = car.pos.z;
                    } else {
                        assert!(car.pos.z > dry[i] + 1.);
                    }
                }
            }
        }
    }

    #[test]
    fn solid_yard_items_stop_a_car_off_the_road() {
        let read = |name: &str| std::fs::read(format!("{}/../../assets/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let world = read("world/alaska.gwp");
        let pack = guns_render::guns_world::Pack::open(&world).unwrap();
        let ground = guns_render::guns_world::Ground::read(&pack).unwrap();
        let roads = Arc::new(Roads::read(&read("world/alaska.gwr")).unwrap());
        let towns = Arc::new(Towns::read(&read("world/alaska.gwt")).unwrap());
        let built = Built { roads: roads.clone(), towns: towns.clone(), kerb: Arc::from([]), curbside: Arc::from([]) };
        struct G(guns_render::guns_world::Ground, Built);
        impl Land for G {
            fn height(&self, east: f64, north: f64) -> f64 { self.0.height(east, north) }
            fn ceiling(&self, east: f64, north: f64, reach: f64) -> f64 { self.0.ceiling(east, north, reach) }
            fn built(&self) -> Option<&Built> { Some(&self.1) }
            fn map(&self) -> &'static maps::Map { self.0.map() }
        }
        let land = G(ground, built);
        let here = [-37_900.0, -8_850.0];
        let mut near = Near::default();
        near.look(v3(here[0], land.height(here[0], here[1]), here[1]), &land);
        let mut checked = 0usize;
        for b in towns.near(here, 70.0) {
            if b.build == Build::House && guns_render::guns_life::streets::furnished_house(b) {
                for item in guns_render::guns_life::streets::house_yard_items(b, |x, z| land.height(x, z), &roads, &towns) {
                    if item.solid_half.is_some() {
                        let p = v3(item.at[0], land.height(item.at[0], item.at[1]) + 0.3, item.at[1]);
                        assert!(near.solids.iter().any(|s| s.holds(p).is_some()), "missing solid for {:?}", item.prop);
                        checked += 1;
                    }
                }
            }
        }
        println!("verified {checked} solid yard props in Near::solids");
        // What a car that goes along the street waits for, every 30 m.
        let looks = std::time::Instant::now();
        for n in 0..100 {
            let at = [here[0] + 31.0 * n as f64, here[1]];
            near.look(v3(at[0], land.height(at[0], at[1]), at[1]), &land);
        }
        println!("looking round for what is solid: {:.2} ms each time", looks.elapsed().as_secs_f64() * 10.0);
        assert!(checked >= 5);
    }
}
