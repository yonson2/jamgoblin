//! A new game: the idea, then "Is this your game?" with the card that Pec wrote.

use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, ClickEvent, Context, Div, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, PathPromptOptions, Render, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, div, px, relative,
};
use jg_protocol::jg_domain::card::{CardLine, GameCard};
use jg_protocol::jg_domain::project::{Shape, Target};

use crate::ids;
use crate::models::AppState;
use crate::models::chat::ChatModel;
use crate::models::project::ProjectModel;
use crate::theme::{FONT, Look};
use crate::views::Screen;
use crate::views::kit::motion::{Turns, breathe, enter, fade, on_paper, part, pulse};
use crate::views::kit::{
    Ink, InkButton, Pose, card, crew, game_jar, game_look, game_name, say, shelf, title, toggle,
    top_bar, wall_paper,
};
use crate::words;

const PLANK: f32 = 104.;
const IDEA_LINES: usize = 5;

pub struct NewGameView {
    state: Entity<AppState>,
    idea: Entity<TextareaState>,
    fix: Entity<InputState>,
    line: Entity<InputState>,
    /// Where people play the game. Nothing is on before the director chooses.
    targets: Vec<Target>,
    /// The line that the director writes now.
    writes: Option<CardLine>,
    /// What the view showed last. It stays while the view goes, because the idea is a game then.
    last: Option<(Talk, Option<GameCard>)>,
}

/// What the director and Pec said about the idea.
#[derive(Clone)]
struct Talk {
    idea: String,
    targets: Vec<Target>,
    /// Pec's last words, when nothing came after them.
    pec: Option<String>,
    works: bool,
    /// The words that Pec says now.
    says: String,
}

impl Talk {
    fn opens(idea: String, targets: Vec<Target>) -> Self {
        Self {
            idea,
            targets,
            pec: None,
            works: true,
            says: String::new(),
        }
    }

    fn of(project: &ProjectModel) -> Self {
        let mut messages = project.chat.iter().flat_map(ChatModel::said);
        let director = |role: &str| role == "director";
        let idea = messages.clone().find(|said| director(&said.role));
        Self {
            idea: idea.map_or(String::new(), |said| said.text.clone()),
            targets: project.targets().to_vec(),
            pec: messages
                .next_back()
                .filter(|said| !director(&said.role))
                .map(|said| said.text.clone()),
            works: project.producer_is_working(),
            says: project
                .chat
                .as_ref()
                .map_or(String::new(), |chat| chat.streaming.clone()),
        }
    }
}

