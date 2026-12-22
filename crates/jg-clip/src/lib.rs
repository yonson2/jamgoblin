//! Plays the studio clips of `tools/art/install_sprites.py`: AV1 at 4:4:4 in an IVF file, with the colour in the
//! top half of the picture and the transparency in the bottom half. Only the first frame is a key frame.

use std::borrow::Cow;
use std::sync::mpsc::{Receiver, sync_channel};

use re_rav1d::dav1d::{Decoder, Picture, PlanarImageComponent as Plane, Settings};

/// Frames that wait for the screen, decoded ahead.
const AHEAD: usize = 3;

/// One frame: BGRA pixels, not premultiplied.
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

/// Where a clip starts, how it looks and what comes after its last frame.
#[derive(Clone, Copy, Debug)]
pub struct Play {
    /// The first frame to show.
    pub from: usize,
    /// After the last frame comes the first one again.
    pub repeat: bool,
    /// The gain of red, green and blue, 256 for no change.
    pub light: [u16; 3],
}

/// Decodes a clip on its own thread. The thread waits when it is a few frames ahead, and ends with the receiver.
/// The channel closes after the last frame, or at a frame that is not valid.
pub fn play(file: Cow<'static, [u8]>, play: Play) -> Receiver<Frame> {
    let (sender, receiver) = sync_channel(AHEAD);
    std::thread::spawn(move || {
        let mut skip = play.from;
        loop {
            let Some(mut decoder) = decoder() else { return };
            for packet in packets(&file) {
                let Some(picture) = decode(&mut decoder, packet) else {
                    return;
                };
                if skip > 0 {
                    skip -= 1;
                } else if sender.send(paint(&picture, play.light)).is_err() {
                    return;
                }
            }
            if !play.repeat {
                return;
            }
        }
    });
    receiver
}

/// The first frame of a clip.
pub fn first(file: &[u8], light: [u16; 3]) -> Option<Frame> {
    let picture = decode(&mut decoder()?, packets(file).next()?)?;
    Some(paint(&picture, light))
}

fn decoder() -> Option<Decoder> {
    let mut settings = Settings::new();
    settings.set_n_threads(1);
    settings.set_max_frame_delay(1);
    Decoder::with_settings(&settings).ok()
}

/// The clips have one picture in each packet.
fn decode(decoder: &mut Decoder, packet: &[u8]) -> Option<Picture> {
    decoder.send_data(packet.to_vec(), None, None, None).ok()?;
    decoder.get_picture().ok()
}

/// The packets of an IVF file: a 32-byte header, then a length, a time and the data of each packet.
fn packets(file: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut rest = file.get(32..).unwrap_or_default();
    std::iter::from_fn(move || {
        let (length, _) = rest.split_first_chunk::<4>()?;
        let length = usize::try_from(u32::from_le_bytes(*length)).ok()?;
        let packet = rest.get(12..12 + length)?;
        rest = &rest[12 + length..];
        Some(packet)
    })
}

/// BT.709 at full range to BGRA, with the light of the room.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn paint(picture: &Picture, light: [u16; 3]) -> Frame {
    let (width, height) = (picture.width() as usize, picture.height() as usize / 2);
    let [y, u, v] = [Plane::Y, Plane::U, Plane::V].map(|plane| picture.plane(plane));
    let (step, chroma) = (
        picture.stride(Plane::Y) as usize,
        picture.stride(Plane::U) as usize,
    );
    let light = light.map(i32::from);
    let shade = |value: i32, gain: i32| (((value >> 16).clamp(0, 255) * gain) >> 8) as u8;
    let mut bgra = vec![0; width * height * 4];
    for (row, line) in bgra.chunks_exact_mut(width * 4).enumerate() {
        let colour = &y[row * step..][..width];
        let alpha = &y[(row + height) * step..][..width];
        let (blue, red) = (&u[row * chroma..][..width], &v[row * chroma..][..width]);
        let pixels = line.as_chunks_mut::<4>().0.iter_mut();
        for ((((pixel, &y), &a), &cb), &cr) in pixels.zip(colour).zip(alpha).zip(blue).zip(red) {
            let (cb, cr) = (i32::from(cb) - 128, i32::from(cr) - 128);
            let grey = i32::from(y) * 65536 + 32768;
            *pixel = [
                shade(grey + 121_609 * cb, light[2]),
                shade(grey - 12_276 * cb - 30_679 * cr, light[1]),
                shade(grey + 103_206 * cr, light[0]),
                a,
            ];
        }
    }
    Frame {
        width: picture.width(),
        height: picture.height() / 2,
        bgra,
    }
}

#[cfg(test)]
mod tests {
    use super::{Play, first, play};

    const LIGHT: [u16; 3] = [256; 3];

    fn clip() -> Vec<u8> {
        let assets = concat!(env!("CARGO_MANIFEST_DIR"), "/../jg-app/assets/studio");
        std::fs::read(format!("{assets}/producer/go.ivf")).unwrap()
    }

    fn frames(from: usize, repeat: bool, count: usize) -> Vec<Vec<u8>> {
        let settings = Play {
            from,
            repeat,
            light: LIGHT,
        };
        let frames = play(clip().into(), settings);
        frames.iter().take(count).map(|frame| frame.bgra).collect()
    }

    #[test]
    fn a_trip_ends_and_a_loop_starts_again() {
        let whole = frames(0, false, usize::MAX);
        let length = u32::from_le_bytes(clip()[24..28].try_into().unwrap()) as usize;
        assert_eq!(whole.len(), length);
        assert!(whole[0] != whole[length / 2]);
        assert!(whole[0] == first(&clip(), LIGHT).unwrap().bgra);

        let part = frames(length - 2, true, 3);
        assert!(part[0] == whole[length - 2]);
        assert!(part[2] == whole[0]);
    }

    #[test]
    fn a_picture_has_a_figure_and_a_clear_background() {
        let day = first(&clip(), LIGHT).unwrap();
        assert_eq!(day.bgra.len(), (day.width * day.height * 4) as usize);
        assert_eq!(day.bgra[3], 0);
        let solid = day.bgra.as_chunks::<4>().0.iter().filter(|p| p[3] == 255);
        assert!(solid.count() > 10_000);

        let night = first(&clip(), [128, 256, 256]).unwrap();
        for (day, night) in day
            .bgra
            .as_chunks::<4>()
            .0
            .iter()
            .zip(night.bgra.as_chunks::<4>().0)
        {
            assert_eq!(night, &[day[0], day[1], day[2] / 2, day[3]]);
        }
    }

    #[test]
    fn a_broken_file_gives_no_picture() {
        assert!(first(b"DKIF", LIGHT).is_none());
        let mut cut = clip();
        cut.truncate(100);
        assert!(first(&cut, LIGHT).is_none());
    }
}
