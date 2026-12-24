//! The Jam Goblin theme on top of GPUI Kit's theme system, in light and dark.
//! The colours come from the tables in `docs/art/style.md`, read at build time.

use std::borrow::Cow;
use std::rc::Rc;

use gpui_kit::component::theme::{Theme, ThemeConfig, ThemeMode};
use gpui_kit::{App, Global, Rgba};
use serde::Deserialize;

use crate::app_settings::Light;
use crate::assets::Fonts;

const STYLE: &str = include_str!("../../../docs/art/style.md");
pub const FONT: &str = "Figtree";
/// Names and titles.
pub const TITLE_FONT: &str = "Bagel Fat One";

/// The colours of `views/kit`, by day or by night. `docs/art/style.md` says what each one is for.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Look {
    pub wall: Rgba,
    #[serde(rename = "wall-2")]
    pub wall_2: Rgba,
    #[serde(rename = "wall-3")]
    pub wall_3: Rgba,
    pub panel: Rgba,
    pub cloth: Rgba,
    pub stitch: Rgba,
    pub field: Rgba,
    pub line: Rgba,
    pub shade: Rgba,
    pub text: Rgba,
    pub soft: Rgba,
    pub jam: Rgba,
    pub jam_text: Rgba,
    pub mint: Rgba,
    pub twine: Rgba,
    pub wood: Rgba,
    #[serde(rename = "wood-2")]
    pub wood_2: Rgba,
    pub dash: Rgba,
    pub glass: Rgba,
}

/// Dark plum, the same by day and by night: the outline of the drawings, and text on mint.
pub const INK: Rgba = colour(0x25_10_15);
/// The edge of what comes from the studio and stands in a game.
pub const CREAM: Rgba = colour(0xff_f6_ec);

const fn colour(hex: u32) -> Rgba {
    let [_, r, g, b] = hex.to_be_bytes();
    Rgba {
        r: r as f32 / 255.,
        g: g as f32 / 255.,
        b: b as f32 / 255.,
        a: 1.,
    }
}

struct Looks {
    day: Look,
    night: Look,
}

impl Global for Looks {}

impl Look {
    pub fn of(cx: &App) -> Self {
        let looks = cx.global::<Looks>();
        if Theme::global(cx).mode.is_dark() {
            looks.night
        } else {
            looks.day
        }
    }
}

fn look(mode: &str, tables: &toml::Table) -> Look {
    let tokens = tables["look"][mode].clone();
    Look::deserialize(tokens).unwrap_or_else(|error| panic!("style.md, look.{mode}: {error}"))
}

/// The TOML blocks under "## 5. Theme tokens".
fn tokens() -> toml::Table {
    let start = STYLE
        .find("## 5. Theme tokens")
        .expect("style.md has the theme tokens");
    let blocks: String = STYLE[start..]
        .split("```toml\n")
        .skip(1)
        .filter_map(|block| block.split("```").next())
        .collect();
    blocks.parse().expect("the theme tokens are valid TOML")
}

/// Theme-token name to GPUI Kit colour names.
const COLOURS: &[(&str, &[&str])] = &[
    (
        "bg",
        &[
            "background",
            "title_bar.background",
            "tab_bar.background",
            "sidebar.background",
        ],
    ),
    (
        "surface",
        &[
            "popover.background",
            "list.background",
            "table.background",
            "tab.active.background",
            "button.background",
        ],
    ),
    (
        "surface-2",
        &[
            "muted.background",
            "secondary.background",
            "list.hover.background",
            "table.head.background",
            "button.hover.background",
        ],
    ),
    (
        "border",
        &[
            "border",
            "button.active.background",
            "sidebar.border",
            "secondary.hover.background",
            "table.row.border",
            "title_bar.border",
        ],
    ),
    (
        "text",
        &[
            "foreground",
            "popover.foreground",
            "secondary.foreground",
            "sidebar.foreground",
            "accent.foreground",
            "sidebar.accent.foreground",
            "warning.foreground",
            "tab.active.foreground",
        ],
    ),
    (
        "text-muted",
        &[
            "muted.foreground",
            "tab.foreground",
            "table.head.foreground",
        ],
    ),
    ("control-edge", &["input.border"]),
    ("control-off", &["switch.background"]),
    ("control-knob", &["switch.thumb.background"]),
    (
        "primary",
        &[
            "primary.background",
            "primary.hover.background",
            "primary.active.background",
            "sidebar.primary.background",
            "button.primary.background",
            "progress.bar.background",
            "success.background",
        ],
    ),
    (
        "on-primary",
        &[
            "primary.foreground",
            "sidebar.primary.foreground",
            "button.primary.foreground",
            "success.foreground",
        ],
    ),
    (
        "primary-soft",
        &[
            "accent.background",
            "sidebar.accent.background",
            "list.active.background",
            "selection.background",
        ],
    ),
    ("accent", &["danger.background", "link"]),
    ("on-accent", &["danger.foreground"]),
    ("highlight", &["warning.background"]),
    ("focus", &["ring"]),
];

