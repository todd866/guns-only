//! Shared Free Drive map. Keep the surveyed anchor independent of the thumb target.
use super::{Wheels, Craft, atlas, cars, doors, explore::{DiscoveryMap, MapView}, highway, navigation::Navigation};
use crate::{land::Land, sheet::{self, Icon, DARK, GOLD, WHITE}};
use guns_core::{Device, DeviceInput, button, key, math::{atan2, sq}};
use guns_render::overlay::{Align, Overlay, Photo};
use std::sync::Arc;

type Point = [f64; 2];
type Pixel = [f32; 2];

#[derive(Clone, Debug)]
struct Place {
    name: String,
    icon: Icon,
    at: Point,
    rally: Option<&'static str>,
    raid_part: Option<usize>,
    best: Option<f64>,
}

#[derive(Clone, Debug)]
pub(crate) struct Places {
    signs: Vec<Place>,
    lit: usize,
    view: View,
    relief: Arc<Photo>,
    readers: [crate::menu::Reader;2],
}

/// What the map showed last.
#[derive(Clone, Debug)]
pub(crate) struct Country { view: View, snowy: bool, photo: Arc<Photo> }

fn distance(a: Point, b: Point) -> f64 {
    (sq(a[0]-b[0]) + sq(a[1]-b[1])).sqrt()
}

/// The frame of the map: its top and bottom on the page, and how much of the width is left free at each side.
const TOP: f32 = 54.;
const FOOT: f32 = 894.;
const SIDE: f32 = 0.05;
/// The corner that is driven about in, from the town to the lake, and the same with the whole pass in the north.
const NEAR: View = View { middle: [-11_000., -26_400.], tall: 70_000. };
const ALL: View = View { middle: [-11_000., -1_000.], tall: 122_000. };

/// What of the country the page shows: as much to the north as to the east, so that it has the shape it has.
#[derive(Clone, Copy, Debug, PartialEq)]
struct View {
    middle: Point,
    /// Metres from the foot of the map to its top, on a page that is wide enough.
    tall: f64,
}

impl View {
    /// A sign in the far north stands at the edge until somebody is up there.
    fn of(cars: impl Iterator<Item = Point>) -> View {
        if cars.into_iter().any(|[_,z]| z > NEAR.middle[1] + NEAR.tall * 0.5 - 3_000.) { ALL } else { NEAR }
    }
    /// Pixels to a metre.
    fn scale(self, wide: f32) -> f32 {
        ((FOOT - TOP) / self.tall as f32).min(wide * (1. - 2. * SIDE) / 64_000.)
    }
    fn project(self, wide: f32, [x,z]: Point) -> Pixel {
        let k = self.scale(wide);
        [wide * 0.5 + (x - self.middle[0]) as f32 * k, (TOP + FOOT) * 0.5 - (z - self.middle[1]) as f32 * k]
    }
    /// The same, no nearer to the edge of the map than `room`.
    fn within(self, wide: f32, at: Point, room: f32) -> Pixel {
        let [x,y] = self.project(wide,at);
        [x.clamp(wide * SIDE + room, wide * (1. - SIDE) - room), y.clamp(TOP + room, FOOT - room)]
    }
}

/// Rows of the relief in the height of the page, and columns for the widest one: a texel is about two and a half pixels of a television.
const ROWS: u32 = 336;
const COLUMNS: u32 = 872;

