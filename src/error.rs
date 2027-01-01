// Imports
use core::array::TryFromSliceError;
use core::fmt::Display;
use core::num::ParseIntError;
use core::str::Utf8Error;
use std::fmt::Debug;
use std::io;

/// A parsing error
#[derive(thiserror::Error)]
pub struct SnParseErr<'input> {
    pos: usize,
    kind: SnParseErrKind<'input>,
}

impl<'input> Debug for SnParseErr<'input> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SnParseErr")
            .field("pos", &format_args!("0x{:x}", self.pos))
            .field("kind", &self.kind)
            .finish()
    }
}

impl<'input> Display for SnParseErr<'input> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Parse error at byte 0x{:x}: {}", self.pos, self.kind)
    }
}

impl<'input> SnParseErr<'input> {
    /// The position (data byte offset) at which the error occurred.
    pub fn pos(&self) -> usize {
        self.pos
    }

    /// More detailed error information.
    pub fn kind(&self) -> &SnParseErrKind<'_> {
        &self.kind
    }

    pub(crate) fn from_kind(pos: usize, kind: impl Into<SnParseErrKind<'input>>) -> Self {
        Self {
            pos,
            kind: kind.into(),
        }
    }

    pub(crate) fn oob(pos: usize) -> Self {
        Self {
            pos,
            kind: SnParseErrKind::OOB,
        }
    }
}

/// The parsing error kind.
#[derive(Debug, thiserror::Error)]
pub enum SnParseErrKind<'input> {
    /// Out of bounds
    #[error("Out of bounds")]
    OOB,
    /// Invalid UTF-8 encountered
    #[error("Invalid UTF-8 encountered during parsing: {0}")]
    UTF8Error(#[from] Utf8Error),
    /// Unsupported element encountered
    #[error("Unsupported element encountered: {0}")]
    UnsupportedMagic(&'input str),
    /// Unsupported note version
    #[error("Unsupported note version '{0}'")]
    UnsupportedNoteVersion(&'input str),
    /// Invalid Base64 encoding encountered
    #[error("Invalid Base64 encoding encountered during parsing: {0}")]
    Base64Error(#[from] base64::DecodeError),
    /// Error while parsing integer
    #[error("Error while parsing integer: {0}")]
    IntError(#[from] ParseIntError),
    /// Error while parsing key-value pair
    #[error("Error while parsing key-value pair: {0}")]
    KeyValueError(String),
    /// IO error encountered
    #[error("IO error encountered: {0}")]
    IoError(#[from] io::Error),
    /// Casting slice to array failed
    #[error("Casting slice to array failed: {0}")]
    CastSliceArrayError(#[from] TryFromSliceError),
    /// Casting vec to array failed
    #[error("Casting vec to array failed.")]
    CastVecArrayError,
}
