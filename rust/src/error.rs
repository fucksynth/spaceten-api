use crate::MediaId;
use std::fmt;
use std::time::Duration;

/// What every call in this crate returns.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Everything that can go wrong. Never carries the session, a password or a code.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum Error {
    /// The site couldn't be reached, the certificate didn't check out or the connection broke.
    Network(String),
    /// The site doesn't know who you are: no session, or it has expired.
    NotLoggedIn {
        /// The server's own words, usually `Sign in to continue.`
        detail: String,
    },
    /// This needs a captcha, or the one you sent was refused. Get a new one, show it to a person, try again.
    CaptchaNeeded {
        /// The server's own words, or ours if the call didn't get that far.
        detail: String,
    },
    /// Too many requests, http 429.
    RateLimited {
        /// The server's own words.
        detail: String,
        /// From the `Retry-After` header. The site wasn't seen sending one so far.
        retry_after: Option<Duration>,
    },
    /// The server said no for some other reason.
    Status {
        /// The http status.
        status: u16,
        /// The server's own words. For a validation error, all the messages in one line.
        detail: String,
        /// For a validation error (422): which fields and why.
        fields: Vec<FieldError>,
    },
    /// The answer wasn't what this crate expects.
    Parse {
        /// Which call, like `GET /people/someone`.
        endpoint: String,
        /// What didn't fit.
        message: String,
    },
    /// Caught before sending: it goes over one of the site's limits or makes no sense.
    /// See [`limits`](crate::limits).
    Invalid {
        /// Which field.
        field: &'static str,
        /// What's wrong with it.
        reason: String,
    },
    /// The server couldn't process an uploaded picture.
    MediaRejected(MediaId),
    /// The server is still processing the picture and we ran out of patience. You can keep waiting with
    /// [`Media::wait`](crate::api::Media::wait).
    MediaPending(MediaId),
}

/// One complaint from the server about one field.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct FieldError {
    /// Where, like `query.limit`.
    pub location: String,
    /// What's wrong.
    pub message: String,
    /// The machine-readable kind, like `less_than_equal`.
    pub kind: String,
}

impl Error {
    /// The http status, if the server answered with an error one and it's known.
    pub fn status(&self) -> Option<u16> {
        match self {
            Error::Status { status, .. } => Some(*status),
            Error::NotLoggedIn { .. } => Some(401),
            Error::RateLimited { .. } => Some(429),
            _ => None,
        }
    }

    /// Worth trying the same thing again later: network trouble, a rate limit, a server hiccup. After a write
    /// that failed on the network you can't know if it went through. Chat messages are the exception: they
    /// carry a [`client_id`](crate::OutgoingMessage::client_id) so a repeat doesn't show up twice.
    pub fn is_temporary(&self) -> bool {
        match self {
            Error::Network(_) | Error::RateLimited { .. } | Error::MediaPending(_) => true,
            Error::Status { status, .. } => *status >= 500,
            _ => false,
        }
    }

    pub(crate) fn invalid(field: &'static str, reason: impl Into<String>) -> Self {
        Error::Invalid { field, reason: reason.into() }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Network(m) => write!(f, "can't reach the site: {m}"),
            Error::NotLoggedIn { detail } => write!(f, "not signed in: {detail}"),
            Error::CaptchaNeeded { detail } => write!(f, "a captcha is needed: {detail}"),
            Error::RateLimited { detail, retry_after: Some(d) } => {
                write!(f, "too many requests, wait {} s: {detail}", d.as_secs())
            }
            Error::RateLimited { detail, .. } => write!(f, "too many requests: {detail}"),
            Error::Status { status, detail, .. } if detail.is_empty() => write!(f, "the site answered with {status}"),
            Error::Status { status, detail, .. } => write!(f, "{detail} ({status})"),
            Error::Parse { endpoint, message } => write!(f, "unexpected answer to {endpoint}: {message}"),
            Error::Invalid { field, reason } => write!(f, "{field}: {reason}"),
            Error::MediaRejected(id) => write!(f, "the site couldn't process picture {id}"),
            Error::MediaPending(id) => write!(f, "picture {id} is still being processed"),
        }
    }
}

impl std::error::Error for Error {}
