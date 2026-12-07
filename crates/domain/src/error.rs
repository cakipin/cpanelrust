use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum DomainError {
    #[error("akses ditolak")]
    Forbidden,
    #[error("input tidak valid: {0}")]
    Invalid(&'static str),
}
