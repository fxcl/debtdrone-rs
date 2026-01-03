// Library error types
//
// Provides typed errors using thiserror for DebtDrone library.

use thiserror::Error;

/// Error type for DebtDrone library operations.
#[derive(Error, Debug)]
pub enum DebtDroneError {
    /// Error parsing a source file
    #[error("Failed to parse {file}: {reason}")]
    ParseError {
        file: String,
        reason: String,
    },

    /// File type is not supported for analysis
    #[error("Unsupported file type: {extension}")]
    UnsupportedFileType {
        extension: String,
    },

    /// Path is not a git repository
    #[error("Not a git repository: {path}")]
    NotAGitRepo {
        path: String,
    },

    /// IO error during file operations
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    /// Generic error with message
    #[error("{0}")]
    Other(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_error_display() {
        let err = DebtDroneError::ParseError {
            file: "test.rs".to_string(),
            reason: "invalid syntax".to_string(),
        };
        assert_eq!(err.to_string(), "Failed to parse test.rs: invalid syntax");
    }

    #[test]
    fn test_unsupported_file_type_display() {
        let err = DebtDroneError::UnsupportedFileType {
            extension: "xyz".to_string(),
        };
        assert_eq!(err.to_string(), "Unsupported file type: xyz");
    }

    #[test]
    fn test_not_a_git_repo_display() {
        let err = DebtDroneError::NotAGitRepo {
            path: "/tmp".to_string(),
        };
        assert_eq!(err.to_string(), "Not a git repository: /tmp");
    }

    #[test]
    fn test_other_error_display() {
        let err = DebtDroneError::Other("something went wrong".to_string());
        assert_eq!(err.to_string(), "something went wrong");
    }

    #[test]
    fn test_io_error_conversion() {
        let io_err = std::io::Error::new(std::io::ErrorKind::NotFound, "file not found");
        let err: DebtDroneError = io_err.into();
        assert!(matches!(err, DebtDroneError::Io(_)));
        assert_eq!(err.to_string(), "IO error: file not found");
    }
}
