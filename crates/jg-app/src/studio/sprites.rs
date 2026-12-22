//! The studio art: `assets/studio/manifest.toml` and the frames it lists, decoded only when shown.

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::{RenderImage, Window};
use serde::Deserialize;

use crate::assets::Studio;
use crate::models::project::CharacterState;

pub const MANIFEST: &str = "manifest.toml";

#[derive(Clone, Debug, Deserialize)]
pub struct Manifest {
    pub decoded_budget_mib: u64,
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

#[derive(Clone, Debug, Deserialize)]
pub struct LoopSpec {
    pub state: String,
    /// Optional bottom centre for a loop at a workstation.
    pub anchor: Option<[f32; 2]>,
    #[serde(default)]
    pub path: Vec<[f32; 2]>,
    pub frames: u32,
    pub fps: u32,
    pub width: u32,
    pub height: u32,
    /// Frames that have a blink version, `<state>/blink-NN.png`. A blink cycle shows them instead.
    #[serde(default)]
    pub blink: Vec<u32>,
}

impl LoopSpec {
    pub fn visit_host(&self) -> Option<&str> {
        self.state.strip_prefix("visit-")
    }

    pub fn decoded_bytes(&self) -> u64 {
        let frames = u64::from(self.frames) + self.blink.len() as u64;
        frames * u64::from(self.width) * u64::from(self.height) * 4
    }

    fn cached_bytes(&self) -> u64 {
        if self.visit_host().is_some() {
            u64::from(self.width) * u64::from(self.height) * 4
        } else {
            self.decoded_bytes()
        }
    }

    /// The index in `SpriteStore::frame` of a frame, in a blink cycle or not.
    pub fn index(&self, frame: u32, blink: bool) -> usize {
        let position = self.blink.iter().position(|&index| index == frame);
        match position {
            Some(position) if blink => self.frames as usize + position,
            _ => frame as usize,
        }
    }
}

impl CharacterSpec {
    pub fn loop_spec(&self, state: CharacterState) -> Option<&LoopSpec> {
        self.loops.iter().find(|spec| spec.state == state.as_str())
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

    /// Design file 41: the current loop of every character (the largest, as the worst case),
    /// plus one next loop (the largest of all), plus the room layers.
    pub fn worst_case_bytes(&self) -> u64 {
        let largest = |spec: &CharacterSpec| {
            spec.loops
                .iter()
                .map(LoopSpec::cached_bytes)
                .max()
                .unwrap_or(0)
        };
        let current: u64 = self.character.iter().map(largest).sum();
        let next = self.character.iter().map(largest).max().unwrap_or(0);
        let room: u64 = self
            .room
            .layers
            .iter()
            .map(|layer| u64::from(layer.width) * u64::from(layer.height) * 4)
            .sum();
        let lights = (168 * 68 + 144 * 144) * 4;
        let stools = 3 * 192 * 192 * 4;
        let previews = 2 * 160 * 160 * 4;
        current + next + room + lights + stools + previews
    }

    pub fn budget_bytes(&self) -> u64 {
        self.decoded_budget_mib * 1024 * 1024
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

struct LoadedLoop {
    name: String,
    frames: HashMap<usize, Arc<RenderImage>>,
}

/// Keeps the decoded frames of the loops in use, and frees a loop when it is released.
pub struct SpriteStore {
    pub manifest: Manifest,
    pub shadow: Arc<RenderImage>,
    pub candle: Arc<RenderImage>,
    pub stools: HashMap<String, Arc<RenderImage>>,
    loops: HashMap<String, LoadedLoop>,
    room: Vec<Arc<RenderImage>>,
    dark: Option<bool>,
}

impl SpriteStore {
    /// # Panics
    ///
    /// If either of the built-in lighting masks is missing or invalid.
    pub fn new(manifest: Manifest) -> Self {
        Self {
            manifest,
            shadow: decode("room/shadow.png").expect("studio contact shadow"),
            candle: decode("room/candle.png").expect("studio candle glow"),
            loops: HashMap::new(),
            stools: HashMap::new(),
            room: Vec::new(),
            dark: None,
        }
    }

    /// Keep a single decoded room even when the system appearance changes.
    pub fn room(&mut self, dark: bool, window: &mut Window) -> &[Arc<RenderImage>] {
        if self.dark != Some(dark) {
            for frame in self
                .loops
                .drain()
                .flat_map(|(_, loaded)| loaded.frames.into_values())
                .chain(self.stools.drain().map(|(_, image)| image))
            {
                let _ = window.drop_image(frame);
            }
            for image in self.room.drain(..) {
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
                let light = if dark { [184, 191, 218] } else { [256; 3] };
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

    /// Release the old pose before loading its replacement, including a walk.
    pub fn frame(
        &mut self,
        character: &str,
        spec: &LoopSpec,
        index: usize,
        window: &mut Window,
    ) -> Option<Arc<RenderImage>> {
        if self
            .loops
            .get(character)
            .is_some_and(|loaded| loaded.name != spec.state)
            && let Some(old) = self.loops.remove(character)
        {
            for frame in old.frames.into_values() {
                let _ = window.drop_image(frame);
            }
        }
        // The candle and rug lights are warmer than the window and monitor.
        let light = match (self.dark, character) {
            (Some(true), "story" | "producer") => [239, 201, 184],
            (Some(true), "code") => [202, 216, 239],
            (Some(true), _) => [184, 191, 218],
            _ => [256; 3],
        };
        let loaded = self
            .loops
            .entry(character.to_owned())
            .or_insert_with(|| LoadedLoop {
                name: spec.state.clone(),
                frames: HashMap::new(),
            });
        // Only decode the requested frame. A state change must not block on 14 PNGs.
        if let Some(frame) = loaded.frames.get(&index) {
            return Some(frame.clone());
        }
        // Visits play once, so only the current frame needs to stay resident.
        if spec.visit_host().is_some() {
            for (_, image) in loaded.frames.drain() {
                let _ = window.drop_image(image);
            }
        }
        let name = if index < spec.frames as usize {
            format!("{index:02}.png")
        } else {
            format!(
                "blink-{:02}.png",
                spec.blink.get(index - spec.frames as usize)?
            )
        };
        let path = format!("{character}/{}/{name}", spec.state);
        let frame = lit_png(&Studio::get(&path)?.data, light)?;
        loaded.frames.insert(index, frame.clone());
        Some(frame)
    }
}
