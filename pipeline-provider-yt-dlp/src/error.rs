#[derive(Debug)]
pub enum Error {
    Deserialization(serde_json::Error),
    Io(std::io::Error),
    ConvertVideo,
    ConvertChannel,
}

impl std::fmt::Display for Error {
    fn fmt(&self, fmt: &mut std::fmt::Formatter<'_>) -> Result<(), std::fmt::Error> {
        match self {
            Error::Deserialization(error) => {
                write!(fmt, "Failed deserialization of yt-dlp result: {error}")
            }
            Error::Io(error) => write!(fmt, "Failed to execute yt-dlp: {error}"),
            Error::ConvertVideo => write!(fmt, "Could not convert video to usable type"),
            Error::ConvertChannel => write!(fmt, "Could not convert video to usable type"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(val: std::io::Error) -> Error {
        Error::Io(val)
    }
}

impl From<serde_json::Error> for Error {
    fn from(val: serde_json::Error) -> Error {
        Error::Deserialization(val)
    }
}
