use std::io;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("path is outside the workspace: {0}")]
    OutsideWorkspace(String),
    #[error("invalid path: {0}")]
    InvalidPath(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("already exists: {0}")]
    AlreadyExists(String),
    #[error("not a drawing (expected a .excalidraw file): {0}")]
    NotADrawing(String),
    #[error("invalid drawing file {path}: {message}")]
    InvalidScene { path: String, message: String },
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("no workspace configured")]
    NoWorkspace,
    #[error("could not move to trash: {0}")]
    Trash(String),
    #[error("{context}: {source}")]
    Io {
        context: String,
        #[source]
        source: io::Error,
    },
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) trait IoContext<T> {
    fn ctx(self, context: impl FnOnce() -> String) -> Result<T>;
}

impl<T> IoContext<T> for io::Result<T> {
    fn ctx(self, context: impl FnOnce() -> String) -> Result<T> {
        self.map_err(|source| Error::Io {
            context: context(),
            source,
        })
    }
}
