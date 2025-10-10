use std::fmt::{Display, Formatter};

#[derive(Debug)]
pub enum ConversionError {
    Video(piped::models::StreamItem),
    Channel(piped::models::ChannelInfo),
    ChannelItem(piped::models::ChannelItem),
}

impl Display for ConversionError {
    fn fmt(&self, fmt: &mut Formatter<'_>) -> Result<(), std::fmt::Error> {
        match self {
            ConversionError::Video(v) => {
                write!(fmt, "could not convert piped video {:?}", v)
            }
            ConversionError::Channel(c) => {
                write!(fmt, "could not convert piped channel {:?}", c)
            }
            ConversionError::ChannelItem(c) => {
                write!(fmt, "could not convert piped channel item {:?}", c)
            }
        }
    }
}

impl std::error::Error for ConversionError {}