impl NewGameView {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        let idea = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(IDEA_LINES)
                .submit_on_enter(true)
                .placeholder(words::IDEA_EXAMPLE)
        });
        cx.subscribe_in(&idea, window, |view, _, event, _, cx| match event {
            InputEvent::Change => cx.notify(),
            InputEvent::PressEnter { .. } => view.start(cx),
            _ => {}
        })
        .detach();
        let fix = cx.new(|cx| InputState::new(window, cx).placeholder(words::NOT_RIGHT));
        cx.subscribe_in(&fix, window, |view, _, event, window, cx| match event {
            InputEvent::Change => cx.notify(),
            InputEvent::PressEnter { .. } => view.send(window, cx),
            _ => {}
        })
        .detach();
        let line = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe_in(&line, window, |view, _, event, _, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                view.write(cx);
            }
        })
        .detach();
        Self {
            state,
            idea,
            fix,
            line,
            targets: Vec::new(),
            writes: None,
            last: None,
        }
    }

    /// What the view shows: the talk with Pec, and the card. `None`: the director writes the idea.
    fn talk(&self, cx: &App) -> Option<(Talk, Option<GameCard>)> {
        let state = self.state.read(cx);
        if state.screen != Screen::NewGame && self.last.is_some() {
            return self.last.clone();
        }
        let sent = || self.idea.read(cx).value().trim().to_owned();
        let opens = || Talk::opens(sent(), self.targets.clone());
        if !state.has_idea() {
            // The service makes a place for the idea.
            return state.creating.then(|| (opens(), None));
        }
        let Some(project) = &state.project else {
            return Some((opens(), None));
        };
        let project = project.read(cx);
        let mut talk = Talk::of(project);
        if talk.idea.is_empty() {
            talk.idea = sent();
        }
        // The run of Pec starts a moment after the message.
        talk.works |= state.just_asked() && talk.pec.is_none() && project.card().is_none();
        Some((talk, project.card().cloned()))
    }

    fn start(&self, cx: &mut Context<Self>) {
        let idea = self.idea.read(cx).value().trim().to_owned();
        if !idea.is_empty() && !self.targets.is_empty() && self.can_ask(cx) {
            let targets = self.targets.clone();
            self.state
                .update(cx, |state, cx| state.start_idea(idea, targets, cx));
        }
    }

    /// The places to choose from. `small`: with no icons. `works`: Pec changes the card now.
    fn places(chosen: &[Target], small: bool, works: bool, look: &Look, cx: &Context<Self>) -> Div {
        let mut offered = vec![Target::Android, computer(), Target::Web];
        if cfg!(target_os = "macos") {
            // Only a Mac can put a game on an iPhone.
            offered.insert(0, Target::Ios);
        }
        let toggles = offered.into_iter().map(|target| {
            let (ink, label) = place(target);
            let on = chosen.contains(&target);
            let mut next: Vec<_> = chosen.iter().copied().filter(|t| *t != target).collect();
            if !on {
                next.push(target);
                next.sort_unstable();
            }
            toggle(
                ids::place(target.as_str()),
                (!small).then_some(ink),
                label,
                on,
                look,
            )
            .disabled(works)
            .when(works, |toggle| toggle.opacity(0.5))
            .when(!works, |toggle| {
                toggle
                    .cursor_pointer()
                    .on_click(cx.listener(move |view, _, _, cx| view.go_to(next.clone(), cx)))
            })
        });
        let told = (!chosen.is_empty()).then(|| match Shape::of(chosen) {
            Shape::Upright => words::IS_UPRIGHT,
            Shape::Wide => words::IS_WIDE,
        });
        div()
            .flex()
            .flex_col()
            .gap(px(9.))
            .child(div().flex().flex_wrap().gap(px(8.)).children(toggles))
            .children(told.map(|line| {
                let told = div()
                    .id(ids::SHAPE)
                    .role(Role::Label)
                    .test_support()
                    .aria_label(line)
                    .text_color(look.soft)
                    .child(line);
                enter(line, 0, told.when(small, |told| told.text_size(px(14.))))
            }))
    }

    fn go_to(&mut self, targets: Vec<Target>, cx: &mut Context<Self>) {
        if !self.state.read(cx).has_idea() {
            self.targets = targets;
        } else if !targets.is_empty() {
            self.state
                .update(cx, |state, cx| state.change_targets(targets, cx));
        }
        cx.notify();
    }

    fn can_ask(&self, cx: &App) -> bool {
        let state = self.state.read(cx);
        !state.creating && !state.tools.none_found()
    }

    /// Tells Pec what is not right, or answers Pec's question.
    fn send(&self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.fix.read(cx).value().trim().to_owned();
        if text.is_empty() || !self.can_ask(cx) {
            return;
        }
        self.state.update(cx, |state, cx| state.send_chat(text, cx));
        self.fix
            .update(cx, |input, cx| input.set_value("", window, cx));
    }

    fn change(&mut self, line: CardLine, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.writes = Some(line);
        self.line.update(cx, |input, cx| {
            input.set_value(text.to_owned(), window, cx);
            input.focus(window, cx);
        });
        cx.notify();
    }

    fn write(&mut self, cx: &mut Context<Self>) {
        let text = self.line.read(cx).value().trim().to_owned();
        if let Some(line) = self.writes.take()
            && !text.is_empty()
        {
            self.state
                .update(cx, |state, cx| state.change_card(line, text, cx));
        }
        cx.notify();
    }

    fn choose_folder(window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(words::CHOOSE_FOLDER.into()),
        });
        cx.spawn_in(window, async move |view, cx| {
            if let Ok(Ok(Some(paths))) = paths.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = view.update(cx, |view, cx| {
                    view.state.update(cx, |state, cx| {
                        state.settings.games = Some(path);
                        state.save_settings();
                        cx.notify();
                    });
                });
            }
        })
        .detach();
    }

    fn bar(&self, window: &Window) -> Div {
        let go = |screen: Screen| {
            let state = self.state.clone();
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                state.update(cx, |state, cx| state.show(screen, cx));
            }
        };
        top_bar(window)
            .justify_between()
            .child(
                InkButton::new(ids::TO_SHELF, words::YOUR_GAMES)
                    .icon_only(Ink::Shelf)
                    .on_click(go(Screen::Shelf)),
            )
            .child(
                InkButton::new(ids::TO_SETTINGS, words::SETTINGS)
                    .icon_only(Ink::Gear)
                    .on_click(go(Screen::Settings)),
            )
    }

    /// The idea as the director wrote it, on cloth.
    fn idea_note(&self, talk: &Talk, look: &Look, cx: &Context<Self>) -> Div {
        let state = self.state.clone();
        div()
            .flex_none()
            .border_3()
            .border_color(look.line)
            .rounded(px(22.))
            .bg(look.cloth)
            .px(px(20.))
            .pt(px(10.))
            .pb(px(16.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_color(look.soft)
                            .font_weight(FontWeight::BOLD)
                            .child(words::YOUR_IDEA),
                    )
                    .child(
                        InkButton::new(ids::START_AGAIN, words::NEW_IDEA)
                            .quiet()
                            .icon(Ink::Loop)
                            .on_click(move |_, _, cx| state.update(cx, AppState::drop_idea)),
                    ),
            )
            .child(
                div()
                    .text_size(px(18.))
                    .line_height(px(25.))
                    .line_clamp(4)
                    .child(talk.idea.clone()),
            )
            .child(Self::places(&talk.targets, true, talk.works, look, cx).mt(px(12.)))
    }

    fn left(
        &self,
        talk: Option<&Talk>,
        game: Option<&GameCard>,
        height: f32,
        look: &Look,
        cx: &Context<Self>,
    ) -> Div {
        // What is under the heading and the idea.
        let room = (height - if talk.is_some() { 380. } else { 270. }).clamp(150., 384.);
        let heading = match (talk, game) {
            (None, _) => words::WHAT_GAME,
            (Some(_), Some(_)) => words::IS_THIS_YOUR_GAME,
            (Some(talk), None) if !talk.works && talk.pec.is_some() => words::PEC_ASKS,
            (Some(_), None) => words::PEC_READS,
        };
        let pose = match (talk, game) {
            (Some(talk), _) if talk.works => Pose::PecPeek,
            _ => Pose::PecAsk,
        };
        let jar = room * 0.62;
        let unit = jar / 240.;
        let glass = match game {
            None => game_jar(None, None, jar, look),
            Some(game) => {
                let (cloth, place) = game_look(&game.name, &game.colours);
                let name = game.name.clone();
                let full = game_jar(Some(cloth), Some(place), jar, look).child(
                    div()
                        .id("jar-name")
                        .absolute()
                        .left(px(26. * unit))
                        .right(px(26. * unit))
                        .bottom(px(42. * unit))
                        .cursor_pointer()
                        .on_click(cx.listener(move |view, _, window, cx| {
                            view.change(CardLine::Name, &name, window, cx);
                        }))
                        .child(game_name(game.name.clone(), 27. * unit)),
                );
                let place = div().relative().w(px(jar)).h(px(jar * 304. / 240.));
                place.child(enter("full", 2, full))
            }
        };
        let works = talk.is_some_and(|talk| talk.works);
        let pec = div().flex_none().map(|place| {
            let pec = crew(pose, room, false);
            if works {
                place.child(breathe("breathes", pec))
            } else {
                place.child(pec)
            }
        });
        let heading_size = if height < 720. { 40. } else { 50. };
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(18.))
            .child(Turns::new("heading", heading, move |text| {
                title(text, heading_size)
            }))
            .map(|left| match talk {
                Some(talk) if talk.idea.is_empty() => left,
                Some(talk) => left.child(enter("idea-note", 1, self.idea_note(talk, look, cx))),
                None => left.child(enter(
                    "what-game",
                    1,
                    div()
                        .max_w(px(460.))
                        .text_size(px(18.))
                        .line_height(px(25.))
                        .text_color(look.soft)
                        .child(words::WHAT_GAME_TEXT),
                )),
            })
            .child(
                div()
                    .absolute()
                    .left_0()
                    .bottom(px(PLANK * 0.55))
                    .flex()
                    .items_end()
                    .gap(px(24.))
                    .child(fade(SharedString::from(format!("{pose:?}")), 0, pec))
                    .child(glass),
            )
    }

    /// Where the director writes the idea.
    fn ask(&self, look: &Look, cx: &Context<Self>) -> Div {
        let state = self.state.read(cx);
        let empty = self.idea.read(cx).value().trim().is_empty();
        let missing = state.tools.none_found();
        let nowhere = self.targets.is_empty();
        let hint = match (missing, empty, nowhere) {
            (true, ..) => Some(words::NEEDS_AGENT_TOOL),
            (_, false, true) => Some(words::CHOOSE_WHERE),
            _ => None,
        };
        div()
            .p(px(27.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(title(words::YOUR_IDEA, 26.))
            .child(
                field(look).px(px(4.)).py(px(6.)).text_size(px(18.)).child(
                    div().id(ids::IDEA).test_support().child(
                        Textarea::new(&self.idea)
                            .appearance(false)
                            .accessibility_id(ids::IDEA)
                            .aria_label(words::YOUR_IDEA),
                    ),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(9.))
                    .child(
                        div()
                            .text_color(look.soft)
                            .font_weight(FontWeight::BOLD)
                            .child(words::WHERE_PLAY),
                    )
                    .child(Self::places(&self.targets, false, false, look, cx)),
            )
            .child(
                div()
                    .mt(px(4.))
                    .flex()
                    .items_center()
                    .gap(px(16.))
                    .child(
                        InkButton::new(ids::TELL_THE_IDEA, words::TELL_THE_IDEA)
                            .icon(Ink::Send)
                            .jam()
                            .big()
                            .disabled(empty || nowhere || !self.can_ask(cx))
                            .on_click(cx.listener(|view, _, _, cx| view.start(cx))),
                    )
                    .children(hint.map(|hint| {
                        let hint = div().text_color(look.soft).child(hint);
                        div().flex_1().min_w_0().child(enter("hint", 0, hint))
                    })),
            )
    }

    fn row(&self, line: CardLine, text: &str, works: bool, look: &Look, cx: &Context<Self>) -> Div {
        let text = text.to_owned();
        let name = line_name(line);
        let writes = self.writes == Some(line) && !works;
        line_place(line, look).map(|row| {
            if writes {
                row.child(
                    field(look).flex_1().min_w_0().px(px(6.)).py(px(3.)).child(
                        div().id(ids::LINE).test_support().child(
                            Input::new(&self.line)
                                .appearance(false)
                                .accessibility_id(ids::LINE)
                                .aria_label(name),
                        ),
                    ),
                )
                .child(
                    InkButton::new(ids::LINE_DONE, words::DONE_CHANGE)
                        .icon_only(Ink::Check)
                        .mint()
                        .on_click(cx.listener(|view, _, _, cx| view.write(cx))),
                )
            } else {
                let old = text.clone();
                row.child(enter(
                    SharedString::from(format!("{}-{text}", line.as_str())),
                    line_order(line),
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(16.))
                        .line_height(px(21.))
                        .child(text),
                ))
                .child(
                    InkButton::new(
                        SharedString::from(ids::change_line(line.as_str())),
                        format!("{}: {name}", words::CHANGE),
                    )
                    .icon_only(Ink::Pencil)
                    .quiet()
                    .disabled(works)
                    .on_click(
                        cx.listener(move |view, _, window, cx| view.change(line, &old, window, cx)),
                    ),
                )
            }
        })
    }

    /// The field to talk to Pec.
    fn talk_field(&self, works: bool, look: &Look, cx: &Context<Self>) -> Div {
        let empty = self.fix.read(cx).value().trim().is_empty();
        field(look)
            .flex_none()
            .h(px(56.))
            .pl(px(8.))
            .pr(px(5.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div().id(ids::FIX).test_support().flex_1().min_w_0().child(
                    Input::new(&self.fix)
                        .appearance(false)
                        .accessibility_id(ids::FIX)
                        .aria_label(words::NOT_RIGHT),
                ),
            )
            .child(
                InkButton::new(ids::FIX_SEND, words::SEND)
                    .icon_only(Ink::Send)
                    .disabled(empty || works || !self.can_ask(cx))
                    .on_click(cx.listener(|view, _, window, cx| view.send(window, cx))),
            )
    }

    /// Pec's words, or what Pec does now.
    fn pec_says(talk: &Talk, has_card: bool, look: &Look) -> Option<Div> {
        let text = match (&talk.pec, talk.works) {
            (_, true) if has_card => words::PEC_CHANGES.to_owned(),
            (_, true) if !talk.says.is_empty() => talk.says.clone(),
            (_, true) => words::CARD_COMES.to_owned(),
            (Some(text), false) => text.clone(),
            (None, false) if has_card => return None,
            (None, false) => words::PEC_IS_SILENT.to_owned(),
        };
        let words = div()
            .id(ids::PEC_WORKS)
            .role(Role::Group)
            .test_support()
            .aria_label(text.clone())
            .when(!has_card, |words| {
                words.text_size(px(18.)).line_height(px(25.))
            })
            .line_clamp(if has_card { 2 } else { 8 })
            .child(text.clone());
        // Words that still grow stay in their place.
        let grows = talk.works && !has_card && !talk.says.is_empty();
        let id = if grows { "says".to_owned() } else { text };
        Some(say(enter(SharedString::from(id), 0, words), look))
    }

    fn understood(
        &self,
        talk: &Talk,
        game: Option<&GameCard>,
        look: &Look,
        cx: &Context<Self>,
    ) -> Div {
        let lines = CardLine::ALL.into_iter().filter(|line| {
            // The name is on the jar.
            *line != CardLine::Name || self.writes == Some(CardLine::Name)
        });
        let rows = game.map(|game| {
            div()
                .id(ids::CARD)
                .role(Role::Group)
                .test_support()
                .aria_label(game.name.clone())
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .children(lines.map(|line| self.row(line, game.line(line), talk.works, look, cx)))
        });
        // While Pec reads, the card shows what comes.
        let comes = (game.is_none() && talk.works).then(|| {
            let lines = CardLine::ALL
                .into_iter()
                .filter(|line| *line != CardLine::Name);
            let lines = lines.map(|line| {
                let order = line_order(line);
                let wide = [0.72, 0.9, 0.55, 0.64, 0.8][usize::from(order) % 5];
                let bar = div()
                    .h(px(15.))
                    .w(relative(wide))
                    .rounded_full()
                    .bg(look.wall_2);
                let bar = div().flex_1().min_w_0().child(pulse("comes", order, bar));
                let row = line_place(line, look).child(bar);
                enter(line.as_str(), order, row)
            });
            div().flex_none().flex().flex_col().children(lines)
        });
        let silent = talk.pec.is_none() && !talk.works && game.is_none() && !talk.idea.is_empty();
        let again = silent.then(|| {
            let (state, idea) = (self.state.clone(), talk.idea.clone());
            div().flex().child(
                InkButton::new("ask-again", words::TRY_AGAIN)
                    .icon(Ink::Loop)
                    .jam()
                    .on_click(move |_, _, cx| {
                        state.update(cx, |state, cx| state.send_chat(idea.clone(), cx));
                    }),
            )
        });
        div()
            .min_h_0()
            .px(px(29.))
            .pt(px(21.))
            .pb(px(23.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .when(game.is_some(), |card| {
                card.child(enter("understood", 0, title(words::WHAT_I_UNDERSTOOD, 26.)))
            })
            .children(Self::pec_says(talk, game.is_some(), look))
            .children(again)
            .children(comes)
            .children(rows)
            .when(game.is_some() || !(talk.works || silent), |card| {
                card.child(enter("talk", 3, self.talk_field(talk.works, look, cx)))
            })
            .when(game.is_some(), |card| {
                card.child(enter("make", 4, self.make_it(talk.works, look, cx)))
            })
    }

    fn make_it(&self, works: bool, look: &Look, cx: &Context<Self>) -> Div {
        let app = self.state.read(cx);
        let state = self.state.clone();
        let folder = app.settings.games_folder();
        let home = std::env::home_dir();
        let short = home.and_then(|home| Some(folder.strip_prefix(home).ok()?.to_path_buf()));
        let folder = short.map_or(folder.display().to_string(), |short| {
            format!("~/{}", short.display())
        });
        let label = if app.creating {
            words::ONE_MOMENT
        } else {
            words::MAKE_IT
        };
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(18.))
            .child(
                InkButton::new(ids::MAKE_IT, label)
                    .icon(Ink::Check)
                    .jam()
                    .big()
                    .disabled(works || app.creating || self.writes.is_some())
                    .on_click(move |_, _, cx| state.update(cx, AppState::make_game)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(14.))
                    .line_height(px(18.))
                    .text_color(look.soft)
                    .child(words::MAKE_IT_TEXT)
                    .child(
                        div()
                            .mt(px(3.))
                            .flex()
                            .gap(px(8.))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .child(format!("{} {folder}", words::GOES_IN)),
                            )
                            .child(
                                div()
                                    .id(ids::CHOOSE_FOLDER)
                                    .test_support()
                                    .flex_none()
                                    .cursor_pointer()
                                    .text_color(look.jam_text)
                                    .font_weight(FontWeight::BOLD)
                                    .on_click(cx.listener(|_, _, window, cx| {
                                        Self::choose_folder(window, cx);
                                    }))
                                    .child(words::OTHER_FOLDER),
                            ),
                    ),
            )
    }
}

/// The system that Jam Goblin runs on. It makes the game's program for no other computer.
fn computer() -> Target {
    if cfg!(target_os = "macos") {
        Target::Macos
    } else if cfg!(windows) {
        Target::Windows
    } else {
        Target::Linux
    }
}

fn place(target: Target) -> (Ink, &'static str) {
    match target {
        Target::Ios => (Ink::Phone, words::IPHONE),
        Target::Android => (Ink::Phone, words::ANDROID),
        Target::Macos => (Ink::Laptop, words::MAC),
        Target::Windows => (Ink::Laptop, words::WINDOWS),
        Target::Linux => (Ink::Laptop, words::LINUX),
        Target::Web => (Ink::Globe, words::BROWSER),
    }
}

fn line_name(line: CardLine) -> &'static str {
    match line {
        CardLine::Name => words::THE_NAME,
        CardLine::YouAre => words::YOU_ARE,
        CardLine::YouDo => words::YOU_DO,
        CardLine::YouWin => words::YOU_WIN,
        CardLine::ItFeels => words::IT_FEELS,
        CardLine::YouPlayIt => words::YOU_PLAY_IT,
    }
}

