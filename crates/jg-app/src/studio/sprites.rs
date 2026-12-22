//! The studio art: `assets/studio/manifest.toml`, the room and the pictures that do not move.

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::{RenderImage, Window};
use serde::Deserialize;

use crate::assets::Studio;
use crate::models::project::CharacterState;

pub const MANIFEST: &str = "manifest.toml";
/// The side of a sprite square, in pixels. It fills `display_size` in the room.
pub const SPRITE: f32 = 384.;
/// The height of a footstool picture against its width.
pub const STOOL: f32 = 7. / 6.;
const NIGHT: [u16; 3] = [184, 191, 218];

#[derive(Clone, Debug, Deserialize)]
pub struct Manifest {
    pub room: Room,
    pub character: Vec<CharacterSpec>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Room {
    /// The layout size in room pixels: anchors use these units. A layer can have more pixels (2x).
    pub width: u16,
    pub height: u16,
    pub layers: Vec<Layer>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Layer {
    pub file: String,
    pub night: Option<String>,
    pub width: u16,
    pub height: u16,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CharacterSpec {
    /// A department.
    pub id: String,
    /// Points.
    pub display_size: f32,
    /// The centre of the feet, in room pixels.
    pub anchor: [f32; 2],
    #[serde(rename = "loop")]
    pub loops: Vec<LoopSpec>,
}

/// A clip, `<character>/<state>.ivf`.
#[derive(Clone, Debug, Deserialize)]
pub struct LoopSpec {
    /// A `CharacterState`, or `mood`, `go`, `home` or `visit-<host>`.
    pub state: String,
    pub frames: usize,
    pub fps: u64,
    /// The part of the sprite square that the pictures show, in sprite pixels. The shadow goes below the square.
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// Bottom centre for a loop at a workstation.
    pub anchor: Option<[f32; 2]>,
    /// Bottom centre in each frame, when the character moves through the room.
    #[serde(default)]
    pub path: Vec<[f32; 2]>,
    /// Frames of a loop with the pose of the first frame. Another clip can start there.
    #[serde(default)]
    pub exits: Vec<usize>,
}

impl LoopSpec {
    pub fn visit_host(&self) -> Option<&str> {
        self.state.strip_prefix("visit-")
    }

    pub fn file(&self, character: &str) -> String {
        format!("{character}/{}.ivf", self.state)
    }
}

impl CharacterSpec {
    pub fn loop_spec(&self, state: CharacterState) -> Option<&LoopSpec> {
        self.clip(state.as_str()).map(|index| &self.loops[index])
    }

    pub fn clip(&self, state: &str) -> Option<usize> {
        self.loops.iter().position(|spec| spec.state == state)
    }

    /// The bottom centre of the sprite square in the room, in one frame of a clip.
    pub fn anchor(&self, clip: usize, frame: usize) -> [f32; 2] {
        let clip = &self.loops[clip];
        let step = clip.path.get(frame).copied();
        step.or(clip.anchor).unwrap_or(self.anchor)
    }

    /// Where a picture of a clip goes: left, top, width and height in room pixels.
    pub fn place(&self, clip: usize, [x, y]: [f32; 2]) -> [f32; 4] {
        let clip = &self.loops[clip];
        let scale = self.display_size / SPRITE;
        [
            x - self.display_size / 2. + clip.x * scale,
            y - self.display_size + clip.y * scale,
            clip.width * scale,
            clip.height * scale,
        ]
    }
}

impl Manifest {
    pub fn parse(text: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(text)
    }

    /// The built-in manifest.
    ///
    /// # Panics
    ///
    /// If the built-in manifest is missing or broken, which `tests/sprite_budget.rs` rules out.
    pub fn load() -> Self {
        let file = Studio::get(MANIFEST).expect("assets/studio/manifest.toml is built in");
        Self::parse(&String::from_utf8_lossy(&file.data)).expect("the studio manifest is valid")
    }

    pub fn character(&self, id: &str) -> Option<&CharacterSpec> {
        self.character.iter().find(|spec| spec.id == id)
    }
}

/// Decodes one built-in PNG into GPUI's BGRA image.
pub fn decode(path: &str) -> Option<Arc<RenderImage>> {
    decode_png(&Studio::get(path)?.data)
}

/// PNG bytes to an image GPUI can draw (BGRA).
pub fn decode_png(bytes: &[u8]) -> Option<Arc<RenderImage>> {
    lit_png(bytes, [256; 3])
}

fn lit_png(bytes: &[u8], light: [u16; 3]) -> Option<Arc<RenderImage>> {
    let mut rgba = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .ok()?
        .into_rgba8();
    for pixel in rgba.pixels_mut() {
        if light != [256; 3] && pixel[3] != 0 {
            for (channel, gain) in pixel.0.iter_mut().zip(light) {
                *channel = ((u16::from(*channel) * gain) >> 8) as u8;
            }
        }
        pixel.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(rgba)])))
}

