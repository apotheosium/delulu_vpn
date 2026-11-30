use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum Error {
    #[error("not a vless:// link")]
    NotVless,
    #[error("missing `{0}` in link")]
    MissingField(&'static str),
    #[error("unsupported {field}: {value}")]
    Unsupported { field: &'static str, value: String },
    #[error("invalid {field}: {value}")]
    Invalid { field: &'static str, value: String },
    #[error("invalid rule: {0}")]
    InvalidRule(String),
    #[error("config is empty: no profile")]
    NoProfile,
    #[error("database error: {0}")]
    Db(String),
}

impl From<rusqlite::Error> for Error {
    fn from(err: rusqlite::Error) -> Self {
        Error::Db(err.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;
