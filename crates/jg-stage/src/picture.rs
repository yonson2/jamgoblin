//! What the game sends: pictures and states.

use std::io;

use tokio::io::{AsyncBufRead, AsyncReadExt as _};

const PICTURE: [u8; 4] = *b"JGF1";
const STATE: [u8; 4] = *b"JGS1";
/// The names of the things, or a state.
const MAX_TEXT: u32 = 1 << 20;

/// One step of the game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// The steps since the game started.
    pub step: u32,
    pub size: (u32, u32),
    /// The number of the run: 0 before the first one.
    pub run: u32,
    /// The step in the run: 0 outside a run.
    pub run_step: u32,
    pub things: Vec<Thing>,
    /// Rows of BGRA.
    pub pixels: Vec<u8>,
}

/// Something in the picture that has a name, and its box in pixels. A part of it can be outside the
/// picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thing {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

pub enum Answer {
    Picture(Picture),
    State(String),
}

/// The next answer. Anything else that the game prints is skipped.
pub async fn read_answer(
    reader: &mut (impl AsyncBufRead + Unpin),
    size: (u32, u32),
) -> io::Result<Answer> {
    let mut mark = [0; 4];
    loop {
        mark.rotate_left(1);
        mark[3] = reader.read_u8().await?;
        if mark == STATE {
            return Ok(Answer::State(read_text(reader).await?));
        }
        if mark == PICTURE {
            break;
        }
    }
    let step = reader.read_u32_le().await?;
    let sent = (reader.read_u32_le().await?, reader.read_u32_le().await?);
    if sent != size {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("a picture of {sent:?}, not of {size:?}"),
        ));
    }
    let run = reader.read_u32_le().await?;
    let run_step = reader.read_u32_le().await?;
    let things = read_text(reader).await?;
    let mut pixels = vec![0; size.0 as usize * size.1 as usize * 4];
    reader.read_exact(&mut pixels).await?;
    Ok(Answer::Picture(Picture {
        step,
        size,
        run,
        run_step,
        things: things.lines().filter_map(parse_thing).collect(),
        pixels,
    }))
}

async fn read_text(reader: &mut (impl AsyncBufRead + Unpin)) -> io::Result<String> {
    let length = reader.read_u32_le().await?;
    if length > MAX_TEXT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("a text of {length} bytes"),
        ));
    }
    let mut bytes = vec![0; length as usize];
    reader.read_exact(&mut bytes).await?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// `<name><TAB><x> <y> <width> <height>`.
fn parse_thing(line: &str) -> Option<Thing> {
    let (name, numbers) = line.split_once('\t')?;
    let mut numbers = numbers.split(' ').map(|number| number.parse().ok());
    let mut next = || numbers.next().flatten();
    Some(Thing {
        name: name.to_owned(),
        x: next()?,
        y: next()?,
        width: next()?,
        height: next()?,
    })
}