/// The country as light from the north-west shows it.
fn survey(land: &dyn Land, view: View, snowy: bool) -> Arc<Photo> {
    let cell = view.tall / f64::from(ROWS);
    let at = |row: u32, column: u32| [view.middle[0] + (f64::from(column) - f64::from(COLUMNS) * 0.5 + 0.5) * cell,
        view.middle[1] + (f64::from(ROWS) * 0.5 - f64::from(row) - 0.5) * cell];
    let heights: Vec<f64> = (0..=ROWS).flat_map(|row| (0..=COLUMNS).map(move |column| (row,column)))
        .map(|(row,column)| { let [x,z] = at(row,column); land.height(x,z) }).collect();
    let height = |row: u32, column: u32| heights[(row * (COLUMNS + 1) + column) as usize];
    let wet: Vec<bool> = (0..ROWS).flat_map(|row| (0..COLUMNS).map(move |column| (row,column)))
        .map(|(row,column)| { let [x,z] = at(row,column); height(row,column) <= 0.5 || land.wet(x,z) }).collect();
    // How much of the country round a texel is water, so that a shore is a line and not a flight of steps.
    let sea = |row: u32, column: u32| -> f32 {
        let wet = |down: u32, right: u32| wet[((row + down).saturating_sub(1).min(ROWS - 1) * COLUMNS + (column + right).saturating_sub(1).min(COLUMNS - 1)) as usize];
        let share: u32 = (0..9).map(|k| if wet(k / 3,k % 3) { (1 + k / 3 % 2) * (1 + k % 3 % 2) } else { 0 }).sum();
        ((share as f32 / 16. - 0.5) * 2. + 0.5).clamp(0.,1.)
    };
    Arc::new(Photo::new([COLUMNS,ROWS], (0..ROWS).flat_map(|row| (0..COLUMNS).map(move |column| (row,column))).map(|(row,column)| {
        let ([x,z], h, sea) = (at(row,column), height(row,column), sea(row,column));
        if sea == 1. { return water(snowy) }
        // It rises to the south-east: the side that is lit. Far out the land is known by the kilometre, and its slope between.
        let slope = match land.ground().filter(|_| x.abs().max(z.abs()) > guns_render::guns_world::NEAR_HALF - cell) {
            Some(ground) => { let n = ground.normal(x,z); (n.z - n.x) / n.y }
            None => (height(row,column + 1) - h + height(row + 1,column) - h) / cell,
        };
        let dry = ground(snowy, (h.max(0.) / 1_500.).sqrt().min(1.) as f32, (0.5 + slope * 0.9).clamp(0.,1.) as f32);
        let water = water(snowy);
        std::array::from_fn(|i| dry[i] + (water[i] - dry[i]) * sea)
    })))
}

fn water(snowy: bool) -> [f32;3] { if snowy { [0.035,0.115,0.20] } else { [0.025,0.10,0.20] } }

/// The ground this far up, from the shore to the summits, and with this much light on it, in the winter or without snow.
fn ground(snowy: bool, up: f32, light: f32) -> [f32;3] {
    let (low, high) = if snowy { ([0.155,0.235,0.26], [0.72,0.82,0.90]) } else { ([0.055,0.15,0.085], [0.33,0.33,0.28]) };
    std::array::from_fn(|i| (low[i] + (high[i] - low[i]) * up) * (0.45 + light))
}

fn gap(a: Pixel, b: Pixel) -> f32 {
    (a[0]-b[0]).powi(2) + (a[1]-b[1]).powi(2)
}

impl Places {
    #[cfg(test)]
    pub(crate) fn sign_count(&self) -> usize {
        self.signs.len()
    }

    #[cfg(test)]
    pub(crate) fn select_raid_part(&mut self, part: usize) -> bool {
        if let Some(i) = self.signs.iter().position(|s| s.raid_part == Some(part)) {
            self.lit = i;
            true
        } else {
            false
        }
    }

    fn layout(&self, wide: f32, cars: &[Pixel]) -> Vec<Pixel> {
        let mut points = Vec::new();
        let cols = ((wide * 0.9 / 114.) as usize).max(3);
        for sign in &self.signs {
            let at = self.view.within(wide, sign.at, 0.);
            let mut nearest = f32::MAX;
            let mut next = at;
            for row in 0..7 {
                for col in 0..cols {
                    let p = [wide * (0.05 + 0.9 * (col as f32 + 0.5) / cols as f32), 114. + row as f32 * 120.];
                    let d = gap(p, at);
                    if d < nearest && !points.contains(&p) && cars.iter().all(|&c| gap(c,p) > 102.*102.) {
                        nearest = d;
                        next = p;
                    }
                }
            }
            points.push(next);
        }
        points
    }
}

// Horizontal steps traverse an entire row. Vertical steps never skip an occupied row.
fn step(points: &[Pixel], lit: usize, axis: usize, direction: f32) -> usize {
    let a = points[lit];
    let score = |b: Pixel| {
        let along = (b[axis]-a[axis])*direction;
        let across = (b[1-axis]-a[1-axis]).abs();
        if along <= 0. { f32::INFINITY } else if axis == 1 { along * 1000. + across } else { across * 1000. + along }
    };
    (0..points.len()).filter(|&i| score(points[i]).is_finite())
        .min_by(|&i,&j| score(points[i]).total_cmp(&score(points[j]))).unwrap_or(lit)
}

impl Wheels {
    fn here(&self) -> Point { [self.car.pos.x,self.car.pos.z] }

