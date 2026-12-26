//! Draws the look with no window, by day and by night. The pictures go to
//! `target/tmp/look-<name>.png`, to look at them. This is a program without the test harness,
//! because macOS gives its fonts only to the main thread. Windows cannot draw without a window.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Context, Corners, FontWeight, HeadlessAppContext, Image,
    ImageFormat, IntoElement, ParentElement as _, Render, Styled as _, Window, div, px, rgb, size,
};
use jg_app::app_settings::AppSettings;
use jg_app::audio::{Audio, AudioMode};
use jg_app::clock::AnimationClock;
use jg_app::models::project::ProjectModel;
use jg_app::models::{AppState, Connection};
use jg_app::service_client::{DataSource, LocalFuture};
use jg_app::theme::{self, Look};
use jg_app::views::Screen;
use jg_app::views::kit::{
    Cloth, Fill, Ink, InkButton, Pattern, Pose, Tool, Voice, apron, card, crew, crew_at_work,
    framed, game_jar, game_name, note, old, say, say_more, shelf, tag, title, tool, version_jar,
    wall_paper,
};
use jg_app::views::root::RootView;
use jg_protocol::jg_domain::common::{ProjectId, RelPath};
use jg_protocol::jg_domain::event::EventLine;
use jg_protocol::jg_domain::note::{Note, NoteId, Point, picture_path, take_path};
use jg_protocol::jg_domain::project::Shape;
use jg_protocol::jg_domain::snapshot::{LogRef, RunState};
use jg_protocol::jg_domain::task::Department;
use jg_protocol::toolchain::{Part, PartState, PartStatus, ToolchainStatus};
use jg_protocol::{PlayBuild, PushEvent};
use jg_stage::{Phase, Take};

mod common;

/// The pictures of one process: every fourth one.
const PART: &str = "LOOK_PART";
const PARTS: usize = 4;

struct LookPage;

