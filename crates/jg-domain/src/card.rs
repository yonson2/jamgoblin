//! `.jamgoblin/game-card.toml`: the game in six lines, as the producer understood it and as the
//! director agreed to it.

use serde::{Deserialize, Serialize};

use crate::check::CheckFailure;
use crate::common::{RelPath, TomlWriter, field_error, parse_toml};

pub const GAME_CARD: &str = ".jamgoblin/game-card.toml";
pub const MAX_NAME: usize = 24;
pub const MAX_LINE: usize = 120;
pub const MAX_COLOURS: usize = 5;

word_enum!(
    /// A line that the director can change without an agent.
    CardLine {
        Name = "name",
        YouAre = "you_are",
        YouDo = "you_do",
        YouWin = "you_win",
        ItFeels = "it_feels",
        YouPlayIt = "you_play_it",
    }
);

impl CardLine {
    pub const ALL: [Self; 6] = [
        Self::Name,
        Self::YouAre,
        Self::YouDo,
        Self::YouWin,
        Self::ItFeels,
        Self::YouPlayIt,
    ];

    pub fn max(self) -> usize {
        if self == Self::Name {
            MAX_NAME
        } else {
            MAX_LINE
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameCard {
    pub name: String,
    pub you_are: String,
    pub you_do: String,
    pub you_win: String,
    pub it_feels: String,
    pub you_play_it: String,
    /// The colours of the jar, `#rrggbb`.
    #[serde(default)]
    pub colours: Vec<String>,
}

impl GameCard {
    pub fn line(&self, line: CardLine) -> &str {
        match line {
            CardLine::Name => &self.name,
            CardLine::YouAre => &self.you_are,
            CardLine::YouDo => &self.you_do,
            CardLine::YouWin => &self.you_win,
            CardLine::ItFeels => &self.it_feels,
            CardLine::YouPlayIt => &self.you_play_it,
        }
    }

    pub fn line_mut(&mut self, line: CardLine) -> &mut String {
        match line {
            CardLine::Name => &mut self.name,
            CardLine::YouAre => &mut self.you_are,
            CardLine::YouDo => &mut self.you_do,
            CardLine::YouWin => &mut self.you_win,
            CardLine::ItFeels => &mut self.it_feels,
            CardLine::YouPlayIt => &mut self.you_play_it,
        }
    }

    /// Removes the space around each line, then checks the card. The problem is in plain words.
    pub fn tidy(mut self) -> Result<Self, String> {
        for line in CardLine::ALL {
            let text = self.line_mut(line);
            *text = text.trim().to_owned();
            if text.is_empty() || text.contains('\n') || text.chars().count() > line.max() {
                return Err(format!(
                    "{line}: must be one line of 1 to {} characters",
                    line.max()
                ));
            }
        }
        if self.colours.len() > MAX_COLOURS || !self.colours.iter().all(|colour| is_colour(colour))
        {
            return Err(format!(
                "colours: give at most {MAX_COLOURS}, each like #ff8a5c"
            ));
        }
        Ok(self)
    }
}

fn is_colour(text: &str) -> bool {
    text.strip_prefix('#')
        .is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

pub fn parse_card(path: &RelPath, text: &str) -> Result<GameCard, CheckFailure> {
    let card: GameCard = parse_toml(path, text, 1)?;
    card.tidy()
        .map_err(|problem| field_error(path, "the card", problem))
}

pub fn write_card(card: &GameCard) -> String {
    let mut text = TomlWriter::default();
    for line in CardLine::ALL {
        text.str(line.as_str(), card.line(line));
    }
    text.list("colours", &card.colours).finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card() -> GameCard {
        GameCard {
            name: "Comet Post".into(),
            you_are: "A little rocket with a \"mail\" bag".into(),
            you_do: "Hold to fly. Let go to drift.".into(),
            you_win: "Each planet gets its parcel".into(),
            it_feels: "Slow, cosy".into(),
            you_play_it: "On a phone, with one finger".into(),
            colours: vec!["#1d1b4c".into(), "#ff8a5c".into()],
        }
    }

    #[test]
    fn a_card_is_the_same_after_a_write_and_a_read() {
        let path = RelPath::new(GAME_CARD);
        assert_eq!(parse_card(&path, &write_card(&card())), Ok(card()));
        let plain = GameCard {
            colours: Vec::new(),
            ..card()
        };
        assert_eq!(parse_card(&path, &write_card(&plain)), Ok(plain));
        assert!(parse_card(&path, "name = \"Only this\"").is_err());
    }

    #[test]
    fn each_line_is_short_and_each_colour_is_a_colour() {
        let with = |change: fn(&mut GameCard)| {
            let mut card = card();
            change(&mut card);
            card.tidy()
        };
        assert_eq!(
            with(|card| card.name = " Comet ".into()).unwrap().name,
            "Comet"
        );
        assert!(with(|card| card.name = "x".repeat(25)).is_err());
        assert!(with(|card| card.you_do = "two\nlines".into()).is_err());
        assert!(with(|card| card.you_win = "  ".into()).is_err());
        assert!(with(|card| card.colours.push("red".into())).is_err());
        assert!(with(|card| card.colours = vec!["#123456".into(); 6]).is_err());
    }
}
