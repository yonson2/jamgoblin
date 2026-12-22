//! The decoded studio art must fit `decoded_budget_mib` in the worst case (design file 41).

use jg_app::studio::sprites::Manifest;

#[test]
fn the_worst_case_fits_the_budget() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/studio/manifest.toml"
    ))
    .unwrap();
    let manifest = Manifest::parse(&text).unwrap();
    let worst = manifest.worst_case_bytes();
    assert!(
        worst <= manifest.budget_bytes(),
        "the studio art needs {} KiB decoded, above the {} MiB budget",
        worst / 1024,
        manifest.decoded_budget_mib
    );
}

#[test]
fn room_variants_share_the_budgeted_dimensions() {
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

#[test]
fn station_loops_stay_inside_the_room_and_leave_space_for_labels() {
    let manifest = Manifest::load();
    for spec in &manifest.character {
        for animation in &spec.loops {
            let at_station = spec.id != "producer" && animation.state == "working";
            assert_eq!(animation.anchor.is_some(), at_station, "{}", spec.id);
            let [x, y] = animation.anchor.unwrap_or(spec.anchor);
            let half = spec.display_size / 2.;
            assert!(x >= half && x + half <= f32::from(manifest.room.width));
            assert!(y >= spec.display_size && y + 60. <= f32::from(manifest.room.height));
            if animation.state == "idle" {
                assert_eq!(animation.blink, [6, 7, 8]);
            }
        }
    }
}

#[test]
fn every_character_has_every_state() {
    let manifest = Manifest::load();
    assert_eq!(manifest.character.len(), 6);
    for character in &manifest.character {
        for state in jg_app::models::project::CharacterState::ALL {
            let spec = character
                .loop_spec(state)
                .unwrap_or_else(|| panic!("{} has no {state:?} loop", character.id));
            let names = (0..spec.frames)
                .map(|index| format!("{index:02}.png"))
                .chain(
                    spec.blink
                        .iter()
                        .map(|index| format!("blink-{index:02}.png")),
                );
            for name in names {
                let path = format!("{}/{}/{name}", character.id, state.as_str());
                assert!(
                    jg_app::studio::sprites::decode(&path).is_some(),
                    "{path} is missing"
                );
            }
        }
    }
}

#[test]
fn each_walk_connects_the_two_spots_and_has_a_frame_per_step() {
    for spec in Manifest::load().character {
        let route = spec.loops.iter().find(|s| s.state == "walk");
        if spec.id == "producer" {
            assert!(route.is_none());
            continue;
        }
        let walk = route.unwrap();
        assert_eq!(walk.path.len(), walk.frames as usize);
        assert_eq!(walk.path.first(), Some(&spec.anchor));
        let working = spec
            .loop_spec(jg_app::models::project::CharacterState::Working)
            .unwrap();
        assert_eq!(walk.path.last().copied(), working.anchor);
        for index in 0..walk.frames {
            let path = format!("{}/walk/{index:02}.png", spec.id);
            assert!(jg_app::assets::Studio::get(&path).is_some(), "{path}");
        }
    }
}

#[test]
fn visits_leave_and_return_to_the_idle_spot() {
    use jg_app::models::project::CharacterState;
    let manifest = Manifest::load();
    let mut routes = 0;
    for guest in &manifest.character {
        let mut visits = 0;
        for clip in &guest.loops {
            let Some(id) = clip.visit_host() else {
                continue;
            };
            let host = manifest.character(id).unwrap();
            let station = host
                .loop_spec(CharacterState::Working)
                .unwrap()
                .anchor
                .unwrap_or(host.anchor);
            assert_ne!(guest.id, host.id);
            assert_eq!(clip.frames as usize, clip.path.len());
            assert_eq!(clip.path.first(), clip.path.last());
            let [x, y] = clip.path[0];
            assert!((x - guest.anchor[0]).abs() < 1. && (y - guest.anchor[1]).abs() < 1.);
            let mut closest = f32::MAX;
            for (index, &[x, y]) in clip.path.iter().enumerate() {
                let file = format!("{}/{}/{index:02}.png", guest.id, clip.state);
                assert!(jg_app::assets::Studio::get(&file).is_some(), "{file}");
                assert!(y >= guest.display_size && y + 60. <= f32::from(manifest.room.height));
                assert!((x - station[0]) * (guest.anchor[0] - station[0]) > 0.);
                closest = closest.min((x - station[0]).abs());
            }
            assert!(
                (120.0..guest.display_size).contains(&closest),
                "{} to {id}: {closest}",
                guest.id
            );
            visits += 1;
        }
        assert!(visits > 0, "{} has no visits", guest.id);
        routes += visits;
    }
    assert_eq!(routes, 8);
}
