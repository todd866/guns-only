//! Going to another country while the game goes on: its land is made ready on a thread of its own, and changed
//! for the old behind a moment of white. For the apps, which have every map in a folder; the web page loads
//! itself again.

use crate::app::App;
use crate::assets::{FILES, RUNWAY_LAMPS, World};
use crate::land::Terrain;
use crate::when::weather_over;
use guns_core::V3;
use guns_render::guns_world::Map;
use guns_render::land::Laid;
use guns_render::land::arrive::{Arrival, Prepared};
use guns_render::{CloudField, Grid, Renderer};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

/// All that can be done before the change.
struct Packed {
    world: World,
    scenery: Vec<u8>,
    land: Prepared,
    laid: Option<Laid>,
    clouds: CloudField,
}

struct Going {
    to: &'static Map,
    coming: Receiver<Result<Packed, String>>,
    here: Option<Packed>,
}

/// Knows where the maps are, and brings in the one the player asks for.
pub struct Traveller {
    folder: PathBuf,
    going: Option<Going>,
}

impl Traveller {
    pub fn new(folder: &Path) -> Traveller {
        Traveller { folder: folder.to_owned(), going: None }
    }

    /// Once before every picture.
    pub fn go_on(&mut self, app: &mut App, renderer: &mut Renderer) {
        let Some(to) = app.journey() else {
            // Never started, or they thought better of it.
            self.going = None;
            return;
        };
        let going = match &mut self.going {
            Some(going) if going.to == to => going,
            going => going.insert(set_off(&self.folder, to, app.conditions_over(to).sun, renderer.cloud_grid())),
        };
        if going.here.is_none() {
            match going.coming.try_recv() {
                Ok(Ok(packed)) => going.here = Some(packed),
                Ok(Err(why)) => return self.fail(app, &why),
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => return self.fail(app, "whoever was packing has gone"),
            }
        }
        if app.veil()
            && let Some(packed) = going.here.take()
        {
            self.going = None;
            if let Err(why) = change(packed, app, renderer) {
                self.fail(app, &why);
            }
        }
    }

    fn fail(&mut self, app: &mut App, why: &str) {
        log::error!("the journey ended: {why}");
        self.going = None;
        app.journey_failed();
    }
}

fn set_off(folder: &Path, to: &'static Map, sun: V3, grid: Grid) -> Going {
    log::info!("on the way to {}", to.name);
    let (send, coming) = channel();
    let folder = folder.to_owned();
    std::thread::spawn(move || {
        // Nobody listens any more if the player has changed their mind.
        let _ = send.send(pack(&folder, to, sun, grid));
    });
    Going { to, coming, here: None }
}

fn pack(folder: &Path, to: &'static Map, sun: V3, grid: Grid) -> Result<Packed, String> {
    let world = World::read(folder, to)?;
    let scenery = std::fs::read(folder.join(FILES[0])).map_err(|e| format!("{}: {e}", FILES[0]))?;
    let land = Prepared::new(&world.terrain, sun).map_err(|e| e.to_string())?;
    let laid = world.built().map(|b| land.lay(b)).transpose().map_err(|e| e.to_string())?;
    Ok(Packed { clouds: CloudField::grow(&weather_over(to), grid), world, scenery, land, laid })
}

fn change(packed: Packed, app: &mut App, renderer: &mut Renderer) -> Result<(), String> {
    let Packed { world, scenery, land, laid, clouds } = packed;
    let arrival = Arrival::whole(&renderer.gpu, land);
    renderer.land.settle(&renderer.gpu, arrival, &scenery, world.built().zip(laid)).map_err(|e| e.to_string())?;
    renderer.land.season.lamps = RUNWAY_LAMPS;
    renderer.give_clouds(&clouds);
    let ground = Terrain::of(&renderer.land).ok_or("the land has no ground")?;
    app.land_arrives(Box::new(ground));
    app.bring_to_life(&renderer.land);
    log::info!("arrived in {}", world.map.name);
    Ok(())
}