impl Render for LookPage {
    #[expect(clippy::too_many_lines, reason = "one of each element")]
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let night = || {
            let source = br##"<svg xmlns="http://www.w3.org/2000/svg" width="868" height="300"><linearGradient id="g" x2="0" y2="1"><stop stop-color="#212f6b"/><stop offset="1" stop-color="#357a5a"/></linearGradient><rect width="868" height="300" fill="url(#g)"/></svg>"##;
            Arc::new(Image::from_bytes(ImageFormat::Svg, source.to_vec()))
        };
        let stage = div()
            .relative()
            .w(px(868.))
            .h(px(300.))
            .border_3()
            .border_color(look.line)
            .rounded(px(24.))
            .child(framed(night().into(), Corners::all(px(21.))))
            .child(
                crew_at_work(Department::Code, 150., true, Some(0))
                    .absolute()
                    .left(px(500.))
                    .bottom(px(20.)),
            )
            .child(
                tag("Code: longer glide", Voice::Goblin, Some(56.), &look)
                    .absolute()
                    .left(px(480.))
                    .top(px(50.)),
            )
            .child(
                tag("Knight", Voice::Director, Some(24.), &look)
                    .absolute()
                    .left(px(140.))
                    .top(px(110.)),
            )
            .child(
                tag("Before", Voice::Before, None, &look)
                    .absolute()
                    .left(px(280.))
                    .top(px(110.)),
            )
            .child(
                crew(Pose::PecAsk, 150., true)
                    .absolute()
                    .left(px(690.))
                    .bottom(px(20.)),
            );
        let jars = [
            (Fill::Full, Some(1), "First level", false),
            (Fill::Full, Some(2), "Grumpy beetle", false),
            (Fill::Full, Some(3), "Red cape", true),
            (Fill::Part(0.45), None, "Longer glide", false),
            (Fill::Empty, None, "Next: night music", false),
        ];
        let versions = div()
            .relative()
            .h(px(118.))
            .child(shelf(18., false, &look).absolute().left_0().top(px(62.)))
            .child(
                div()
                    .absolute()
                    .left(px(20.))
                    .top_0()
                    .flex()
                    .gap(px(10.))
                    .children(jars.map(|(fill, number, name, here)| {
                        div()
                            .w(px(128.))
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(20.))
                            .text_size(px(13.))
                            .text_color(if here { look.text } else { look.soft })
                            .font_weight(if here {
                                FontWeight::EXTRA_BOLD
                            } else {
                                FontWeight::SEMIBOLD
                            })
                            .child(version_jar(fill, number, here, 50., &look))
                            .child(name)
                    })),
            );
        let buttons = card(&look)
            .p(px(20.))
            .flex()
            .flex_wrap()
            .gap(px(12.))
            .child(InkButton::new("keep", "Keep it").icon(Ink::Check).jam())
            .child(InkButton::new("back", "Go back").icon(Ink::Undo))
            .child(InkButton::new("try", "Try it").icon(Ink::Play).mint())
            .child(InkButton::new("pause", "Pause").round(Ink::Pause))
            .child(InkButton::new("gear", "Settings").icon_only(Ink::Gear))
            .child(InkButton::new("cancel", "Cancel").quiet())
            .child(InkButton::new("off", "Not now").disabled(true))
            .child(
                InkButton::new("point", "Stop and point")
                    .icon(Ink::Brush)
                    .key("N")
                    .big(),
            );
        let games = div()
            .relative()
            .h(px(262.))
            .child(shelf(44., true, &look).absolute().left_0().bottom_0())
            .child(
                div()
                    .absolute()
                    .left(px(24.))
                    .bottom(px(36.))
                    .flex()
                    .gap(px(24.))
                    .child(
                        game_jar(
                            Some(Cloth {
                                pattern: Pattern::Check,
                                colour: rgb(0x006f_ae1d),
                                second: rgb(0x00ff_ffff),
                            }),
                            Some(night().into()),
                            180.,
                            &look,
                        )
                        .child(
                            game_name("Moss Knight", 18.)
                                .absolute()
                                .left(px(26.))
                                .right(px(26.))
                                .bottom(px(28.)),
                        ),
                    )
                    .child(game_jar(
                        Some(Cloth {
                            pattern: Pattern::Dots,
                            colour: rgb(0x00f2_743b),
                            second: rgb(0x00ff_ffff),
                        }),
                        Some(night().into()),
                        180.,
                        &look,
                    ))
                    .child(game_jar(
                        Some(Cloth {
                            pattern: Pattern::Stripe,
                            colour: rgb(0x004a_37b0),
                            second: rgb(0x00ff_d9c9),
                        }),
                        Some(night().into()),
                        180.,
                        &look,
                    ))
                    .child(game_jar(None, None, 180., &look)),
            );
        let log = div()
            .size_full()
            .flex()
            .flex_col()
            .justify_end()
            .gap(px(14.))
            .child(old("Version 2", "You kept the grumpy beetle", &look))
            .child(say("The red cape is in. Hold jump to open it.", &look))
            .child(note(
                "The cape opens too late. Can he hold it open for longer?",
                Some((night().into(), "0:14".to_owned())),
                &look,
            ))
            .child(say(
                "Yes. Code makes it now. You can play on, I call you when you can try it.",
                &look,
            ))
            .child(say_more("Press Try it if you want to play it first."));
        let pocket = div()
            .h(px(92.))
            .flex()
            .flex_col()
            .justify_between()
            .text_color(look.soft)
            .child("Tell Pec what to change")
            .child(
                div()
                    .flex()
                    .justify_end()
                    .child(InkButton::new("send", "Send").icon_only(Ink::Send)),
            );
        let none = |_: &gpui_kit::ClickEvent, _: &mut Window, _: &mut gpui_kit::App| {};
        let tools = [
            tool("draw", "Draw on the picture", Tool::Pencil, false, none),
            tool("point-at", "Point in the game", Tool::Brush, true, none),
            tool("file", "Add a file", Tool::Wrench, false, none),
        ];
        div()
            .relative()
            .size_full()
            .bg(look.wall)
            .text_color(look.text)
            .text_size(px(15.))
            .line_height(px(21.))
            .font_family(theme::FONT)
            .font_weight(FontWeight::MEDIUM)
            .child(wall_paper(&look))
            .child(
                div()
                    .relative()
                    .size_full()
                    .flex()
                    .gap(px(24.))
                    .p(px(24.))
                    .child(
                        div()
                            .w(px(868.))
                            .flex()
                            .flex_col()
                            .gap(px(16.))
                            .child(title("What the goblins make", 38.))
                            .child(stage)
                            .child(versions)
                            .child(buttons)
                            .child(games),
                    )
                    .child(div().w(px(340.)).h(px(740.)).child(apron(
                        "Notes with Pec",
                        log,
                        tools,
                        pocket,
                        &look,
                    ))),
            )
    }
}

struct CrewPage;

