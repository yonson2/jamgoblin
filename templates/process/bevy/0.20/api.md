# Bevy 0.20 for people who know an older Bevy

Bevy changes its API in each release. What you remember is probably older than 0.20. The game's own code is
the best example: read it first. When you are not sure, read the source in
`$CARGO_HOME/registry/src/*/bevy_*-0.20.*/`, not your memory.

## Names that changed

| Older | 0.20 |
|---|---|
| `EventReader`, `EventWriter`, `app.add_event` | `MessageReader`, `MessageWriter`, `app.add_message`. The type derives `Message` |
| `Trigger<E>` in an observer | `On<E>` |
| `On<Add, T>` | `On<Add<T>>`. The same for `Insert`, `Remove`, `Discard` and `Despawn` |
| `Pointer<Click>` | `PointerClick` |
| `StateScoped(s)` | `DespawnOnExit(s)`; also `DespawnOnEnter(s)` |
| `SpriteBundle`, `NodeBundle`, `Camera2dBundle` | the component alone: `Sprite`, `Node`, `Camera2d`. It brings what it needs |
| `Style` | `Node` |
| `BorderRadius` as a component | the field `border_radius` of `Node` |
| `Parent` | `ChildOf(parent)` |
| `despawn_recursive()`, `despawn_descendants()` | `despawn()` takes the children too; `despawn_children()` |
| `query.get_single()` | `query.single()`, which returns a `Result`; or the parameter `Single<..>` |
| `time.delta_seconds()` | `time.delta_secs()` |
| `timer.finished()` | `timer.is_finished()` |
| `Color::rgb(..)` | `Color::srgb(..)` |
| `JustifyText` | `Justify`, in `TextLayout { justify, linebreak }` |
| `font_size: 20.0` | `font_size: FontSize::Rem(..)` or another `FontSize` |
| `Entity::PLACEHOLDER` from an API | `Option<Entity>` |

A system with a `Single<..>` does not run when there is not exactly one match.

## Scenes with `bsn!`

```rust
fn spawn_screen(mut commands: Commands, art: Res<Art>) {
    let image = art.image.clone();
    commands.spawn_scene(bsn! {
        #ScoreScreen                               // the entity's Name
        Node { width: percent(100), row_gap: px(20) }
        DespawnOnExit<Screen>(Screen::Gameplay)
        Children [
            Text("Score")
            TextColor(palette::LABEL_TEXT)
            --                                     // the next child
            Sprite { image: {image} }              // a Rust expression goes in braces
            --
            @widget::button("Play", play)          // `@` includes a function that returns `impl Scene`
        ]
    });
}

fn play(_: On<PointerClick>, mut next: ResMut<NextState<Screen>>) {
    next.set(Screen::Gameplay);
}
```

- Write only the fields that differ from the default.
- A component in a scene needs `Default` and `Clone`.
- A variable that holds a component stands alone: `transform`. A variable that holds a scene takes `@`.
- `--` separates the entities of a list. Commas and parentheses there are the old form.
- `@on(system)` adds an observer to the entity.

## Messages and observers

- **A message** is for many readers, later in the frame: `writer.write(Sfx::Hit)`, `for m in reader.read()`.
- **An event** runs its observers at once: `commands.trigger(Share { .. })`, `app.add_observer(|e: On<Share>| ..)`.

## Order

```rust
app.configure_sets(FixedUpdate, (Play::Player, Play::Enemies).chain().in_set(PausableSystems));
app.add_systems(FixedUpdate, (spawn, fall, hit).chain().in_set(Play::Enemies));
```
