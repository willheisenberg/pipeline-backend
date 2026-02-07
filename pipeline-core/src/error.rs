use std::fmt::{Display, Formatter};

#[derive(Debug)]
pub enum Error {
    Networking(Box<dyn std::error::Error + Send + Sync>),
    ProviderSpecific(Box<dyn std::error::Error + Send + Sync>),
    UnsupportedOperation(&'static str),
}

impl Display for Error {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result<(), std::fmt::Error> {
        match self {
            Error::Networking(e) => write!(f, "networking error: {}", e),
            Error::ProviderSpecific(e) => write!(f, "provider-specific error: {}", e),
            Error::UnsupportedOperation(e) => write!(f, "unsupported operation: {}", e),
        }
    }
}

impl std::error::Error for Error {}
