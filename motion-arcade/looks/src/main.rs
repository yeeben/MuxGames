//! Draws the mockups in this folder, each at 1600 by 1000, with the app's own
//! renderer: the solid things are shapes in `scenes/*.wgsl`, made into
//! pictures the way a game's sheets are (`arcade_sdk::art`), and the numbers,
//! bars, glows and letters over them are ordinary `Shapes` calls. So nothing
//! here is beyond what a game could draw. A theme that has been built is gone
//! from here: its scene is in the game's own folder now. The pictures of those
//! in `new` are the mockups they were built from.
//!
//! Where a game shows the camera picture, `scenes/room.wgsl` stands in for it
//! and goes through the same path as the real one. Run it from this folder
//! with `./make.sh`, or `./make.sh hurdles-rooftops` for one of them.

mod looks;

use arcade_sdk::Shapes;
use arcade_sdk::art::{Art, Cell};
use motion_arcade::capture::CamFrame;
use motion_arcade::render::{CamRect, Renderer};
use std::path::Path;

pub const W: u32 = 1600;
pub const H: u32 = 1000;

/// One mockup.
pub struct Look {
    pub id: &'static str,
    /// Which cast of children stands in the camera picture (`SCENE` in
    /// `room.wgsl`), and how brightly it is drawn behind everything, if it is.
    pub room: Option<(u32, Option<f32>)>,
    /// The scene's shader in `scenes`, if it has one, and its pictures.
    pub scene: Option<(&'static str, (u32, u32), &'static [Cell])>,
    pub draw: fn(&mut Shapes, Option<&'static Art>),
}

/// A picture that fills the screen.
pub const FULL: Cell = Cell::picture(0, 0, W, H);

pub fn sheet(name: &'static str, first: &str, size: (u32, u32), cells: &'static [Cell]) -> Result<&'static Art, String> {
    let read = |name: &str| std::fs::read_to_string(format!("scenes/{name}.wgsl")).map_err(|e| format!("scenes/{name}.wgsl: {e}"));
    let text: &'static str = Box::leak(format!("{first}\n{}\n{}", read("common")?, read(name)?).into_boxed_str());
    Ok(Box::leak(Box::new(Art::scene(name, text, size, cells))))
}

fn render(renderer: &mut Renderer, look: &Look) -> Result<Vec<u8>, String> {
    let (w, h) = (W as f32, H as f32);
    let mut camera = None;
    if let Some((cast, brightness)) = look.room {
        let art = sheet("room", &format!("const SCENE = {cast};"), (W, H), &[FULL])?;
        let mut g = Shapes::new(w, h);
        g.sprite(art, 0, w / 2.0, h / 2.0, w / 2.0, h / 2.0, 0.0, [1.0; 4]);
        let seen = renderer.draw_offscreen(&g)?;
        // The camera sees it the other way round, in blue, green, red order.
        let data = seen.chunks_exact(W as usize * 4).flat_map(|row| row.chunks_exact(4).rev().flat_map(|p| [p[2], p[1], p[0], 255])).collect();
        renderer.upload_camera(&CamFrame { width: W, height: H, stride: W * 4, data });
        camera = Some((CamRect::fill(w, h, w / h), brightness));
    }
    let art = look.scene.map(|(name, size, cells)| sheet(name, "", size, cells)).transpose()?;
    let mut g = Shapes::new(w, h);
    (look.draw)(&mut g, art);
    let pixels = renderer.draw_offscreen_over(camera, &g)?;
    match renderer.wrong_sheet() {
        Some(wrong) => Err(wrong.into()),
        None => Ok(pixels),
    }
}

/// Writes a picture as a BMP, which `make.sh` turns into a PNG.
fn save(path: &Path, pixels: &[u8]) -> std::io::Result<()> {
    let mut out = Vec::with_capacity(54 + pixels.len());
    out.extend(b"BM");
    out.extend((54 + pixels.len() as u32).to_le_bytes());
    out.extend([0u8; 4]);
    out.extend(54u32.to_le_bytes());
    out.extend(40u32.to_le_bytes());
    out.extend(W.to_le_bytes());
    out.extend((-(H as i32)).to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(32u16.to_le_bytes());
    out.extend([0u8; 24]);
    out.extend(pixels.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]));
    std::fs::write(path, out)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let folder = args.next().expect("The folder to write to comes first.");
    let wanted: Vec<String> = args.collect();
    let mut failed = false;
    for look in looks::all().iter().filter(|look| wanted.is_empty() || wanted.iter().any(|name| name == look.id)) {
        let start = std::time::Instant::now();
        // A new one each time, so that a mistake in one scene is its own.
        let drawn = Renderer::offscreen(W, H).and_then(|mut renderer| {
            renderer.set_sheet_samples(4);
            render(&mut renderer, look)
        });
        match drawn.and_then(|pixels| save(&Path::new(&folder).join(format!("{}.bmp", look.id)), &pixels).map_err(|e| e.to_string())) {
            Ok(()) => println!("{} in {:.1} s", look.id, start.elapsed().as_secs_f32()),
            Err(wrong) => {
                eprintln!("{}: {wrong}", look.id);
                failed = true;
            }
        }
    }
    if failed {
        std::process::exit(1);
    }
}