impl Render for CrewPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let row = |in_game: bool| {
            div()
                .flex()
                .items_end()
                .gap(px(8.))
                .children(Pose::ALL.map(|pose| crew(pose, 150., in_game)))
        };
        div()
            .size_full()
            .bg(look.wall)
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(20.))
            .child(row(false))
            .child(div().bg(rgb(0x0035_488a)).child(row(true)))
            .child(
                div().flex().items_end().gap(px(8.)).children(
                    [
                        Department::Art,
                        Department::Audio,
                        Department::Code,
                        Department::Story,
                        Department::Qa,
                    ]
                    .into_iter()
                    .flat_map(|department| {
                        [None, Some(0), Some(400)]
                            .map(|ms| crew_at_work(department, 120., false, ms))
                    }),
                ),
            )
    }
}

/// Serves the files of a fixture, as the service would.
struct Files(PathBuf);

impl DataSource for Files {
    fn read_blob(&self, _: &ProjectId, path: &RelPath) -> LocalFuture<Result<Vec<u8>, String>> {
        let bytes = std::fs::read(self.0.join(path.as_str())).map_err(|error| error.to_string());
        Box::pin(async move { bytes })
    }

    fn read_log(
        &self,
        _: &ProjectId,
        log: &LogRef,
        from: u32,
        max: u32,
    ) -> LocalFuture<Result<Vec<EventLine>, String>> {
        let path = jg_store::log_path(&self.0, log);
        let lines = path.map(|path| jg_store::read_lines(&path, from, max).unwrap_or_default());
        Box::pin(async { Ok(lines.unwrap_or_default()) })
    }
}

/// The app on the Play screen. With `JG_GAME`, a game plays there.
fn play_screen(name: &str, build: Option<PlayBuild>, cx: &mut Context<RootView>) -> RootView {
    let (mut project, root) = project(name);
    project.play_build = build;
    app(Some((project, root)), Screen::Play, cx)
}

fn project(name: &str) -> (ProjectModel, PathBuf) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
        .canonicalize()
        .unwrap();
    let project = ProjectModel::from_snapshot(
        ProjectId::from_canonical_path(&root.to_string_lossy()),
        jg_store::load_project(&root).unwrap(),
    );
    (project, root)
}

/// Where people play the game of the idea.
const PLACES: &[&str] = &["place-android", "place-web"];

/// The app with games on the shelf. A project on the `NewGame` screen is an idea.
fn app(
    project: Option<(ProjectModel, PathBuf)>,
    screen: Screen,
    cx: &mut Context<RootView>,
) -> RootView {
    let state = cx.new(|cx| {
        let root = project.as_ref().map(|(_, root)| root.clone());
        let source = Rc::new(Files(root.clone().unwrap_or_default()));
        let mut state = AppState::new(
            AnimationClock::pinned(60_000),
            AppSettings::default(),
            source,
        );
        let (shelf, recent) = common::shelf();
        state.shelf = shelf;
        state.settings.recent = recent;
        state.settings.draft = root.clone().filter(|_| screen == Screen::NewGame);
        state.path = root;
        if let Some((project, _)) = project {
            state.set_project(project, cx);
        }
        state.show(screen, cx);
        state
    });
    let mut view = RootView::new(state, Audio::new(AudioMode::Disabled), cx);
    view.bindings = Rc::new(jg_app::bindings::controls);
    view
}

/// The service found the agent tool, or did not.
fn agent_tool(state: &mut AppState, runtime: &str, version: Option<&str>) {
    state.tools.apply(&PushEvent::RuntimeStatus {
        runtime: runtime.to_owned(),
        installed: version.is_some(),
        version: version.map(str::to_owned),
    });
}

/// The app with a service that answers, on `screen`.
fn connected(
    project: (ProjectModel, PathBuf),
    screen: Screen,
    cx: &mut Context<RootView>,
    change: impl FnOnce(&mut AppState),
) -> RootView {
    let view = app(Some(project), screen, cx);
    view.state.update(cx, |state, _| {
        state.connection = Connection::Connected;
        for (runtime, version) in [("claude-code", "2.1.0"), ("codex", "0.178.0")] {
            agent_tool(state, runtime, Some(version));
        }
        state.tools.uses = Some("claude-code".to_owned());
        change(state);
    });
    view
}

