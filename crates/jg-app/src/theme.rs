//! The Jam Goblin theme on top of GPUI Kit's theme system, in light and dark.
//! The colours come from the theme-token table in `docs/art/style.md`, read at build time.

use std::borrow::Cow;
use std::rc::Rc;

use gpui_kit::App;
use gpui_kit::component::theme::{Theme, ThemeConfig};
use serde::Deserialize as _;

use crate::assets::Fonts;

const STYLE: &str = include_str!("../../../docs/art/style.md");
pub const FONT: &str = "Inter";

/// The TOML block under "## 5. Theme tokens".
fn tokens() -> toml::Table {
    let section = &STYLE[STYLE
        .find("## 5. Theme tokens")
        .expect("style.md has the theme tokens")..];
    let start = section.find("```toml\n").expect("a toml block") + "```toml\n".len();
    let end = start + section[start..].find("```").expect("the end of the block");
    section[start..end]
        .parse()
        .expect("the theme tokens are valid TOML")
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

/// Registers the bundled font and both themes, then follows the system appearance.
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
        eprintln!("jamgoblin: cannot load the bundled font: {error}");
    }
    let table = tokens();
    let theme_tokens = table["theme"].as_table().expect("a [theme] table");
    let light = config(
        "light",
        theme_tokens["light"].as_table().expect("theme.light"),
    );
    let dark = config("dark", theme_tokens["dark"].as_table().expect("theme.dark"));
    let theme = Theme::global_mut(cx);
    theme.light_theme = Rc::new(light);
    theme.dark_theme = Rc::new(dark);
    let appearance = cx.window_appearance();
    Theme::change(appearance, None, cx);
}

#[cfg(test)]
mod tests {
    #[test]
    fn style_md_gives_both_themes() {
        let table = super::tokens();
        for mode in ["light", "dark"] {
            let tokens = table["theme"][mode].as_table().unwrap();
            super::config(mode, tokens);
        }
    }
}
