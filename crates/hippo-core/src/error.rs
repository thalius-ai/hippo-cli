use thiserror::Error;

pub type Result<T> = std::result::Result<T, Error>;

/// Errors carry a message a person can act on; no tokens or response bodies
/// beyond the server's own error text are ever included.
#[derive(Debug, Error)]
pub enum Error {
    #[error("Not signed in. Run `hippo login` first.")]
    NotSignedIn,

    #[error("Your sign-in has expired or was revoked. Run `hippo login` again.")]
    SessionExpired,

    #[error("Not enough credits: {0}")]
    OutOfCredits(String),

    #[error("No access: {0}")]
    Forbidden(String),

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Too many requests. Try again in {0} s.")]
    RateLimited(u64),

    #[error("{0}")]
    InvalidInput(String),

    #[error("Hippocampus answered {status}: {message}")]
    Api { status: u16, message: String },

    #[error("Sign-in failed: {0}")]
    Auth(String),

    #[error("Could not reach Hippocampus: {0}")]
    Network(String),

    #[error("Could not store the sign-in: {0}")]
    Storage(String),

    #[error("{0}")]
    Io(#[from] std::io::Error),

    #[error("Unexpected answer from Hippocampus: {0}")]
    Decode(String),

    /// The AI that writes chat answers failed; the message names the provider.
    #[error("{0}")]
    Ai(String),
}

impl Error {
    /// Stable exit codes, documented in `hippo --help`.
    pub fn exit_code(&self) -> i32 {
        match self {
            Error::InvalidInput(_) => 2,
            Error::NotSignedIn | Error::SessionExpired => 3,
            Error::OutOfCredits(_) => 4,
            Error::NotFound(_) => 5,
            Error::Forbidden(_) => 6,
            Error::RateLimited(_) => 7,
            Error::Network(_) => 8,
            _ => 1,
        }
    }
}

impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        // reqwest errors can include the URL; never the token, which lives in a header.
        let msg = if e.is_timeout() {
            "the request timed out".to_string()
        } else if e.is_connect() {
            "no connection".to_string()
        } else if e.is_decode() {
            return Error::Decode(e.without_url().to_string());
        } else {
            e.without_url().to_string()
        };
        Error::Network(msg)
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::Decode(e.to_string())
    }
}