/// The lines come one after the other.
fn line_order(line: CardLine) -> u8 {
    match line {
        CardLine::Name => 0,
        CardLine::YouAre => 1,
        CardLine::YouDo => 2,
        CardLine::YouWin => 3,
        CardLine::ItFeels => 4,
        CardLine::YouPlayIt => 5,
    }
}

/// The place of a line on the card, with its name.
fn line_place(line: CardLine, look: &Look) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .min_h(px(51.))
        .py(px(2.))
        .border_t_2()
        .border_dashed()
        .border_color(look.stitch)
        .child(
            div()
                .flex_none()
                .w(px(96.))
                .text_color(look.soft)
                .font_weight(FontWeight::BOLD)
                .child(line_name(line)),
        )
}

fn field(look: &Look) -> Div {
    div()
        .border(px(2.5))
        .border_color(look.line)
        .rounded(px(18.))
        .bg(look.field)
}

impl Render for NewGameView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let view = window.viewport_size();
        let height = f32::from(view.height);
        let side = if view.width < px(1150.) { 36. } else { 72. };
        let now = self.talk(cx);
        self.last.clone_from(&now);
        let (talk, game) = now.unzip();
        let game = game.flatten();
        let right = match &talk {
            Some(talk) => self.understood(talk, game.as_ref(), &look, cx),
            None => div().child(enter("ask", 1, self.ask(&look, cx))),
        };
        // The same paper, whatever stands on it.
        let right = on_paper("paper", card(&look), right).max_h_full();
        div()
            .relative()
            .size_full()
            .bg(look.wall)
            .text_color(look.text)
            .text_size(px(15.))
            .line_height(px(21.))
            .font_family(FONT)
            .font_weight(FontWeight::MEDIUM)
            .child(wall_paper(&look))
            .child(
                shelf(PLANK, true, &look)
                    .absolute()
                    .left_0()
                    .bottom(px(-3.)),
            )
            .child(
                div()
                    .relative()
                    .size_full()
                    .flex()
                    .flex_col()
                    .child(self.bar(window))
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .gap(px(44.))
                            .px(px(side))
                            .child(part(
                                0,
                                self.left(talk.as_ref(), game.as_ref(), height, &look, cx),
                                cx,
                            ))
                            .child(part(
                                1,
                                div()
                                    .flex_none()
                                    .w(px((f32::from(view.width) * 0.44).clamp(460., 560.)))
                                    .pb(px(24.))
                                    .child(right),
                                cx,
                            )),
                    ),
            )
    }
}
