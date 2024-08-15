use std::fmt::{Display, Formatter};

#[derive(Debug)]
pub enum Error {
    ConversionFromPipedVideoFailed(piped::models::StreamItem),
    ConversionFromPipedChannelFailed(piped::models::ChannelInfo),
    ConversionFromPipedChannelItemFailed(piped::models::ChannelItem),
}

impl Display for Error {
    fn fmt(&self, fmt: &mut Formatter<'_>) -> Result<(), std::fmt::Error> {
        match self {
            Error::ConversionFromPipedVideoFailed(v) => {
                write!(fmt, "could not convert piped video {:?}", v)
            }
            Error::ConversionFromPipedChannelFailed(c) => {
                write!(fmt, "could not convert piped channel {:?}", c)
            }
            Error::ConversionFromPipedChannelItemFailed(c) => {
                write!(fmt, "could not convert piped channel item {:?}", c)
            }
        }
    }
}

impl std::error::Error for Error {}