    /// Where everybody is.
    fn everybody(&self) -> impl Iterator<Item = Point> + '_ {
        std::iter::once(self.here()).chain(self.companion().map(|c| [c.car.pos.x,c.car.pos.z]))
    }

    fn map_cars(&self, view: View, wide: f32) -> Vec<Pixel> {
        let mut cars: Vec<Pixel> = self.everybody().map(|at| view.within(wide,at,44.)).collect();
        // Two cars alongside one another occupy a fraction of a pixel at this scale.
        if cars.len() == 2 && gap(cars[0],cars[1]) < 92.*92. {
            let side = if cars[0][0] < wide*0.5 { 1. } else { -1. };
            cars[1] = [cars[0][0]+side*94.,cars[0][1]];
        }
        cars
    }

    pub fn open_map(&mut self, land: &dyn Land) {
        if !self.is_open_world() || self.is_walking() { return }
        if !self.can_guide_car() || land.built().is_none() {
            return self.all_trips(land);
        }
        let mut signs = Vec::new();
        for (id,at,best) in self.stage_starts() {
            signs.push(Place { name: id.replace('-', " ").to_uppercase(), icon: Icon::Flag, at, rally: Some(id), raid_part: None, best });
        }
        if self.strip.present() {
            signs.push(Place { name: crate::words::STRIP.into(), icon: Icon::Lights, at: super::strip::lane(0,0.).0,
                rally: None, raid_part: None, best: self.stages.records.quickest(super::strip::RECORD).map(|t| f64::from(t)*guns_core::DT) });
        }
        if let Some(at) = self.kart_line() {
            signs.push(Place { name: crate::words::KARTS.into(), icon: Icon::Kart, at, rally: None, raid_part: None, best: self.stages.records.quickest(super::karting::RECORD).map(|t| f64::from(t)*guns_core::DT) });
        }
        if let Some(at) = self.derby_line() {
            let best = self.derby.as_ref().and_then(|d| d.best).map(|(_, ticks)| f64::from(ticks) * guns_core::DT);
            signs.push(Place { name: crate::words::DERBY.into(), icon: Icon::Quad, at, rally: None, raid_part: None, best });
        }
        let mut add = |name: &str, icon, at| signs.push(Place { name: name.into(), icon, at, rally: None, raid_part: None, best: None });
        if self.strip.present() { add(crate::words::SLED,Icon::Snowmobile,super::bowl::ROAD); }
        if self.strip.present() { add(crate::words::ROUGH,Icon::Rocks,super::rough::LINE[0]); }
        if self.strip.present() && self.sky.snowy() { add(crate::words::PLOUGH,Icon::Plough,[-36709.,-24668.5]); }
        for door in doors::DOORS { add(door.name,Icon::Skis,door.at); }
        add("ANCHORAGE",Icon::City,highway::SPINE[0].0);
        add("PORTAGE LAKE",Icon::Lake,highway::PORTAGE_SPUR[2].0);
        add("HARBOUR",Icon::Boat,Craft::Launch.berth());
        if let Some(strip) = land.runway() {
            let p = strip.point(0.,0.);
            add("AIRFIELD",Icon::Jet,[p.x,p.z]);
        }
        if self.explore.raid_unlocked {
            for (i, stage) in crate::raid::Stage::ALL_PARTS.iter().enumerate() {
                signs.push(Place {
                    name: stage.map_name().into(),
                    icon: Icon::Helicopter,
                    at: stage.map_at(),
                    rally: None,
                    raid_part: Some(i),
                    best: self.explore.raid_part_best[i],
                });
            }
        }
        signs.retain(|p| (-48000. ..=24000.).contains(&p.at[0]) && (-62000. ..=60000.).contains(&p.at[1]));
        let near = |p: &Place| distance(self.here(),p.at);
        let Some(lit) = (0..signs.len()).min_by(|&a,&b| near(&signs[a]).total_cmp(&near(&signs[b]))) else { return };
        self.cancel_planner(MapView::Full);
        let view = View::of(self.everybody());
        self.explore.places = Some(Places { signs, lit, view, relief: self.country(land,view), readers: Default::default() });
        self.hands.rest();
    }

    /// The picture of the country, drawn once for the whole drive unless the view or the season is another.
    fn country(&mut self, land: &dyn Land, view: View) -> Arc<Photo> {
        let snowy = self.sky.snowy();
        if let Some(kept) = self.explore.country.as_ref().filter(|c| c.view == view && c.snowy == snowy) { return kept.photo.clone() }
        let photo = survey(land,view,snowy);
        self.explore.country = Some(Country { view, snowy, photo: photo.clone() });
        photo
    }

    fn travel(&mut self, place: &Place, seat: usize, now: bool, land: &dyn Land) {
        if let Some(part) = place.raid_part {
            self.explore.launch_raid_part = Some(part);
            self.cancel_planner(MapView::Mini);
            return;
        }
        let Some(built) = land.built() else { return };
        let roads = &built.roads;
        let target = place.at;
        let strip = place.name == crate::words::STRIP;
        let kart = place.name == crate::words::KARTS;
        let derby = place.name == crate::words::DERBY;
        let plan = |from| if kart { super::karting::guide(roads,from) } else if derby { self.derby.as_ref().and_then(|d| d.course.guide(roads, from)) } else if strip { super::strip::guide(roads,from) } else { Navigation::plan(roads,from,target) };
        let from = if now && seat == 1 {
            let Some(c) = self.companion() else { return };
            [c.car.pos.x,c.car.pos.z]
        } else { self.here() };
        let route = plan(from);
        if now {
            let approach = strip.then(|| super::strip::lane(seat,-70.))
                .or_else(|| place.rally.and_then(|id| self.stage_approach(id,70.,land))).or_else(|| {
                let path = &route.as_ref()?.path;
                let pair = path.windows(2).rev().find(|p| distance(p[0],*path.last().unwrap()) >= 45.)?;
                Some((pair[0],atan2(pair[1][0]-pair[0][0],pair[1][1]-pair[0][1])))
            }).or_else(|| {
                let spot = roads.nearest_drivable(target,0.,12000.)?;
                Some(roads.along(spot.way,spot.along-35.))
            });
            let Some((at,h)) = approach else { return };
            self.drop_stage(seat);
            let mut about = self.about();
            if seat == 0 {
                self.reset_driver(0,at,h,land);
                let mut car = cars::set_down(&self.car,self.which,land,&about,&[]);
                car.charge = self.car.charge;
                self.put(car);
                self.explore.navigation = None;
            } else if let Some(c) = self.world.as_mut().and_then(|w| w.companion.as_deref_mut()) {
                about.push(super::car_solid(&self.car));
                let start = super::Companion::at(c.which,at,h,land);
                let charge = c.car.charge;
                c.car = cars::set_down(&start.car,c.which,land,&about,&[]);
                c.car.charge = charge;
                c.settled(land,0.);
                c.hands.rest();
                c.cut = true;
                self.explore.second_route = None;
            }
            self.explore.fade_in = 0.35;
        } else {
            // A jump moves only the driver who asked. A guide belongs to both drivers.
            self.explore.navigation = route;
            self.explore.second_route = self.companion().filter(|c| c.person().is_none())
                .and_then(|c| plan([c.car.pos.x,c.car.pos.z]));
        }
        self.cancel_planner(MapView::Mini);
    }

    pub(crate) fn place_input(&mut self, hands: [Option<DeviceInput>;2], wide: f32, land: &dyn Land) {
        let Some(page) = &mut self.explore.places else { return };
        let moves: [_;2] = std::array::from_fn(|i| page.readers[i].read(&hands[i].unwrap_or_default()));
        let pressed = |i: usize| moves[i] != crate::menu::Presses::default()
            || hands[i].is_some_and(|d| d.pressed & button::X != 0 || d.keys_pressed & key::TAB != 0);
        let seat = atlas::map_driver(pressed(0),pressed(1));
        if seat == 2 { return }
        let d = &hands[seat].unwrap();
        let movement = moves[seat];
        let touch = Device::from_u32(d.device) == Device::Touch;
        let tap = touch && d.pressed & button::A != 0;
        let hit = |i| tap && crate::glass::under(&foot(wide,i),wide,d);
        if d.keys_pressed & (key::ESCAPE | key::TAB) != 0 || d.pressed & (button::B | button::MENU) != 0 || hit(2) {
            self.cancel_planner(MapView::Mini);
            return
        }
        let now = hit(1) || d.keys_pressed & key::SPACE != 0 || d.pressed & (button::PLAY_PAUSE | button::X) != 0;
        let drive = hit(0) || d.keys_pressed & key::ENTER != 0 || !touch && d.pressed & (button::CLICK | button::A) != 0;
        let view = page.view;
        let cars = self.map_cars(view,wide);
        let Some(page) = &mut self.explore.places else { return };
        if now || drive {
            let place = page.signs[page.lit].clone();
            return self.travel(&place,seat,now,land)
        }
        let points = page.layout(wide,&cars);
        if tap {
            let p = [(1.+d.touch[0])*wide*0.5,(1.-d.touch[1])*540.];
            if let Some(i) = points.iter().position(|&q| gap(p,q) <= 56.*56.) { page.lit = i; }
        }
        for (pressed,axis,dir) in [(movement.left,0,-1.),(movement.right,0,1.),
            (movement.up,1,-1.),(movement.down,1,1.)] {
            if pressed {
                page.lit = step(&points,page.lit,axis,dir);
                break
            }
        }
    }
}

