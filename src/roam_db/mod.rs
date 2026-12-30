//! Org-roam database storage types and database discovery.
pub mod discovery;
pub mod roam_file;

pub use discovery::resolve_org_roam_db_path;
pub use roam_file::RoamFile;
