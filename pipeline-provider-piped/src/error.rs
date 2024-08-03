use std::fmt::{Display, Formatter};

#[derive(Debug)]
pub enum Error {
    ConversionFromPipedVideoFailed(piped::models::StreamItem),
}

impl Display for Error {
    fn fmt(&self, fmt: &mut Formatter<'_>) -> Result<(), std::fmt::Error> {
        match self {
            Error::ConversionFromPipedVideoFailed(v) => {
                write!(fmt, "could not convert piped video {:?}", v)
            }
        }
    }
}

impl std::error::Error for Error {}