fn foot(wide: f32, i: usize) -> [f32;4] {
    let span = (wide*0.9).min(1530.);
    let x = (wide-span)*0.5;
    let stops = [0.43,0.67,0.865,1.];
    [x+span*stops[i],904.,x+span*stops[i+1],1026.]
}

fn disc(o: &mut Overlay, [x,y]: Pixel, r: f32, ink: [f32;4]) {
    o.panel([x-r,y-r],[2.*r,2.*r],r,ink);
}

pub(super) fn draw(o: &mut Overlay, w: &Wheels, page: &Places) {
    let wide = o.width;
    o.panel([0.;2],[wide,1080.],0.,DARK);
    let Some(world) = &w.world else { return };
    let (view, snowy, edge) = (page.view, w.sky.snowy(), [wide * SIDE, wide * (1. - SIDE)]);
    // One size to both sides of the middle: a narrow page shows a part of it, and has more country above and below.
    let high = view.tall as f32 * view.scale(wide);
    let across = high * COLUMNS as f32 / ROWS as f32;
    let (left,top) = (wide * 0.5 - across * 0.5, (TOP + FOOT) * 0.5 - high * 0.5);
    let [a,b] = [left,left + across].map(|x| x.clamp(edge[0],edge[1]));
    o.photo([a,top,b,top + high], [(a - left) / across,0.,(b - left) / across,1.], &page.relief);
    let inside = |[x,y]: Pixel| (edge[0]..=edge[1]).contains(&x) && (TOP..=FOOT).contains(&y);
    // A road is dark on snow and light on grass.
    let road = if snowy { [0.02,0.035,0.07,0.9] } else { [0.95,0.95,0.85,0.83] };
    for &[a,b] in &world.relief.roads {
        let (a,b) = (view.project(wide,a),view.project(wide,b));
        if inside(a) && inside(b) { o.line(a,b,if snowy { 3.6 } else { 2.4 },road); }
    }
    if w.strip.present() {
        for (i, site) in super::jumps::SITES.iter().enumerate() {
            let at = view.project(wide, site.at);
            if inside(at) {
                let won = w.jumps.records[i] > 0;
                disc(o, at, 22., DARK);
                disc(o, at, 19., if won { GOLD } else { WHITE });
                disc(o, at, 16., DARK);
                sheet::icon(o, Icon::Jump, [at[0] - 12., at[1] - 12.], 24., if won { GOLD } else { WHITE });
            }
        }
    }
    let cars = w.map_cars(view,wide);
    let points = page.layout(wide,&cars);
    for (p,&q) in page.signs.iter().zip(&points) {
        let at = view.within(wide,p.at,0.);
        o.line(at,q,7.,DARK);
        o.line(at,q,3.,WHITE);
        disc(o,at,6.,WHITE);
    }
    for (i,(p,&q)) in page.signs.iter().zip(&points).enumerate() {
        let lit = i == page.lit;
        disc(o,q,55.,DARK);
        disc(o,q,51.,if lit { GOLD } else { WHITE });
        if !lit { disc(o,q,46.,DARK); }
        sheet::icon(o,p.icon,[q[0]-33.,q[1]-33.],66.,if lit { DARK } else { WHITE });
        let (x,y) = DiscoveryMap::cell_of(p.at);
        if p.best.is_some() || w.explore.map.is_explored(x,y) {
            let at = [q[0]+35.,q[1]-35.];
            disc(o,at,14.,DARK);
            disc(o,at,10.,GOLD);
        }
    }
    for (i,&q) in cars.iter().enumerate().rev() {
        disc(o,q,44.,DARK);
        disc(o,q,39.,if i == 0 { [0.04,0.82,1.,1.] } else { [1.,0.38,0.14,1.] });
        sheet::icon(o,Icon::Car,[q[0]-30.,q[1]-30.],60.,DARK);
    }
    let p = &page.signs[page.lit];
    let left = (wide-(wide*0.9).min(1530.))*0.5;
    let right = wide-left;
    sheet::card(o,[left,904.],[right-left,122.]);
    sheet::icon(o,p.icon,[left+16.,937.],56.,GOLD);
    let mut label = format!("{}   {:.1} MI",p.name,distance(w.here(),p.at)/1609.344);
    if let Some(t) = p.best { label += &format!("   {}",atlas::clock((t/guns_core::DT).round() as u32)); }
    let size = ((foot(wide,0)[0]-left-92.)/Overlay::text_width(&label,1.)).clamp(24.,36.);
    o.text(&label,[left+80.,965.+size*0.38],Align::Left,size,WHITE);
    let keys = match w.device {
        Device::Remote => ["RING","PLAY"], Device::Pad => ["A","X"], Device::Touch => ["",""], _ => ["ENTER","SPACE"],
    };
    let titles = if p.raid_part.is_some() { ["FLY","FLY"] } else { ["DRIVE THERE","GO NOW"] };
    let count = if p.raid_part.is_some() { 1 } else { 2 };
    for (i,title) in titles[..count].iter().enumerate() {
        let [x,y,r,b] = foot(wide,i);
        if w.device == Device::Touch { sheet::touch(o,[x+4.,y+4.,r-4.,b-4.]); }
        let dx = if keys[i].is_empty() { 0. } else { sheet::cap(o,[x+14.,941.],1.2,keys[i],false)+10. };
        let size = ((r-x-dx-42.)/Overlay::text_width(title,1.)).clamp(24.,30.);
        o.text(title,[(x+r+dx)*0.5,965.+size*0.38],Align::Middle,size,WHITE);
    }
    sheet::icon(o,Icon::Back,[right-(right-foot(wide,2)[0])*0.5-24.,941.],48.,WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use guns_render::guns_world::{Ground,Pack,roads::Roads,towns::Towns};
    use std::sync::{Arc,LazyLock};

    static LAND: LazyLock<crate::Terrain> = LazyLock::new(|| {
        let read = |file| std::fs::read(format!("{}/../../assets/world/{file}",env!("CARGO_MANIFEST_DIR"))).unwrap();
        let ground = Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap();
        crate::Terrain::new(Arc::new(ground),Some(Arc::new(Towns::read(&read("alaska.gwt")).unwrap())))
            .with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())))
    });

    #[test]
    fn a_kerb_car_stops_a_truck_and_a_walker_until_driven_away() {
        use super::super::{Person,Target};
        use guns_core::{V3,v3};
        let land = &*LAND;
        let parked = land.built().unwrap().kerb[0];
        let [x,z] = parked.at;
        let centre = v3(x,0.,z);
        let forward = V3::from_heading(parked.heading,0.);
        let start = centre-forward*10.;
        let mut w = Wheels::open_world(land);
        let drive = |w: &mut Wheels| {
            w.stand([start.x,start.z],parked.heading,land);
            w.car.vel = forward*10.;
            for _ in 0..180 { w.tick(land,None,&[]); }
            (w.car.pos-centre).dot(forward)
        };
        assert!(drive(&mut w)< -2.);
        assert!(w.car.speed()<1.);
        let mut walker = Person::at([start.x,start.z],parked.heading,land);
        for _ in 0..480 { walker.tick([forward.x,forward.z],&w.near,&[],land,None); }
        assert!(((walker.pos-centre).dot(forward)+2.67).abs()<0.1);
        w.stand([start.x,start.z],parked.heading,land);
        w.board(0,Target::Lot(parked.at,parked.heading),land,&DeviceInput::default());
        assert!(w.car.att.forward().dot(forward)>0.99);
        assert!(!w.near.solids.iter().any(|s| s.at==parked.at));
        w.world.as_mut().unwrap().fleet.clear();
        assert!(drive(&mut w)>2.);
    }

    #[test]
    fn both_drivers_can_find_the_rough_track_and_leave_it_by_map() {
        let mut w=Wheels::free_drive(&*LAND,None);
        w.add_second_player(&*LAND);
        w.open_map(&*LAND);
        let page=w.explore.places.as_ref().unwrap();
        let track=page.signs.iter().position(|p| p.name==crate::words::ROUGH).unwrap();
        for wide in [1440.,1920.,2337.] {
            for sign in &page.signs {
                let cars=[w.here(),sign.at].map(|at| page.view.within(wide,at,44.));
                let points=page.layout(wide,&cars);
                for (i,&p) in points.iter().enumerate() {
                    assert!(cars.iter().all(|&q| gap(p,q)>=99.*99.));
                    assert!(points[..i].iter().all(|&q| gap(p,q)>=110.*110.));
                    let mut seen=vec![i];
                    let mut n=0;
                    while n<seen.len() {
                        for (axis,d) in [(0,1.),(0,-1.),(1,1.),(1,-1.)] {
                            let next=step(&points,seen[n],axis,d);
                            if !seen.contains(&next) { seen.push(next); }
                        }
                        n+=1;
                    }
                    assert!(seen.contains(&track));
                    if i==track { assert_eq!(seen.len(),points.len()); }
                }
            }
        }
    }

    #[test]
    fn ring_reaches_every_sign_from_every_other_without_covering_a_car() {
        let mut w = Wheels::free_drive(&*LAND,None);
        w.add_second_player(&*LAND);
        w.open_map(&*LAND);
        let page = w.explore.places.as_ref().unwrap();
        assert_eq!(page.signs.iter().filter(|p| p.rally.is_some()).count(),6);
        assert!((11..=18).contains(&page.signs.len()));
        for wide in [1440.,1920.,2337.] {
            for sign in &page.signs {
                let cars = [w.here(),sign.at].map(|at| page.view.within(wide,at,44.));
                let points = page.layout(wide,&cars);
                for (i,&p) in points.iter().enumerate() {
                    assert!(cars.iter().all(|&q| gap(p,q) >= 99.*99.));
                    assert!(points[..i].iter().all(|&q| gap(p,q) >= 110.*110.));
                    let mut seen = vec![i];
                    let mut n = 0;
                    while n < seen.len() {
                        for (axis,d) in [(0,1.),(0,-1.),(1,1.),(1,-1.)] {
                            let next = step(&points,seen[n],axis,d);
                            if !seen.contains(&next) { seen.push(next); }
                        }
                        n += 1;
                    }
                    assert_eq!(seen.len(),points.len());
                }
            }
        }
    }

    fn tap([x,y]: Pixel) -> DeviceInput {
        DeviceInput { device: Device::Touch as u32, pressed: button::A, touch: [x/960.-1.,1.-y/540.], ..Default::default() }
    }

    #[test]
    fn either_driver_can_select_and_one_press_guides_both_or_stands_the_same_car() {
        for device in [Device::Keyboard,Device::Pad,Device::Remote,Device::Touch] {
            let mut w = Wheels::free_drive(&*LAND,None);
            w.add_second_player(&*LAND);
            w.car.vel = w.car.att.forward()*8.;
            let before = (w.car.pos,w.car.vel,w.which);
            let input = |keys,buttons,remote,at| match device {
                Device::Keyboard => DeviceInput { device: device as u32, keys_pressed: keys, ..Default::default() },
                Device::Touch => tap(at),
                _ => DeviceInput { device: device as u32, pressed: if device == Device::Remote { remote } else { buttons }, ..Default::default() },
            };
            let guest = w.companion().unwrap();
            let other = (guest.car.pos,guest.which);
            for now in [false,true] {
                w.open_map(&*LAND);
                let page = w.explore.places.as_ref().unwrap();
                let first = page.lit;
                let points = page.layout(1920.,&w.map_cars(page.view,1920.));
                let next = step(&points,first,1,-1.);
                assert_ne!(first,next);
                let mut party = [None;super::super::PLACES];
                party[0] = Some(DeviceInput::default());
                party[1] = Some(input(key::UP,button::UP,button::UP,points[next]));
                w.read_all(&party,1920.,None,&*LAND,guns_core::DT);
                assert_eq!(w.explore.places.as_ref().unwrap().lit,next);
                let drive = input(key::ENTER,button::A,button::CLICK,[1150.,960.]);
                let go = input(key::SPACE,button::X,button::PLAY_PAUSE,[1380.,960.]);
                if now { party[1] = Some(go); } else { party[0] = Some(drive); party[1] = Some(go); }
                w.read_all(&party,1920.,None,&*LAND,guns_core::DT);
                assert_eq!(w.explore.map_view,MapView::Mini);
                if now {
                    assert_eq!(before,(w.car.pos,w.car.vel,w.which));
                    let guest = w.companion().unwrap();
                    assert!((guest.car.pos-other.0).length() > 100.);
                    assert_eq!(guest.which,other.1);
                    assert_eq!(guest.car.speed(),0.);
                    w.open_map(&*LAND);
                    party[0] = Some(go);
                    party[1] = None;
                    w.read_all(&party,1920.,None,&*LAND,guns_core::DT);
                    assert!((w.car.pos-before.0).length() > 100.);
                    assert_eq!(w.which,before.2);
                    assert_eq!(w.car.speed(),0.);
                } else {
                    assert_eq!(before,(w.car.pos,w.car.vel,w.which));
                    assert!(w.road_distances().iter().all(Option::is_some));
                }
            }
        }
    }

    /// A kilometre to the north is as long on the page as one to the east, and a car in the far north is on the map.
    #[test]
    fn the_country_has_its_own_shape_on_every_page() {
        for wide in [499.,1440.,1920.,2337.] {
            for view in [NEAR,ALL] {
                let [o,e,n] = [[0.,0.],[10_000.,0.],[0.,10_000.]].map(|d: Point| view.project(wide,[view.middle[0]+d[0],view.middle[1]+d[1]]));
                assert!(((e[0]-o[0]) - (o[1]-n[1])).abs() < 0.01);
            }
        }
        let mut w = Wheels::free_drive(&*LAND,None);
        for z in [-25_000.,51_000.] {
            w.car.pos.z = z;
            w.open_map(&*LAND);
            let view = w.explore.places.as_ref().unwrap().view;
            let [_,y] = view.project(1920.,w.here());
            assert!((TOP..=FOOT).contains(&y),"{z}");
        }
    }

    #[test]
    #[ignore = "a stopwatch, to be read"]
    fn how_long_the_map_takes_to_open() {
        for view in [NEAR,ALL] {
            let start = std::time::Instant::now();
            for _ in 0..10 { std::hint::black_box(survey(&*LAND,view,true)); }
            println!("{:.1} ms",start.elapsed().as_secs_f64()*100.);
        }
    }

    #[test]
    fn every_destination_has_a_road_from_free_drive() {
        let mut w = Wheels::free_drive(&*LAND,None);
        w.open_map(&*LAND);
        for p in &w.explore.places.clone().unwrap().signs {
            w.travel(p,0,false,&*LAND);
            assert!(w.guide_end().is_some(),"{}",p.name);
        }
    }

    #[test]
    fn pause_map_and_all_trips_are_distinct_on_every_hand() {
        use crate::{App,Go};
        for device in [Device::Pad,Device::Remote,Device::Keyboard,Device::Touch] {
            for name in ["map","all trips"] {
                let mut app = App::new(Box::new(LAND.clone()),b"begun yes\nover alaska-drive\n",false);
                app.set_shape((1920,1080));
                if device == Device::Touch {
                    app.set_glass(Some(crate::glass::Glass { tall: 390., edges: [0.;4] }));
                }
                let rest = DeviceInput { device: device as u32, pads: 2,
                    touching: if device == Device::Remote { crate::remote::TURNED } else { 0 }, ..Default::default() };
                app.advance(0.,&rest);
                app.fly_to(Go::Drive,&rest);
                let mut t = 0.;
                let mut frame = |app: &mut App, input| {
                    t += 1./60.;
                    app.advance_all(t,&[guns_core::Held { id:1, model:1, input }]);
                };
                for _ in 0..24 { frame(&mut app,rest); }
                let mut press = |app: &mut App, hand: DeviceInput| {
                    frame(app,hand);
                    for _ in 0..5 { frame(app,rest); }
                };
                let menu = match device {
                    Device::Touch => DeviceInput { pressed:button::A, buttons:button::A, touch:[-0.92,0.86],..rest },
                    Device::Keyboard => DeviceInput { keys_pressed:key::ESCAPE,keys:key::ESCAPE,..rest },
                    _ => DeviceInput { pressed:button::MENU,buttons:button::MENU,..rest },
                };
                press(&mut app,menu);
                assert_eq!(app.page(),crate::Page::Paused,"{device:?}");
                if device == Device::Touch {
                    for touch in app.taps(name) { press(&mut app,DeviceInput { pressed: button::A,buttons:button::A,touch,..rest }); }
                } else {
                    for step in app.way(name) {
                        let b = if device == Device::Remote && step.is_choose() { button::CLICK } else { step.button() };
                        let hand = if device == Device::Keyboard {
                            DeviceInput { keys: step.key(),keys_pressed: step.key(),..rest }
                        } else { DeviceInput { buttons:b,pressed:b,..rest } };
                        press(&mut app,hand);
                    }
                }
                let w = app.driving().unwrap();
                assert_eq!(w.explore.map_view,MapView::Full,"{device:?} {name}");
                assert_eq!(w.explore.places.is_some(),name == "map","{device:?} {name}");
                if let Some(page) = &w.explore.places {
                    let i = (page.lit+1)%page.signs.len();
                    let [x,y] = tap(page.layout(1920.,&w.map_cars(page.view,1920.))[i]).touch;
                    assert!(app.map_click(x,y));
                    assert_eq!(app.driving().unwrap().explore.places.as_ref().unwrap().lit,i);
                }
            }
        }
    }
}
