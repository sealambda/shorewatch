//! Error types shared across `beacon-core`.

use crate::frame::FrameError;
use crate::modem_proto::ProtoError;

/// Top-level error returned by fallible `core` APIs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreError {
    /// A caller-provided output buffer is too small.
    BufferFull,
    /// The per-sender sequence counter reached 2^24; re-provisioning required (6.5).
    SeqExhausted,
    /// The configuration is invalid (for example a tag ID outside the tag range).
    InvalidConfig,
    /// Frame encoding or decoding failed.
    Frame(FrameError),
    /// Modem protocol encoding or decoding failed.
    Proto(ProtoError),
}

impl From<FrameError> for CoreError {
    fn from(e: FrameError) -> Self {
        CoreError::Frame(e)
    }
}

impl From<ProtoError> for CoreError {
    fn from(e: ProtoError) -> Self {
        CoreError::Proto(e)
    }
}

impl core::fmt::Display for CoreError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            CoreError::BufferFull => f.write_str("output buffer full"),
            CoreError::SeqExhausted => f.write_str("sequence counter exhausted"),
            CoreError::InvalidConfig => f.write_str("invalid configuration"),
            CoreError::Frame(e) => write!(f, "frame: {e:?}"),
            CoreError::Proto(e) => write!(f, "modem protocol: {e:?}"),
        }
    }
}

impl core::error::Error for CoreError {}