/// A decoded frame of a clip to an image GPUI can draw.
pub fn image(frame: jg_clip::Frame) -> Option<Arc<RenderImage>> {
    let pixels = image::RgbaImage::from_raw(frame.width, frame.height, frame.bgra)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])))
}

/// The first frame of a clip, for a still picture.
pub fn still(character: &str, clip: &LoopSpec, light: [u16; 3]) -> Option<Arc<RenderImage>> {
    image(jg_clip::first(
        &Studio::get(&clip.file(character))?.data,
        light,
    )?)
}

/// The room and the things in it that do not move.
pub struct SpriteStore {
    pub manifest: Manifest,
    pub candle: Arc<RenderImage>,
    pub puff: Arc<RenderImage>,
    pub stools: HashMap<String, Arc<RenderImage>>,
    poses: HashMap<String, Arc<RenderImage>>,
    room: Vec<Arc<RenderImage>>,
    dark: Option<bool>,
}

impl SpriteStore {
    /// # Panics
    ///
    /// If the built-in candle glow or steam is missing or invalid.
    pub fn new(manifest: Manifest) -> Self {
        Self {
            manifest,
            candle: decode("room/candle.png").expect("studio candle glow"),
            puff: decode("room/puff.png").expect("studio steam"),
            stools: HashMap::new(),
            poses: HashMap::new(),
            room: Vec::new(),
            dark: None,
        }
    }

    /// Keep a single decoded room even when the system appearance changes.
    pub fn room(&mut self, dark: bool, window: &mut Window) -> &[Arc<RenderImage>] {
        if self.dark != Some(dark) {
            for image in self
                .room
                .drain(..)
                .chain(self.stools.drain().map(|(_, image)| image))
                .chain(self.poses.drain().map(|(_, image)| image))
            {
                let _ = window.drop_image(image);
            }
            for layer in &self.manifest.room.layers {
                let path = if dark {
                    layer.night.as_ref().unwrap_or(&layer.file)
                } else {
                    &layer.file
                };
                self.room.extend(decode(path));
            }
            for id in ["story", "audio", "qa"] {
                let light = if dark { NIGHT } else { [256; 3] };
                if let Some(image) = Studio::get(&format!("{id}/stool.png"))
                    .and_then(|file| lit_png(&file.data, light))
                {
                    self.stools.insert(id.to_owned(), image);
                }
            }
            self.dark = Some(dark);
        }
        &self.room
    }

    /// The first idle pose of a character, for a studio that does not move.
    pub fn pose(&mut self, character: &str) -> Option<Arc<RenderImage>> {
        if !self.poses.contains_key(character) {
            let idle = self
                .manifest
                .character(character)?
                .loop_spec(CharacterState::Idle)?;
            let image = still(character, idle, self.light(character))?;
            self.poses.insert(character.to_owned(), image);
        }
        self.poses.get(character).cloned()
    }

    /// The light on a character. The candle and rug lights are warmer than the window and monitor.
    pub fn light(&self, character: &str) -> [u16; 3] {
        match (self.dark, character) {
            (Some(true), "story" | "producer") => [239, 201, 184],
            (Some(true), "code") => [202, 216, 239],
            (Some(true), _) => NIGHT,
            _ => [256; 3],
        }
    }
}
