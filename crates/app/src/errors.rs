use brokerage_core::errors::CoreError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("authentication failed: {0}")]
    AuthFailed(String),
    #[error("unauthorized")]
    Unauthorized,
    #[error("invalid token")]
    InvalidToken,
    #[error("{0}")]
    Core(#[from] CoreError),
    #[error("internal error: {0}")]
    Internal(String),
}
