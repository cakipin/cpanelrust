//! Domain murni: entitas, RBAC, error. Tanpa driver DB/HTTP/OS.
pub mod docker;
pub mod error;
pub mod host_sec;
pub mod job;
pub mod rbac;
pub mod site;
pub mod user;

pub use error::DomainError;
pub use job::{can_transition, JobStatus};
pub use rbac::{authorize, Action, Actor, Role};