/// The screens of the questions, the parts, the settings and what stands still.
fn the_rest() {
    let (day, night) = (ThemeMode::Light, ThemeMode::Dark);
    for (mode, size, name) in [
        (day, (1280., 800.), "large"),
        (night, (1000., 640.), "small"),
    ] {
        let picture = |id: &str,
                       clicks: &[&'static str],
                       view: &dyn Fn(&mut Context<RootView>) -> RootView| {
            draw(&format!("{id}-{name}"), mode, size, clicks, view);
        };
        picture("ways", &["decision-0090-option-1"], &|cx| {
            let (game, root) = project("studio-busy");
            connected((common::with_ways(game), root), Screen::Play, cx, |_| {})
        });
        picture("fixture", &["play-the-game"], &|cx| {
            connected(project("ways-to-try"), Screen::Play, cx, |_| {})
        });
        picture("question", &[], &|cx| {
            connected(project("decision-waiting"), Screen::Play, cx, |_| {})
        });
        picture("parts", &[], &|cx| {
            connected(project("export-blocked"), Screen::Parts, cx, |_| {})
        });
        picture("parts-asks", &["answer-now"], &|cx| {
            connected(project("export-blocked"), Screen::Parts, cx, |_| {})
        });
        picture("no-parts", &[], &|cx| {
            connected(project("new-project"), Screen::Parts, cx, |_| {})
        });
        picture("settings", &[], &|cx| {
            connected(project("studio-busy"), Screen::Settings, cx, |state| {
                state.toolchain.status = Some(ready_tools());
            })
        });
        picture("stuck", &[], &|cx| {
            let (game, root) = project("studio-busy");
            let game = common::with_runs(
                game,
                RunState::Failed,
                "error[E0599]: no method named `glide` found for struct `Knight`",
            );
            connected((game, root), Screen::Play, cx, |_| {})
        });
        picture("work", &["version-1"], &|cx| {
            connected(project("studio-busy"), Screen::Play, cx, |_| {})
        });
        picture("goblins", &["step-3"], &|cx| {
            let (game, root) = project("studio-busy");
            connected((common::with_work(game), root), Screen::Goblins, cx, |_| {})
        });
        picture("goblins-pec", &[], &|cx| {
            let (mut game, root) = project("studio-busy");
            let chat = game.chat.as_ref().map(|chat| chat.cursor.log.clone());
            game.open_job(chat);
            connected((game, root), Screen::Goblins, cx, |_| {})
        });
        picture("no-goblins", &[], &|cx| {
            connected(project("new-project"), Screen::Goblins, cx, |_| {})
        });
        picture("asleep", &[], &|cx| {
            connected(project("rate-limited"), Screen::Play, cx, |_| {})
        });
        picture("rests", &[], &|cx| {
            let (game, root) = project("studio-busy");
            let game = common::with_runs(game, RunState::Paused, "You let the goblins rest");
            connected((game, root), Screen::Play, cx, |state| {
                state.tools.rests = true;
                state.notice = Some("A goblin works on this now".to_owned());
            })
        });
        picture("broken", &[], &|cx| {
            connected(project("check-failed"), Screen::Play, cx, |state| {
                agent_tool(state, "claude-code", None);
                agent_tool(state, "codex", None);
            })
        });
        picture("no-game", &["play-the-game", "stage-start"], &|cx| {
            let (game, root) = project("studio-busy");
            let mut game = common::with_versions(game);
            game.play_build = Some(PlayBuild::Failed {
                reason: "error[E0432]: unresolved import `crate::cape`\n  --> game/src/knight.rs:3:5\nerror: could not compile `game`".to_owned(),
            });
            connected((game, root), Screen::Play, cx, |_| {})
        });
    }
}

fn ready_tools() -> ToolchainStatus {
    let part = |part| PartStatus {
        part,
        state: PartState::Ready,
        version: None,
        detail: None,
    };
    ToolchainStatus {
        parts: [Part::Git, Part::Linker, Part::Rust, Part::Sandbox]
            .map(part)
            .to_vec(),
        toolchain_bytes: 2_400_000_000,
        builds_bytes: 615_000_000,
        ..ToolchainStatus::default()
    }
}

/// A second goblin at work, and what it found.
fn second_opinions() {
    let sizes = [
        (ThemeMode::Light, (1280., 800.), "large"),
        (ThemeMode::Dark, (1000., 640.), "small"),
    ];
    for (mode, size, name) in sizes {
        for (id, screen) in [("review", Screen::Goblins), ("review-play", Screen::Play)] {
            draw(&format!("{id}-{name}"), mode, size, &[], |cx| {
                let (game, root) = project("studio-busy");
                connected((common::with_review(game), root), screen, cx, |_| {})
            });
        }
        draw(
            &format!("found-{name}"),
            mode,
            size,
            &["play-the-game"],
            |cx| connected(project("review-findings"), Screen::Play, cx, |_| {}),
        );
    }
}

/// A chat where the director points at a thing, in a folder with the picture of the note.
fn with_note(project: ProjectModel) -> (ProjectModel, PathBuf) {
    let point = Point {
        thing: Some("Knight".to_owned()),
        x: 300,
        y: 1200,
        size: (780, 1688),
        step: 14 * 60,
        version: None,
    };
    let id: NoteId = "n-1".parse().unwrap();
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("note");
    let file = root.join(picture_path(&id).as_str());
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let knight = |x: u32, y: u32| x.abs_diff(point.x) < 40 && y.abs_diff(point.y) < 60;
    image::RgbImage::from_fn(780, 1688, |x, y| {
        let down = u8::try_from(y / 14).unwrap();
        if knight(x, y) {
            image::Rgb([200, 230, 120])
        } else {
            image::Rgb([30, 20 + down, 60 + down / 2])
        }
    })
    .save(file)
    .unwrap();
    let said = [
        ("agent", "The red cape is in. Hold jump to open it."),
        (
            "director",
            "The cape opens too late. Can he hold it open for longer?",
        ),
        (
            "agent",
            "Longer glide: a code goblin makes it now. You can try it in some minutes.",
        ),
    ];
    let mut project = common::with_chat(project, &said);
    if let Some(chat) = &mut project.chat {
        chat.messages[1].note = Some(Note { id, point });
    }
    (project, root)
}

/// Each task changes the thing with this name.
fn with_thing(mut project: ProjectModel, thing: &str) -> ProjectModel {
    for task in &mut project.snapshot.tasks {
        if let Ok(task) = &mut task.parsed {
            task.thing = Some(thing.to_owned());
        }
    }
    project
}

fn game() -> Option<PlayBuild> {
    program("JG_GAME")
}

fn program(variable: &str) -> Option<PlayBuild> {
    std::env::var_os(variable).map(|program| PlayBuild::Ready {
        program: program.into(),
        denied: Vec::new(),
        version: None,
    })
}

fn draw<V: Render + 'static>(
    name: &str,
    mode: ThemeMode,
    (width, height): (f32, f32),
    clicks: &[&'static str],
    view: impl FnOnce(&mut Context<V>) -> V,
) {
    // `cargo test -p jg-app --test look -- card` draws only the pictures with this name.
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let index = COUNT.fetch_add(1, Ordering::Relaxed);
    let mine = match std::env::var(PART) {
        Ok(part) => index % PARTS == part.parse::<usize>().unwrap(),
        Err(_) => std::env::args()
            .nth(1)
            .is_none_or(|only| name.contains(&only)),
    };
    if !mine {
        return;
    }
    let (mut cx, window) = open(mode, (width, height), view);
    let frames = |cx: &mut HeadlessAppContext, count: u32| frames(cx, window, count);
    frames(&mut cx, 25);
    for id in clicks {
        cx.update_window(window, |_, window, cx| window.click(*id, cx))
            .unwrap();
        frames(&mut cx, 150);
    }
    let picture = cx.capture_screenshot(window).unwrap();
    let first = *picture.get_pixel(0, 0);
    assert!(
        picture.pixels().any(|pixel| *pixel != first),
        "{name} is empty"
    );
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("look-{name}.png"));
    picture.save(&file).unwrap();
}

