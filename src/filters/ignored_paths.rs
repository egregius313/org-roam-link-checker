//! Suppress file alerts for exactly ignored destinations.
use crate::errors::FilterError;
use crate::{configuration::Ignore, pipeline::AlertQueue, report::LinkKind};
use std::path::Path;

pub(super) fn apply(ignore: &dyn Ignore, mut input: AlertQueue) -> Result<AlertQueue, FilterError> {
    let mut output = AlertQueue::new();
    while let Some(alert) = input.pop_front() {
        if alert.kind != LinkKind::File || !ignore.exclude(Path::new(&alert.destination)) {
            output.push_back(alert);
        }
    }
    Ok(output)
}
