use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type)]
pub struct AppError {
    pub code: String,
    pub message: String,
}

impl AppError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new("not_found", message)
    }

    pub fn io(message: impl Into<String>) -> Self {
        Self::new("io", message)
    }

    pub fn parse(message: impl Into<String>) -> Self {
        Self::new("parse", message)
    }

    pub fn device(message: impl Into<String>) -> Self {
        Self::new("device", message)
    }

    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::new("invalid_argument", message)
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new("internal", message)
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for AppError {}

impl From<std::io::Error> for AppError {
    fn from(err: std::io::Error) -> Self {
        AppError::io(err.to_string())
    }
}

impl<T> From<std::sync::PoisonError<T>> for AppError {
    fn from(err: std::sync::PoisonError<T>) -> Self {
        AppError::internal(format!("Lock poisoned: {}", err))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_app_error_creation_and_serialization() {
        let err = AppError::not_found("Song not found");
        assert_eq!(err.code, "not_found");
        assert_eq!(err.message, "Song not found");
        assert_eq!(err.to_string(), "not_found: Song not found");

        let serialized = serde_json::to_string(&err).unwrap();
        assert!(serialized.contains(r#""code":"not_found""#));
        assert!(serialized.contains(r#""message":"Song not found""#));

        let deserialized: AppError = serde_json::from_str(&serialized).unwrap();
        assert_eq!(deserialized.code, "not_found");
        assert_eq!(deserialized.message, "Song not found");
    }

    #[test]
    fn test_error_code_constructors() {
        assert_eq!(AppError::io("read fail").code, "io");
        assert_eq!(AppError::parse("bad syntax").code, "parse");
        assert_eq!(AppError::device("no mic").code, "device");
        assert_eq!(AppError::internal("panic").code, "internal");
    }
}
