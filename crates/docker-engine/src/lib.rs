//! Docker Engine (`bollard` eksklusif di `agentd`) + Compose Policy Validator (`SEC-T05`, `SEC-T09`).
pub mod client;
pub mod policy;

pub use client::{ContainerInfo, DockerManager};
pub use policy::{validate_compose, DockerError};