fn open<V: Render + 'static>(
    mode: ThemeMode,
    (width, height): (f32, f32),
    view: impl FnOnce(&mut Context<V>) -> V,
) -> (HeadlessAppContext, AnyWindowHandle) {
    let platform = gpui_kit::platform::current_platform(true);
    let mut cx = HeadlessAppContext::with_platform(
        platform.text_system(),
        Arc::new(gpui_kit::assets::Assets),
        gpui_kit::platform::current_headless_renderer,
    );
    cx.allow_parking();
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::init(cx);
        Theme::change(mode, None, cx);
    });
    let window = cx
        .open_window(size(px(width), px(height)), |window, cx| {
            let view = cx.new(view);
            cx.new(|cx| gpui_kit::base::Root::new(view, window, cx))
        })
        .unwrap();
    (cx, window.into())
}

/// The pictures decode in the background, and a game needs real time.
fn frames(cx: &mut HeadlessAppContext, window: AnyWindowHandle, count: u32) {
    for _ in 0..count {
        cx.run_until_parked();
        cx.advance_clock(Duration::from_millis(16));
        cx.update_window(window, |_, window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        })
        .unwrap();
        std::thread::sleep(Duration::from_millis(16));
    }
}

/// What happens in a film.
type Act = Box<dyn Fn(&mut AppState, &mut Context<AppState>)>;

