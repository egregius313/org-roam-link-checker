//! Suppress ID alerts using the allowed external note collections.
use crate::{configuration::Ignore, pipeline::AlertQueue, report::LinkKind};
use std::collections::HashSet;

pub(crate) use super::external_ids::load;
pub use crate::errors::ExternalIdError;
use crate::errors::FilterError;

pub(super) fn apply(ignore: &dyn Ignore, mut input: AlertQueue) -> Result<AlertQueue, FilterError> {
    if !input.iter().any(|alert| alert.kind == LinkKind::Id) {
        return Ok(input);
    }
    let external_ids: HashSet<_> = ignore
        .external_ids()?
        .into_iter()
        .map(|id| id.to_lowercase())
        .collect();
    let mut output = AlertQueue::new();
    while let Some(alert) = input.pop_front() {
        if alert.kind == LinkKind::Id {
            // Reports retain the database's quoted Lisp string.
            let id = serde_json::from_str::<String>(&alert.destination)
                .unwrap_or_else(|_| alert.destination.clone());
            if external_ids.contains(&id.to_lowercase()) {
                continue;
            }
        }
        output.push_back(alert);
    }
    Ok(output)
}
