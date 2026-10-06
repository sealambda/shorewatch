//! `Debug` and `Display` output that other code and operators rely on: key
//! material never reaches logs, frames print as hex, errors read as text.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use beacon_core::CoreError;
use beacon_core::crypto::Keys;
use beacon_core::frame::{FrameBuf, FrameError};
use beacon_core::modem_proto::ProtoError;

#[test]
fn keys_debug_is_redacted() {
    // The derived keys are secret (spec 6.4): `{:?}` must not print them.
    let keys = Keys::derive(&[0x2B; 16]);
    let s = format!("{keys:?}");
    assert_eq!(s, "Keys { .. }");
    for k in [keys.k_enc(), keys.k_mic()] {
        assert!(!s.contains(&hex::encode(k)));
        assert!(!s.contains(&format!("{:?}", k[0])));
    }
    assert_eq!(format!("{:?}", Some(&keys)), "Some(Keys { .. })");
}

#[test]
fn frame_buf_debug_is_hex() {
    let fb = FrameBuf::from_slice(&[0x01, 0xAB, 0x00, 0xFF]).unwrap();
    assert_eq!(format!("{fb:?}"), "FrameBuf(01ab00ff)");
    assert_eq!(format!("{:?}", FrameBuf::default()), "FrameBuf()");
}

#[test]
fn core_error_display() {
    assert_eq!(CoreError::BufferFull.to_string(), "output buffer full");
    assert_eq!(
        CoreError::SeqExhausted.to_string(),
        "sequence counter exhausted"
    );
    assert_eq!(
        CoreError::InvalidConfig.to_string(),
        "invalid configuration"
    );
    assert_eq!(
        CoreError::from(FrameError::BadMic).to_string(),
        "frame: BadMic"
    );
    assert_eq!(
        CoreError::from(ProtoError::Crc).to_string(),
        "modem protocol: Crc"
    );
    let e: &dyn std::error::Error = &CoreError::BufferFull;
    assert!(e.source().is_none());
}