/// Draws how the app moves: a row of pictures for each act, 64 ms after each other. Only with the
/// name of the film: `cargo test -p jg-app --test look -- film-idea`.
fn film(name: &str, view: impl Fn(&mut Context<RootView>) -> RootView, acts: &[Act]) {
    const TILES: u32 = 8;
    if std::env::args().nth(1).as_deref() != Some(name) {
        return;
    }
    let mut state = None;
    let (mut cx, window) = open(ThemeMode::Light, (1280., 800.), |cx| {
        let view = view(cx);
        view.state.update(cx, |state, _| {
            state.clock = AnimationClock::running(time::UtcOffset::UTC);
        });
        state = Some(view.state.clone());
        view
    });
    let state = state.unwrap();
    let rows = u32::try_from(acts.len()).unwrap();
    let mut strip = image::RgbaImage::new(640 * TILES / 2, 400 * rows * 2);
    frames(&mut cx, window, 40);
    for (row, act) in (0..).zip(acts) {
        cx.update(|cx| state.update(cx, |state, cx| act(state, cx)));
        for tile in 0..TILES {
            frames(&mut cx, window, 4);
            let picture = cx.capture_screenshot(window).unwrap();
            let small = image::imageops::thumbnail(&picture, 640, 400);
            let (x, y) = (tile % 4 * 640, (row * 2 + tile / 4) * 400);
            image::imageops::replace(&mut strip, &small, x.into(), y.into());
        }
        // The next act starts when all is still.
        frames(&mut cx, window, 60);
    }
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.png"));
    strip.save(&file).unwrap();
}

/// From the idea to the first minutes of the game, and between the screens.
fn films() {
    let idea = |said: &[(&str, &str)]| common::with_chat(project("new-project").0, said);
    film(
        "film-idea",
        |cx| app(None, Screen::NewGame, cx),
        &[
            Box::new(|state, cx| {
                state.creating = true;
                cx.notify();
            }),
            Box::new(move |state, cx| {
                state.creating = false;
                state.settings.draft = Some(PathBuf::from("idea"));
                state.path = Some(PathBuf::from("idea"));
                let said = [("director", common::IDEA), ("agent", "A slow mail rocket.")];
                state.set_project(common::with_card(idea(&said)), cx);
            }),
            Box::new(|state, cx| {
                state.settings.draft = None;
                state.set_project(common::with_card(project("studio-busy").0), cx);
                state.show(Screen::Play, cx);
            }),
        ],
    );
    film(
        "film-screens",
        |cx| connected(project("studio-busy"), Screen::Shelf, cx, |_| {}),
        &[
            Box::new(|state, cx| state.show(Screen::Play, cx)),
            Box::new(|state, cx| {
                let project = state.project.clone().unwrap();
                project.update(cx, |project, _| {
                    let said = [
                        ("director", "Can the knight jump higher?"),
                        ("agent", "Yes. A code goblin makes it now."),
                    ];
                    *project = common::with_ways(common::with_chat(project.clone(), &said));
                });
                state.notice = Some("A goblin works on this now".to_owned());
                cx.notify();
            }),
            Box::new(|state, cx| {
                state.notice = None;
                state.show(Screen::Parts, cx);
            }),
            Box::new(|state, cx| state.show(Screen::Goblins, cx)),
        ],
    );
}

