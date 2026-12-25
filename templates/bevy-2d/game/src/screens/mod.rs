//! The screens and the state that picks one.

mod game_over;
mod gameplay;
mod loading;
mod settings;
mod title;

use bevy::prelude::*;

pub use gameplay::Pause;

use crate::{AppSystems, input::Keys};

pub(super) fn plugin(app: &mut App) {
    app.init_state::<Screen>();
    app.add_systems(
        FixedUpdate,
        go_with_keys
            .after(AppSystems::RecordInput)
            .before(AppSystems::Update),
    );
    app.add_plugins((
        game_over::plugin,
        gameplay::plugin,
        loading::plugin,
        settings::plugin,
        title::plugin,
    ));
}

/// The screen on show. Each root entity of a screen carries `DespawnOnExit<Screen>`.
#[derive(States, Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
pub enum Screen {
    #[default]
    Loading,
    Title,
    Settings,
    Gameplay,
    GameOver,
}

/// Space or Enter starts a run, and Escape stops it for a moment.
fn go_with_keys(
    keys: Res<Keys>,
    screen: Res<State<Screen>>,
    pause: Option<Res<State<Pause>>>,
    mut next_screen: ResMut<NextState<Screen>>,
    mut next_pause: ResMut<NextState<Pause>>,
) {
    let start = keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter);
    match (screen.get(), pause.map(|pause| *pause.get())) {
        (Screen::Title | Screen::GameOver, _) if start => next_screen.set(Screen::Gameplay),
        (_, Some(Pause::Running)) if keys.just_pressed(KeyCode::Escape) => {
            next_pause.set(Pause::Paused);
        }
        (_, Some(Pause::Paused)) if start || keys.just_pressed(KeyCode::Escape) => {
            next_pause.set(Pause::Running);
        }
        _ => {}
    }
}
