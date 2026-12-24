//! Files built into the app with `rust-embed`.

use rust_embed::Embed;

/// The crew, cut by `tools/art/crew.py`.
#[derive(Embed)]
#[folder = "assets/crew/"]
pub struct Crew;

#[derive(Embed)]
#[folder = "assets/fonts/"]
pub struct Fonts;