fn main() {
    if cfg!(windows) {
        return;
    }
    // Only the main thread can draw, so all the pictures need more than one process.
    if std::env::args().len() == 1 && std::env::var_os(PART).is_none() {
        let program = std::env::current_exe().unwrap();
        let start = |part: usize| {
            let mut child = Command::new(&program);
            child.env(PART, part.to_string()).spawn().unwrap()
        };
        let parts: Vec<_> = (0..PARTS).map(start).collect();
        let ends = parts.into_iter().map(|mut part| part.wait().unwrap());
        // Every process ends before the test does.
        let ends: Vec<_> = ends.collect();
        assert!(ends.iter().all(ExitStatus::success), "{ends:?}");
        return;
    }
    let (day, night) = (ThemeMode::Light, ThemeMode::Dark);
    draw("day", day, (1280., 1030.), &[], |_| LookPage);
    draw("night", night, (1280., 1030.), &[], |_| LookPage);
    draw("crew", day, (1400., 560.), &[], |_| CrewPage);
    let (large, small) = ((1280., 800.), (1000., 640.));
    draw("play-day", day, large, &[], |cx| {
        play_screen("studio-busy", None, cx)
    });
    draw("play-ask", night, small, &[], |cx| {
        play_screen("ask-waiting", None, cx)
    });
    draw("play-builds", day, small, &["stage-start"], |cx| {
        play_screen("studio-busy", None, cx)
    });
    draw("shelf-day", day, large, &[], |cx| {
        app(None, Screen::Shelf, cx)
    });
    draw("shelf-night", night, small, &[], |cx| {
        app(None, Screen::Shelf, cx)
    });
    for (size, name) in [(large, "large"), (small, "small")] {
        let mode = if size == large { day } else { night };
        draw(&format!("idea-{name}"), mode, size, PLACES, |cx| {
            app(None, Screen::NewGame, cx)
        });
        draw(&format!("asks-{name}"), mode, size, &[], |cx| {
            let (idea, root) = project("new-project");
            let said = [
                ("director", common::IDEA),
                (
                    "agent",
                    "Does the rocket fly by itself, or do you steer it all the time?",
                ),
            ];
            let idea = common::with_chat(idea, &said);
            app(Some((idea, root)), Screen::NewGame, cx)
        });
        draw(&format!("card-{name}"), mode, size, &[], |cx| {
            let (idea, root) = project("new-project");
            let said = [
                ("director", common::IDEA),
                (
                    "agent",
                    "A slow mail rocket. I chose one finger, because you play on a phone.",
                ),
            ];
            let idea = common::with_card(common::with_chat(idea, &said));
            app(Some((idea, root)), Screen::NewGame, cx)
        });
        draw(&format!("first-{name}"), mode, size, &[], |cx| {
            let (game, root) = project("studio-busy");
            app(Some((common::with_card(game), root)), Screen::Play, cx)
        });
    }
    draw("card-line", day, small, &["change-you_do"], |cx| {
        let (idea, root) = project("new-project");
        let idea = common::with_chat(idea, &[("director", common::IDEA)]);
        app(Some((common::with_card(idea), root)), Screen::NewGame, cx)
    });
    draw("note", day, large, &[], |cx| {
        let (game, root) = with_note(project("studio-busy").0);
        app(Some((game, root)), Screen::Play, cx)
    });
    for (size, name) in [(large, "large"), (small, "small")] {
        let mode = if size == large { day } else { night };
        let versions = |cx: &mut Context<RootView>| {
            let (game, root) = project("studio-busy");
            app(Some((common::with_versions(game), root)), Screen::Play, cx)
        };
        draw(&format!("away-{name}"), mode, size, &[], versions);
        draw(
            &format!("versions-{name}"),
            mode,
            size,
            &["away-keep-6", "play-the-game"],
            versions,
        );
    }
    the_rest();
    second_opinions();
    wide_games();
    films();
    if game().is_some() {
        with_a_game();
    }
}

/// A game for computers only.
fn wide(name: &str) -> (ProjectModel, PathBuf) {
    let (mut project, root) = project(name);
    if let Ok(config) = &mut project.snapshot.config.parsed {
        config.shape = Shape::Wide;
    }
    (project, root)
}

/// The screens of a wide game. With `JG_WIDE_GAME=<program>`, it plays there.
fn wide_games() {
    let (day, night) = (ThemeMode::Light, ThemeMode::Dark);
    let (large, small) = ((1280., 800.), (1000., 640.));
    let build = || program("JG_WIDE_GAME");
    for (size, mode, name) in [(large, day, "large"), (small, night, "small")] {
        draw(&format!("wide-first-{name}"), mode, size, &[], |cx| {
            let (game, root) = wide("studio-busy");
            app(Some((common::with_card(game), root)), Screen::Play, cx)
        });
        draw(&format!("wide-play-{name}"), mode, size, &[], |cx| {
            app(Some(wide("studio-busy")), Screen::Play, cx)
        });
        if build().is_none() {
            continue;
        }
        let start = ["stage-start"];
        let stage = ["stage-start", "stage"];
        let stop = [stage.as_slice(), &["stop-and-point"]].concat();
        let point = [stop.as_slice(), &["thing-0"]].concat();
        for (what, clicks) in [
            ("title", start.as_slice()),
            ("game", &stage),
            ("stop", &stop),
            ("point", &point),
        ] {
            draw(&format!("wide-{what}-{name}"), mode, size, clicks, |cx| {
                let (mut game, root) = wide("studio-busy");
                game.play_build = build();
                app(Some((game, root)), Screen::Play, cx)
            });
        }
        let paused = [stage.as_slice(), &["stage-play"]].concat();
        draw(&format!("wide-paused-{name}"), mode, size, &paused, |cx| {
            let (mut game, root) = wide("studio-busy");
            game.play_build = build();
            app(Some((game, root)), Screen::Play, cx)
        });
        let compare = ["away-see-5"];
        draw(
            &format!("wide-compare-{name}"),
            mode,
            size,
            &compare,
            |cx| compared(wide("studio-busy").0, &runs(), build, cx),
        );
    }
}

