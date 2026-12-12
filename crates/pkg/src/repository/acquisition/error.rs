use std::{fmt, io};
#[derive(Debug)]
pub enum AcquisitionError {
    InvalidUri,
    UnsupportedProtocol,
    DuplicateProtocol,
    InvalidResourcePath,
    NotFound,
    AccessDenied,
    AuthenticationRequired,
    LimitExceeded,
    Timeout,
    TransportSecurity,
    RedirectRejected,
    UnexpectedStatus(u16),
    Io(io::Error),
    Transport(Box<dyn std::error::Error + Send + Sync>),
}
impl fmt::Display for AcquisitionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "resource acquisition: {self:?}")
    }
}
impl std::error::Error for AcquisitionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            Self::Transport(e) => Some(e.as_ref()),
            _ => None,
        }
    }
}
impl From<io::Error> for AcquisitionError {
    fn from(e: io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::NotFound => Self::NotFound,
            io::ErrorKind::PermissionDenied => Self::AccessDenied,
            io::ErrorKind::TimedOut => Self::Timeout,
            _ => Self::Io(e),
        }
    }
}
