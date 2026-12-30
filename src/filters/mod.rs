//! Ordered suppression filters consume queues before fixes run.
pub mod allowed_external_ids;
mod external_ids;
pub mod ignored_paths;

use crate::{configuration::Ignore, pipeline::AlertQueue};

type Filter = fn(&dyn Ignore, AlertQueue) -> anyhow::Result<AlertQueue>;
const FILTERS: &[Filter] = &[ignored_paths::apply, allowed_external_ids::apply];

pub(crate) fn run(ignore: &dyn Ignore, mut input: AlertQueue) -> anyhow::Result<AlertQueue> {
    for filter in FILTERS {
        input = filter(ignore, input)?;
    }
    Ok(input)
}
