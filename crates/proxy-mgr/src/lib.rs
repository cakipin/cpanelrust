//! Proxy & SSL Manager (`agentd` only). Dilarang diimpor oleh `panel-api`.
pub mod acme;
pub mod atomic;
pub mod branded_templates;
pub mod installer;
pub mod nginx;

pub use atomic::ProxyError;
pub use installer::{install_app, AppInstallOutcome, AppInstallSpec};
pub use nginx::{NginxManager, SiteProvisionSpec};