fn config(mode: &str, tokens: &toml::Table) -> ThemeConfig {
    let mut colours = toml::Table::new();
    for (token, names) in COLOURS {
        let value = tokens
            .get(*token)
            .unwrap_or_else(|| panic!("style.md has no {mode} token {token}"));
        for name in *names {
            colours.insert((*name).to_owned(), value.clone());
        }
    }
    let mut config = toml::Table::new();
    config.insert("name".into(), format!("Jam Goblin {mode}").into());
    config.insert("mode".into(), mode.into());
    config.insert("font.family".into(), FONT.into());
    config.insert("colors".into(), colours.into());
    ThemeConfig::deserialize(toml::Value::Table(config)).expect("a valid theme config")
}

/// Registers the bundled fonts and both themes.
///
/// # Panics
///
/// If `docs/art/style.md` has no valid theme tokens, which the tests rule out.
pub fn init(cx: &mut App) {
    let fonts = Fonts::iter()
        .filter(|name| name.ends_with(".ttf"))
        .filter_map(|name| Fonts::get(&name))
        .map(|file| Cow::Owned(file.data.into_owned()))
        .collect();
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        eprintln!("jamgoblin: cannot load the bundled fonts: {error}");
    }
    let table = tokens();
    cx.set_global(Looks {
        day: look("day", &table),
        night: look("night", &table),
    });
    let theme_tokens = table["theme"].as_table().expect("a [theme] table");
    let light = config(
        "light",
        theme_tokens["light"].as_table().expect("theme.light"),
    );
    let dark = config("dark", theme_tokens["dark"].as_table().expect("theme.dark"));
    let theme = Theme::global_mut(cx);
    theme.light_theme = Rc::new(light);
    theme.dark_theme = Rc::new(dark);
    set_light(Light::Computer, cx);
}

/// Day or night, as the director wants it.
pub fn set_light(light: Light, cx: &mut App) {
    let mode = match light {
        Light::Computer => cx.window_appearance().into(),
        Light::Day => ThemeMode::Light,
        Light::Night => ThemeMode::Dark,
    };
    Theme::change(mode, None, cx);
}

#[cfg(test)]
mod tests {
    use gpui_kit::Rgba;

    use super::{INK, look, tokens};

    fn contrast(a: Rgba, b: Rgba) -> f32 {
        let light = |colour: Rgba| {
            let part = |c: f32| {
                if c <= 0.040_45 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * part(colour.r) + 0.7152 * part(colour.g) + 0.0722 * part(colour.b) + 0.05
        };
        let (a, b) = (light(a), light(b));
        a.max(b) / a.min(b)
    }

    #[test]
    fn every_text_can_be_read() {
        let table = tokens();
        let white = Rgba::try_from("#ffffff").unwrap();
        for mode in ["day", "night"] {
            let look = look(mode, &table);
            let grounds = [
                look.wall,
                look.wall_2,
                look.wall_3,
                look.panel,
                look.cloth,
                look.field,
            ];
            let on_grounds = [look.text, look.soft, look.jam_text]
                .into_iter()
                .flat_map(|text| grounds.map(|ground| (text, ground)));
            let on_colours = [(white, look.jam), (INK, look.mint), (INK, look.twine)];
            for (text, ground) in on_grounds.chain(on_colours) {
                let contrast = contrast(text, ground);
                assert!(
                    contrast >= 4.495,
                    "{mode}: {text:?} on {ground:?}: {contrast}"
                );
            }
        }
        for mode in ["light", "dark"] {
            let token =
                |name: &str| Rgba::try_from(table["theme"][mode][name].as_str().unwrap()).unwrap();
            for text in ["text", "text-muted", "primary", "accent"] {
                for ground in ["bg", "surface"] {
                    let contrast = contrast(token(text), token(ground));
                    assert!(contrast >= 4.495, "{mode}: {text} on {ground}: {contrast}");
                }
            }
        }
    }

    #[test]
    fn style_md_gives_both_themes() {
        let table = tokens();
        for mode in ["light", "dark"] {
            let tokens = table["theme"][mode].as_table().unwrap();
            super::config(mode, tokens);
        }
    }
}
