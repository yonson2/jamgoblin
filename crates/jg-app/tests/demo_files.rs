//! `ProjectModel::needs_you` leaves out the demo files of a new game.

use std::path::Path;

use jg_app::models::project::{NeedsYou, ProjectModel};
use jg_protocol::jg_domain::asset::{BlockerReason, TEMPLATE_PLAN};
use jg_protocol::jg_domain::common::ProjectId;

fn blocked(model: &ProjectModel) -> usize {
    model
        .needs_you()
        .iter()
        .filter(|item| matches!(item, NeedsYou::Blocked(_)))
        .count()
}

#[test]
fn a_demo_file_does_not_wait_for_the_director_until_it_changes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/export-blocked")
        .canonicalize()
        .unwrap();
    let mut snapshot = jg_store::load_project(&root).unwrap();
    let id = ProjectId::from_canonical_path(&root.to_string_lossy());
    let before = blocked(&ProjectModel::from_snapshot(id.clone(), snapshot.clone()));

    let index = snapshot
        .assets
        .iter()
        .position(|asset| {
            asset.media.is_in("game") && asset.reason == Some(BlockerReason::NotCommercial)
        })
        .unwrap();
    let record = snapshot.assets[index].rights.as_mut().unwrap();
    record.parsed.as_mut().unwrap().plan = TEMPLATE_PLAN.to_owned();
    let model = ProjectModel::from_snapshot(id.clone(), snapshot.clone());
    assert_eq!(blocked(&model), before - 1);
    assert_eq!(model.rights_summary(), format!("Blocked: {before} files"));

    snapshot.assets[index].reason = Some(BlockerReason::StaleRecord);
    assert_eq!(blocked(&ProjectModel::from_snapshot(id, snapshot)), before);
}