/// A run where the hero goes from side to side with the keys.
fn runs() -> Take {
    let mut take = Take::new(4, (1920, 1080));
    for (step, key) in (0..300)
        .step_by(50)
        .zip(["ArrowRight", "ArrowLeft"].iter().cycle())
    {
        take.steps = step;
        take.key(key, true);
        take.steps = step + 40;
        take.key(key, false);
    }
    take.steps = 300;
    take
}

/// A run where the finger goes from side to side.
fn waves() -> Take {
    let mut take = Take::new(4, (780, 1688));
    for step in 0..300_u32 {
        take.steps = step;
        let across = (f64::from(step) / 40.).sin() * 260. + 390.;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "in the picture"
        )]
        let across = across as u32;
        let phase = if step == 0 { Phase::Down } else { Phase::Move };
        take.touch(phase, across, 1400 - step);
    }
    take
}

/// A project with two versions to compare: the take of a note plays in both.
fn compared(
    project: ProjectModel,
    take: &Take,
    game: impl Fn() -> Option<PlayBuild>,
    cx: &mut Context<RootView>,
) -> RootView {
    let (project, root) = with_note(project);
    let mut project = common::with_versions(with_thing(project, "Player"));
    for task in &mut project.snapshot.tasks {
        if let Ok(task) = &mut task.parsed {
            task.note = Some("n-1".parse().unwrap());
        }
    }
    let file = root.join(take_path(&"n-1".parse().unwrap()).as_str());
    std::fs::write(file, serde_json::to_vec(take).unwrap()).unwrap();
    for number in [3, 5] {
        let mut build = game();
        if let Some(PlayBuild::Ready { version, .. }) = &mut build {
            *version = Some(number);
        }
        project
            .old_builds
            .extend(build.map(|build| (number, build)));
    }
    app(Some((project, root)), Screen::Play, cx)
}

/// The pictures with the game of `JG_GAME`.
fn with_a_game() {
    let (day, night) = (ThemeMode::Light, ThemeMode::Dark);
    let (large, small) = ((1280., 800.), (1000., 640.));
    for (mode, size, name) in [
        (day, large, "game-compare-day"),
        (night, small, "game-compare-night"),
    ] {
        draw(name, mode, size, &["away-see-5"], |cx| {
            compared(project("studio-busy").0, &waves(), game, cx)
        });
    }
    let stops = ["stage-start", "stage", "stop-and-point"];
    draw("game-stop", day, small, &stops, |cx| {
        play_screen("studio-busy", game(), cx)
    });
    let points = [stops.as_slice(), &["thing-0"]].concat();
    draw("game-point-day", day, large, &points, |cx| {
        play_screen("studio-busy", game(), cx)
    });
    draw("game-point-night", night, small, &points, |cx| {
        play_screen("studio-busy", game(), cx)
    });
    draw(
        "game-thing",
        day,
        large,
        &["stage-start", "stage", "stage-play"],
        |cx| {
            let (mut project, root) = project("studio-busy");
            project.play_build = game();
            app(
                Some((with_thing(project, "Player"), root)),
                Screen::Play,
                cx,
            )
        },
    );
    let ways = |cx: &mut Context<RootView>| {
        let (mut game, root) = project("studio-busy");
        game.play_build = self::game();
        connected((common::with_ways(game), root), Screen::Play, cx, |_| {})
    };
    draw("game-ways", day, large, &["decision-0090-option-1"], ways);
    let clicks = ["stage-start", "stage-touches", "stage"];
    draw("game-day", day, large, &clicks, |cx| {
        play_screen("studio-busy", game(), cx)
    });
    draw("game-night", night, small, &clicks, |cx| {
        play_screen("studio-busy", game(), cx)
    });
}
