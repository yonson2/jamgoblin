//! The director's answer about a file of the game that nobody knows the usage rights of.

use std::sync::Arc;

use jg_domain::asset::{
    AssetEntry, BlockerReason, Commercial, RightsRecord, StampedBy, write_rights,
};
use jg_domain::common::{Entry, RelPath};
use jg_protocol::{ReplyBody, ReplyResult};

use crate::projects::{LoadedProject, rejected};
use crate::runs;

const PLAN: &str = "The director's own answer";

/// Nobody knows, or the director said it before. The terms of a provider stay as they are.
fn can_answer(asset: &AssetEntry) -> bool {
    let own = asset
        .rights
        .as_ref()
        .and_then(Entry::ok)
        .is_some_and(|record| record.stamped_by == StampedBy::Director);
    match asset.reason {
        Some(
            BlockerReason::NoRecord | BlockerReason::StaleRecord | BlockerReason::RightsUnknown,
        ) => true,
        Some(BlockerReason::NotCommercial) | None => own,
        Some(BlockerReason::SourceBlocked(_)) => false,
    }
}

pub async fn answer(project: &Arc<LoadedProject>, media: RelPath, yours: bool) -> ReplyResult {
    if project.is_replayed() {
        return rejected("a replayed project is read-only");
    }
    let project = Arc::clone(project);
    let written = tokio::task::spawn_blocking(move || {
        project.write_items(|snapshot| {
            let mut assets = snapshot.assets.iter();
            let asset = assets
                .find(|asset| asset.media == media)
                .ok_or_else(|| format!("there is no file {media}"))?;
            if !can_answer(asset) {
                return Err("the usage rights of this file are known already".to_owned());
            }
            let (commercial, said) = if yours {
                (Commercial::Yes, "The director may use and sell this file.")
            } else {
                (Commercial::No, "The director may not sell this file.")
            };
            let record = RightsRecord {
                path: media.clone(),
                content_hash: asset.content_hash.clone(),
                sources: Vec::new(),
                plan: PLAN.to_owned(),
                commercial,
                evidence: said.to_owned(),
                terms_url: None,
                stamped_by: StampedBy::Director,
                stamped_at: runs::now(),
            };
            let path = format!(".jamgoblin/rights/{}.toml", asset.content_hash);
            Ok((vec![(RelPath::new(path), write_rights(&record))], ()))
        })
    });
    match written.await {
        Ok(Ok(())) => ReplyResult::Ok(ReplyBody::Done),
        Ok(Err(reason)) => rejected(reason),
        Err(error) => ReplyResult::Error {
            message: error.to_string(),
        },
    }
}
