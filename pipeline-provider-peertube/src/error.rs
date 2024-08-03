use std::fmt::{Display, Formatter};

#[derive(Debug)]
pub enum Error {
    ChannelIdNotInCorrectFormat,
    VideoIdNotInCorrectFormat,
}

impl Display for Error {
    fn fmt(&self, fmt: &mut Formatter<'_>) -> Result<(), std::fmt::Error> {
        match self {
            Error::ChannelIdNotInCorrectFormat => write!(fmt, "channel id not in correct format"),
            Error::VideoIdNotInCorrectFormat => write!(fmt, "video id not in correct format"),
        }
    }
}

impl std::error::Error for Error {}
