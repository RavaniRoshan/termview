use std::fmt;

pub const EXIT_USAGE: i32 = 2;
pub const EXIT_UNSUPPORTED_FORMAT: i32 = 3;
pub const EXIT_DECODE: i32 = 4;
pub const EXIT_RENDER: i32 = 5;
pub const EXIT_IO: i32 = 6;
pub const EXIT_LIMIT: i32 = 7;
// Exit code 8 is reserved for a future security violation class.
pub const EXIT_PROTOCOL_UNAVAILABLE: i32 = 9;
pub const EXIT_INTERNAL: i32 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    Usage,
    UnsupportedFormat,
    Decode,
    Render,
    Io,
    Limit,
    ProtocolUnavailable,
    Internal,
}

#[derive(Debug, Clone)]
pub struct Error {
    pub kind: ErrorKind,
    pub code: &'static str,
    pub message: String,
    pub detail: Option<String>,
}

impl Error {
    pub fn new(kind: ErrorKind, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            kind,
            code,
            message: message.into(),
            detail: None,
        }
    }

    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn usage(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Usage, "usage_error", message)
    }

    pub fn unsupported_format(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::UnsupportedFormat, "unsupported_format", message)
    }

    pub fn decode(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Decode, "decode_error", message)
    }

    pub fn render(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Render, "render_error", message)
    }

    pub fn io(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Io, "io_error", message)
    }

    pub fn limit(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Limit, "limit_exceeded", message)
    }

    pub fn protocol_unavailable(message: impl Into<String>) -> Self {
        Self::new(
            ErrorKind::ProtocolUnavailable,
            "protocol_unavailable",
            message,
        )
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Internal, "internal_error", message)
    }

    /// Preserve a structured `Error` carried inside an `io::Error` by a writer.
    pub fn from_io(err: std::io::Error) -> Self {
        if let Some(inner) = err.get_ref().and_then(|r| r.downcast_ref::<Error>()) {
            return inner.clone();
        }
        Self::io(err.to_string())
    }

    pub fn exit_code(&self) -> i32 {
        match self.kind {
            ErrorKind::Usage => EXIT_USAGE,
            ErrorKind::UnsupportedFormat => EXIT_UNSUPPORTED_FORMAT,
            ErrorKind::Decode => EXIT_DECODE,
            ErrorKind::Render => EXIT_RENDER,
            ErrorKind::Io => EXIT_IO,
            ErrorKind::Limit => EXIT_LIMIT,
            ErrorKind::ProtocolUnavailable => EXIT_PROTOCOL_UNAVAILABLE,
            ErrorKind::Internal => EXIT_INTERNAL,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)?;
        if let Some(detail) = &self.detail {
            write!(f, " ({detail})")?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(err: std::io::Error) -> Self {
        Self::io(err.to_string())
    }
}

impl From<serde_json::Error> for Error {
    fn from(err: serde_json::Error) -> Self {
        Self::internal(format!("JSON serialization failed: {err}"))
    }
}

impl From<image::ImageError> for Error {
    fn from(err: image::ImageError) -> Self {
        Self::decode(err.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_codes_are_stable() {
        assert_eq!(Error::usage("x").exit_code(), 2);
        assert_eq!(Error::unsupported_format("x").exit_code(), 3);
        assert_eq!(Error::decode("x").exit_code(), 4);
        assert_eq!(Error::render("x").exit_code(), 5);
        assert_eq!(Error::io("x").exit_code(), 6);
        assert_eq!(Error::limit("x").exit_code(), 7);
        assert_eq!(Error::protocol_unavailable("x").exit_code(), 9);
        assert_eq!(Error::internal("x").exit_code(), 10);
    }
}
