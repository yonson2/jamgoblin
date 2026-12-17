//! Files built into the app with `rust-embed`.

use rust_embed::Embed;

#[derive(Embed)]
#[folder = "assets/studio/"]
pub struct Studio;

#[derive(Embed)]
#[folder = "assets/fonts/"]
pub struct Fonts;
