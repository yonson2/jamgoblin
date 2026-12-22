//! The studio art has every clip that the app plays, and the clips fit together.

use jg_app::assets::Studio;
use jg_app::models::project::CharacterState;
use jg_app::studio::sprites::{CharacterSpec, Manifest, SPRITE, still};

#[test]
fn room_variants_have_the_same_size() {
    for layer in Manifest::load().room.layers {
        for file in [&layer.file, layer.night.as_ref().expect("night room")] {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("assets/studio")
                .join(file);
            assert_eq!(
                image::image_dimensions(path).unwrap(),
                (u32::from(layer.width), u32::from(layer.height))
            );
        }
    }
}

fn station(spec: &CharacterSpec) -> [f32; 2] {
    let working = spec.loop_spec(CharacterState::Working).unwrap();
    working.anchor.unwrap_or(spec.anchor)
}

fn near([ax, ay]: [f32; 2], [bx, by]: [f32; 2]) -> bool {
    (ax - bx).abs() < 1.5 && (ay - by).abs() < 1.5
}

#[test]
fn every_character_has_every_clip() {
    let manifest = Manifest::load();
    assert_eq!(manifest.character.len(), 6);
    for character in &manifest.character {
        for state in [
            "idle", "mood", "waiting", "done", "working", "go", "home", "visit",
        ] {
            assert!(
                character.loops.iter().any(|c| c.state.starts_with(state)),
                "{} has no {state}",
                character.id
            );
        }
        for clip in &character.loops {
            let file = clip.file(&character.id);
            let data = Studio::get(&file).unwrap_or_else(|| panic!("{file} is missing"));
            assert_eq!(clip.fps, 60);
            // The IVF header has the number of frames.
            let frames = u32::from_le_bytes(data.data[24..28].try_into().unwrap());
            assert_eq!(frames as usize, clip.frames, "{file}");
            let pose = still(&character.id, clip, [256; 3]).unwrap();
            let size = pose.size(0);
            assert_eq!(
                (f64::from(size.width.0), f64::from(size.height.0)),
                (f64::from(clip.width), f64::from(clip.height)),
                "{file}"
            );
            assert!(clip.x >= 0. && clip.x + clip.width <= SPRITE, "{file}");
        }
    }
}

#[test]
fn loops_let_a_character_leave() {
    for spec in Manifest::load().character {
        for clip in spec.loops.iter().filter(|clip| clip.path.is_empty()) {
            // The longest wait before the character can answer a change.
            let mut last = 0;
            for exit in clip.exits.iter().copied().chain([clip.frames]) {
                assert!(
                    exit > last && exit - last <= 7 * 60,
                    "{} {}",
                    spec.id,
                    clip.state
                );
                last = exit;
            }
            let at_station = spec.id != "producer" && clip.state == "working";
            assert_eq!(clip.anchor.is_some(), at_station, "{}", spec.id);
        }
    }
}

#[test]
fn trips_connect_the_two_spots() {
    for spec in Manifest::load().character {
        for clip in spec.loops.iter().filter(|clip| !clip.path.is_empty()) {
            assert_eq!(clip.path.len(), clip.frames);
            let (start, end) = match clip.state.as_str() {
                "go" => (spec.anchor, station(&spec)),
                "home" => (station(&spec), spec.anchor),
                _ => (spec.anchor, spec.anchor),
            };
            let name = format!("{} {}", spec.id, clip.state);
            assert!(near(clip.path[0], start), "{name}: {:?}", clip.path[0]);
            let last = clip.path[clip.frames - 1];
            assert!(near(last, end), "{name}: {last:?}");
            for step in clip.path.windows(2) {
                let [a, b] = [step[0], step[1]];
                assert!((a[0] - b[0]).hypot(a[1] - b[1]) < 6., "{name}");
            }
        }
    }
}

#[test]
fn visits_stop_beside_the_host() {
    let manifest = Manifest::load();
    let mut visits = 0;
    for guest in &manifest.character {
        for clip in &guest.loops {
            let Some(host) = clip.visit_host() else {
                continue;
            };
            let host = manifest.character(host).unwrap();
            assert_ne!(guest.id, host.id);
            let [station, _] = station(host);
            let mut closest = f32::MAX;
            for &[x, y] in &clip.path {
                assert!(y >= guest.display_size && y + 60. <= f32::from(manifest.room.height));
                assert!((x - station) * (guest.anchor[0] - station) > 0.);
                closest = closest.min((x - station).abs());
            }
            assert!(
                (110.0..guest.display_size).contains(&closest),
                "{} to {}: {closest}",
                guest.id,
                host.id
            );
            visits += 1;
        }
    }
    assert_eq!(visits, 8);
}
