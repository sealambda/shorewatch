//! Firmware image signing (spec 10.7, ADR 0102): the host half of
//! `beacon_core::fwimage`.

use std::path::Path;

use beacon_core::fwimage::{self, Expect, ImageError, ImageInfo};
use ed25519_dalek::{Signer, SigningKey};

/// Reads 32 bytes written as 64 hex digits; `#` starts a comment.
///
/// # Errors
///
/// The file cannot be read or holds anything but one key.
pub fn read_key(path: &Path) -> Result<[u8; 32], String> {
    let keys = read_keys(path)?;
    match keys.as_slice() {
        [k] => Ok(*k),
        _ => Err(format!("{}: expected exactly one key", path.display())),
    }
}

/// Reads one key per line, 64 hex digits each; `#` starts a comment.
///
/// # Errors
///
/// The file cannot be read or a line is not a key.
pub fn read_keys(path: &Path) -> Result<Vec<[u8; 32]>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse_keys(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Parses [`read_keys`]' format.
///
/// # Errors
///
/// A line is not 64 hex digits.
pub fn parse_keys(text: &str) -> Result<Vec<[u8; 32]>, String> {
    text.lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .filter(|l| !l.is_empty())
        .map(|l| {
            let mut k = [0u8; 32];
            hex::decode_to_slice(l, &mut k).map_err(|e| format!("bad key {l:?}: {e}"))?;
            Ok(k)
        })
        .collect()
}

/// The public key of a signing seed.
#[must_use]
pub fn public_key(seed: &[u8; 32]) -> [u8; 32] {
    SigningKey::from_bytes(seed).verifying_key().to_bytes()
}

/// Signs a raw image (`objcopy -O binary` of a firmware): checks it as the
/// bootloader would, apart from the signature, then appends the trailer.
/// Target and version come from the image itself.
///
/// # Errors
///
/// The image fails a check of spec 10.7.
pub fn sign(image: &[u8], seed: &[u8; 32]) -> Result<(Vec<u8>, ImageInfo), ImageError> {
    let image_len = u32::try_from(image.len()).map_err(|_| ImageError::Length)?;
    let mut src = image;
    let info = fwimage::check_image(&mut src, image_len)?;
    let mut file = image.to_vec();
    file.extend_from_slice(&fwimage::header_bytes(image_len));
    let signed_len = u32::try_from(file.len()).map_err(|_| ImageError::Length)?;
    let mut src = file.as_slice();
    let digest = fwimage::digest(&mut src, signed_len)?;
    file.extend_from_slice(&SigningKey::from_bytes(seed).sign(&digest).to_bytes());
    Ok((file, info))
}

/// Verifies a signed file under `keys`. Without `expect`, the target is the
/// file's own and any version passes.
///
/// # Errors
///
/// The first check of spec 10.7 that fails.
pub fn verify(
    file: &[u8],
    keys: &[[u8; 32]],
    expect: Option<Expect>,
) -> Result<ImageInfo, ImageError> {
    let file_len = u32::try_from(file.len()).map_err(|_| ImageError::Length)?;
    let expect = if let Some(e) = expect {
        e
    } else {
        let mut info = [0u8; fwimage::INFO_LEN];
        let mut src = file;
        fwimage::Source::read(&mut src, fwimage::INFO_OFFSET, &mut info)
            .map_err(|_| ImageError::Length)?;
        Expect {
            target: ImageInfo::parse(&info)?.target,
            min_version: 0,
        }
    };
    let mut src = file;
    fwimage::verify(&mut src, file_len, expect, keys)
}

/// A version as `MM.mm.pp`.
#[must_use]
pub fn version_str(v: u32) -> String {
    let [p, m, mj, _] = v.to_le_bytes();
    format!("{mj}.{m}.{p}")
}

#[cfg(test)]
mod tests {
    use beacon_core::fwimage::Target;
    use beacon_core::fwimage::layout::{ACTIVE_START, RAM_END};

    use super::*;

    fn image(target: Target, version: u32) -> Vec<u8> {
        let mut b = vec![0x5Au8; 0x180];
        b[..4].copy_from_slice(&RAM_END.to_le_bytes());
        b[4..8].copy_from_slice(&(ACTIVE_START + 0x121).to_le_bytes());
        b[0x100..0x110].copy_from_slice(&ImageInfo { target, version }.to_bytes());
        b
    }

    #[test]
    fn signs_and_verifies() {
        let seed = [3u8; 32];
        let (file, info) = sign(&image(Target::TagRevB, 0x0002_0001), &seed).unwrap();
        assert_eq!(file.len(), 0x180 + 76);
        assert_eq!(info.version, 0x0002_0001);
        assert_eq!(verify(&file, &[public_key(&seed)], None), Ok(info));
        assert_eq!(
            verify(&file, &[public_key(&[4u8; 32])], None),
            Err(ImageError::Signature)
        );
        let modem = Expect {
            target: Target::Modem,
            min_version: 0,
        };
        assert_eq!(
            verify(&file, &[public_key(&seed)], Some(modem)),
            Err(ImageError::Target)
        );
        assert_eq!(verify(&file[..10], &[], None), Err(ImageError::Length));
        assert_eq!(version_str(0x0002_0001), "2.0.1");
    }

    #[test]
    fn refuses_to_sign_a_bad_image() {
        let mut img = image(Target::Modem, 1);
        img[..4].copy_from_slice(&[0; 4]);
        assert_eq!(sign(&img, &[1; 32]).unwrap_err(), ImageError::Vectors);
        assert_eq!(
            sign(&img[..0x80], &[1; 32]).unwrap_err(),
            ImageError::Length
        );
    }

    #[test]
    fn key_files() {
        let k = "00".repeat(32);
        let text = format!("# dev key\n{k}  # trailing\n\n{}\n", "ff".repeat(32));
        let keys = parse_keys(&text).unwrap();
        assert_eq!(keys, vec![[0u8; 32], [0xFF; 32]]);
        assert!(parse_keys("abc").is_err());
    }
}
