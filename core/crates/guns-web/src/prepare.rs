//! The slow work, for a thread that no picture is waiting for. See apps/web/worker.js.

use crate::failed;
use guns_app::{sky, weather};
use guns_render::guns_world::Map;
use guns_render::land::arrive::hand_over;
use guns_render::{CloudField, Grid};
use guns_render::models::flat;
use guns_render::models::textures::Picture;
use js_sys::{Array, Function, Uint8Array};
use wasm_bindgen::prelude::*;

/// Work the land out from a map's number, its terrain, or a draft of it, and its roads and towns, which may be
/// empty. Every part is given to `ready` with its number, for `Game.landPart`, as soon as it is done, and is not
/// kept: whole, the land is some 300 MB, and here it would be there twice. Returns what was built, for
/// `Game.landLaid`, which is empty where nothing is.
#[wasm_bindgen]
pub fn prepare_land(map: u32, world: &[u8], roads: &[u8], towns: &[u8], ready: &Function) -> Result<Uint8Array, JsError> {
    let mut deaf = false;
    let built = (!roads.is_empty()).then_some([roads, towns]);
    let laid = hand_over(world, built, sky(numbered(map)?).light().sun, |which, bytes| {
        deaf |= ready.call2(&JsValue::NULL, &(which as u32).into(), &Uint8Array::from(bytes)).is_err();
    })
    .map_err(failed)?;
    if deaf { Err(failed("nobody took the land")) } else { Ok(Uint8Array::from(&laid.map_or(Vec::new(), |l| l.to_bytes())[..])) }
}

/// Grow the clouds, for `Game.clouds`: how far every point is from one, finely and then coarsely, and the
/// height of the tallest.
#[wasm_bindgen]
pub fn prepare_clouds(large: bool, map: u32) -> Result<Array, JsError> {
    let field = CloudField::grow(&weather(numbered(map)?), Grid::of(crate::quality(large)));
    Ok([&field.hull[..], &field.room, &field.top.to_le_bytes()].into_iter().map(Uint8Array::from).collect())
}

fn numbered(map: u32) -> Result<&'static Map, JsError> {
    Map::numbered(map).ok_or_else(|| failed("there is no such map"))
}

/// Unpack the two pictures of a skin and work out their smaller sizes. Returns colour, then detail.
#[wasm_bindgen]
pub fn prepare_skin(color: &[u8], planes: &[u8]) -> Result<Array, JsError> {
    Ok(skin(color, planes)?.iter().map(|b| Uint8Array::from(&b[..])).collect())
}

/// `color` is an ordinary picture. `planes` holds the five other values of each texel as five grey
/// pictures, one above another: roughness, the bumps' two slopes, hollows and metal. Kept apart, none
/// of them is blurred into the next, as it would be if they were packed as colours.
pub fn skin(color: &[u8], planes: &[u8]) -> Result<[Vec<u8>; 2], JsError> {
    let (width, height, color) = unpack(color)?;
    let (across, down, planes) = unpack(planes)?;
    if (across, down) != (width, 5 * height) {
        return Err(failed("the two pictures of a skin do not match"));
    }
    let texels = (width * height) as usize;
    let plane = |k: usize, i: usize| planes[k * texels + i][0];
    let color = (0..texels).map(|i| [color[i][0], color[i][1], color[i][2], plane(0, i)]).collect();
    let detail = (0..texels).map(|i| [plane(1, i), plane(2, i), plane(3, i), plane(4, i)]).collect();
    flat::flatten(Picture { width, height, texels: color }, Picture { width, height, texels: detail }).map_err(failed)
}

/// Width, height and red, green, blue.
fn unpack(file: &[u8]) -> Result<(u32, u32, Vec<[u8; 3]>), JsError> {
    let mut decoder = image_webp::WebPDecoder::new(std::io::Cursor::new(file)).map_err(failed)?;
    let (width, height) = decoder.dimensions();
    if decoder.has_alpha() {
        return Err(failed("a picture with an alpha channel, which none should have"));
    }
    let mut data = vec![0; decoder.output_buffer_size().ok_or_else(|| failed("a picture too large to read"))?];
    decoder.read_image(&mut data).map_err(failed)?;
    Ok((width, height, data.as_chunks::<3>().0.to_vec()))
}
