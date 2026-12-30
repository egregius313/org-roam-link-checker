//! Ordered suppression filters consume queues before fixes run.
pub mod allowed_external_ids;
mod external_ids;
pub mod ignored_paths;

use crate::{configuration::Ignore, pipeline::AlertQueue};

pub use crate::errors::FilterError;
type Filter = fn(&dyn Ignore, AlertQueue) -> Result<AlertQueue, FilterError>;
const FILTERS: &[Filter] = &[ignored_paths::apply, allowed_external_ids::apply];

pub(crate) fn run(ignore: &dyn Ignore, mut input: AlertQueue) -> Result<AlertQueue, FilterError> {
    for filter in FILTERS {
        input = filter(ignore, input)?;
    }
    Ok(input)
}
