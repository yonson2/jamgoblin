//! Files built into the app with `rust-embed`.

use rust_embed::Embed;

#[derive(Embed)]
#[folder = "assets/studio/"]
pub struct Studio;

/// The crew, cut by `tools/art/crew.py`.
#[derive(Embed)]
#[folder = "assets/crew/"]
pub struct Crew;

#[derive(Embed)]
#[folder = "assets/fonts/"]
pub struct Fonts;

gpui_kit::assets::icon_assets!(
    Icons,
    [
        House,
        MessageSquare,
        SquareKanban,
        Image,
        ShieldCheck,
        Clock,
        Lock,
        Circle,
        Users,
        Signpost,
        ListChecks,
        Shield,
        Plug,
        Music
    ]
);

/// The GPUI Kit component icons, and the few extra icons the app draws.
pub struct AppAssets;

impl gpui_kit::AssetSource for AppAssets {
    fn load(&self, path: &str) -> gpui_kit::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        match Icons.load(path)? {
            Some(bytes) => Ok(Some(bytes)),
            None => gpui_kit::assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> gpui_kit::Result<Vec<gpui_kit::SharedString>> {
        let mut names = Icons.list(path)?;
        names.extend(gpui_kit::assets::Assets.list(path)?);
        names.sort();
        names.dedup();
        Ok(names)
    }
}
