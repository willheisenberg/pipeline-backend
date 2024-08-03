use std::fmt::{Display, Formatter};

#[derive(Debug)]
pub enum Error {
    ProviderNotFound(&'static str),
}

impl Display for Error {
    fn fmt(&self, fmt: &mut Formatter<'_>) -> Result<(), std::fmt::Error> {
        match self {
            Error::ProviderNotFound(p) => writeln!(fmt, "provider not found: {}", p),
        }
    }
}

impl std::error::Error for Error {}
