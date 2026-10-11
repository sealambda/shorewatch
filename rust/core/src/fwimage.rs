//! Signed firmware images, format 1, and the bootloader ABI (spec 10.7,
//! ADR 0102).
//!
//! A signed file is `image ‖ header (12) ‖ signature (64)`. The image is the
//! application's flash from the ACTIVE origin; its 16-byte [`ImageInfo`] sits
//! at offset 0x100, right after the vector table. The signature is Ed25519
//! over the SHA-512 digest of `image ‖ header`: embassy-boot's scheme.
//!
//! The checks without a signature are always built, for the firmwares and
//! the signer; [`verify`] needs the `fw-verify` feature.

/// Flash layout of the RAK4631 (nRF52840, 1 MiB, 4 KiB pages), shared by the
/// bootloader, both firmwares and the signer. Frozen once units ship.
pub mod layout {
    pub const PAGE: u32 = 4096;
    pub const BOOT_START: u32 = 0x0000_0000;
    pub const BOOT_END: u32 = 0x0001_5000;
    /// embassy-boot's swap state.
    pub const STATE_START: u32 = BOOT_END;
    pub const STATE_END: u32 = 0x0001_6000;
    pub const ACTIVE_START: u32 = STATE_END;
    pub const ACTIVE_END: u32 = 0x0008_6000;
    /// One page larger than ACTIVE: the swap's scratch page.
    pub const DFU_START: u32 = ACTIVE_END;
    pub const DFU_END: u32 = 0x000F_7000;
    /// The trial image's confirmation token.
    pub const CONFIRM_START: u32 = DFU_END;
    pub const CONFIRM_END: u32 = 0x000F_8000;
    /// The tag's storage (spec 10.6, ADR 0033); never moves.
    pub const STORAGE_START: u32 = CONFIRM_END;
    pub const STORAGE_END: u32 = 0x0010_0000;
    pub const RAM_START: u32 = 0x2000_0000;
    pub const RAM_END: u32 = 0x2004_0000;

    pub const ACTIVE_LEN: u32 = ACTIVE_END - ACTIVE_START;
    pub const DFU_LEN: u32 = DFU_END - DFU_START;
    /// The bootloader blocks application writes below this address (ACL).
    pub const PROTECTED_END: u32 = ACTIVE_END;

    // embassy-boot's rules (`assert_partitions`, which would panic at boot)
    // and ours, checked when the crate builds.
    const _: () = {
        assert!(BOOT_END.is_multiple_of(PAGE));
        assert!(STATE_END.is_multiple_of(PAGE));
        assert!(ACTIVE_END.is_multiple_of(PAGE));
        assert!(DFU_END.is_multiple_of(PAGE));
        assert!(CONFIRM_END.is_multiple_of(PAGE));
        assert!(DFU_LEN == ACTIVE_LEN + PAGE);
        // A progress word (4 bytes) per swap and revert step, two steps per
        // page each way, plus the magic and the validity word.
        assert!((ACTIVE_LEN / PAGE) * 4 * 4 + 8 <= STATE_END - STATE_START);
        assert!(STORAGE_START == 0x000F_8000);
        assert!(STORAGE_END == 0x0010_0000);
    };
}

/// GPREGRET codes between the bootloader and the firmwares. GPREGRET
/// survives a soft reset (nRF52840 PS, retained registers); the
/// bootloader's codes cross a jump, not a reset.
pub mod handoff {
    /// Bootloader → firmware: just installed, not yet confirmed.
    pub const TRIAL: u8 = 0xB5;
    /// Bootloader → firmware: the trial did not confirm and was reverted.
    pub const ROLLED_BACK: u8 = 0xB6;
    /// Firmware → bootloader: enter DFU mode.
    pub const ENTER_DFU: u8 = 0xB7;
}

/// Image and trailer format.
pub const FORMAT: u8 = 1;
pub const INFO_MAGIC: [u8; 4] = *b"RBIM";
pub const HEADER_MAGIC: [u8; 4] = *b"RBSG";
pub const CONFIRM_MAGIC: [u8; 4] = *b"RBOK";
/// Image info offset: right after the 64-entry nRF52840 vector table.
pub const INFO_OFFSET: u32 = 0x100;
pub const INFO_LEN: usize = 16;
pub const HEADER_LEN: usize = 12;
pub const SIG_LEN: usize = 64;
pub const TRAILER_LEN: usize = HEADER_LEN + SIG_LEN;
/// Vector table and image info: the shortest image.
pub const MIN_IMAGE_LEN: u32 = INFO_OFFSET + 16;
/// Shortest and longest signed file.
pub const MIN_FILE_LEN: u32 = MIN_IMAGE_LEN + 76;
pub const MAX_FILE_LEN: u32 = layout::ACTIVE_LEN;
pub const CONFIRM_LEN: usize = 8;

const _: () = assert!(INFO_LEN == 16 && TRAILER_LEN == 76);

/// Which firmware an image is built for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Target {
    /// The tag on the RAK4631 reference kit.
    TagWisblock = 1,
    /// The tag on the rev B board.
    TagRevB = 2,
    /// The modem on the RAK4631 reference kit.
    Modem = 3,
}

impl Target {
    #[must_use]
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Self::TagWisblock),
            2 => Some(Self::TagRevB),
            3 => Some(Self::Modem),
            _ => None,
        }
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TagWisblock => "tag-wisblock",
            Self::TagRevB => "tag-rev-b",
            Self::Modem => "modem",
        }
    }
}

/// Why an image was refused, in the order the checks run (spec 10.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ImageError {
    /// Shorter than an image info plus a trailer, or longer than ACTIVE.
    Length,
    /// The trailer header: magic, format, reserved bytes or `image_len`.
    Header,
    /// The image info: magic, format, target code or reserved bytes.
    Info,
    /// Built for another target.
    Target,
    /// Older than the installed image.
    Downgrade,
    /// The initial stack pointer or the reset vector is out of range.
    Vectors,
    /// No trusted key verifies the signature.
    Signature,
    /// The flash could not be read.
    Read,
}

impl ImageError {
    /// The name used in the test vectors and logs.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Length => "length",
            Self::Header => "header",
            Self::Info => "info",
            Self::Target => "target",
            Self::Downgrade => "downgrade",
            Self::Vectors => "vectors",
            Self::Signature => "signature",
            Self::Read => "read",
        }
    }
}

/// The 16 bytes at [`INFO_OFFSET`]: `RBIM`, format, target, 2 reserved,
/// version (u32 LE), 4 reserved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ImageInfo {
    pub target: Target,
    /// `0x00MMmmpp`.
    pub version: u32,
}

impl ImageInfo {
    /// The bytes a firmware links at [`INFO_OFFSET`].
    #[must_use]
    pub const fn to_bytes(self) -> [u8; INFO_LEN] {
        let v = self.version.to_le_bytes();
        [
            INFO_MAGIC[0],
            INFO_MAGIC[1],
            INFO_MAGIC[2],
            INFO_MAGIC[3],
            FORMAT,
            self.target as u8,
            0,
            0,
            v[0],
            v[1],
            v[2],
            v[3],
            0,
            0,
            0,
            0,
        ]
    }

    /// Parses image info.
    ///
    /// # Errors
    ///
    /// [`ImageError::Info`] for a wrong magic, format, target code or a
    /// non-zero reserved byte.
    pub fn parse(b: &[u8; INFO_LEN]) -> Result<Self, ImageError> {
        let [
            m0,
            m1,
            m2,
            m3,
            format,
            target,
            r0,
            r1,
            v0,
            v1,
            v2,
            v3,
            r2,
            r3,
            r4,
            r5,
        ] = *b;
        let reserved_zero = [r0, r1, r2, r3, r4, r5] == [0; 6];
        match Target::from_u8(target) {
            Some(target) if [m0, m1, m2, m3] == INFO_MAGIC && format == FORMAT && reserved_zero => {
                Ok(Self {
                    target,
                    version: u32::from_le_bytes([v0, v1, v2, v3]),
                })
            }
            _ => Err(ImageError::Info),
        }
    }
}

/// The 12-byte trailer header: `RBSG`, format, 3 reserved, `image_len` (u32 LE).
#[must_use]
pub const fn header_bytes(image_len: u32) -> [u8; HEADER_LEN] {
    let l = image_len.to_le_bytes();
    [
        HEADER_MAGIC[0],
        HEADER_MAGIC[1],
        HEADER_MAGIC[2],
        HEADER_MAGIC[3],
        FORMAT,
        0,
        0,
        0,
        l[0],
        l[1],
        l[2],
        l[3],
    ]
}

/// Parses a trailer header and returns `image_len`.
///
/// # Errors
///
/// [`ImageError::Header`] for a wrong magic, format or a non-zero reserved byte.
pub fn parse_header(b: &[u8; HEADER_LEN]) -> Result<u32, ImageError> {
    let [m0, m1, m2, m3, format, r0, r1, r2, l0, l1, l2, l3] = *b;
    if [m0, m1, m2, m3] == HEADER_MAGIC && format == FORMAT && [r0, r1, r2] == [0; 3] {
        Ok(u32::from_le_bytes([l0, l1, l2, l3]))
    } else {
        Err(ImageError::Header)
    }
}

/// The token a confirmed trial writes at the start of CONFIRM.
#[must_use]
pub const fn confirm_token(version: u32) -> [u8; CONFIRM_LEN] {
    let v = version.to_le_bytes();
    [
        CONFIRM_MAGIC[0],
        CONFIRM_MAGIC[1],
        CONFIRM_MAGIC[2],
        CONFIRM_MAGIC[3],
        v[0],
        v[1],
        v[2],
        v[3],
    ]
}

/// A plausible Cortex-M vector table for an image of `image_len` bytes at
/// ACTIVE: the stack pointer in RAM, a Thumb reset vector past the image info.
#[must_use]
pub fn vectors_ok(sp: u32, reset: u32, image_len: u32) -> bool {
    let code_start = layout::ACTIVE_START.saturating_add(MIN_IMAGE_LEN);
    let code_end = layout::ACTIVE_START.saturating_add(image_len);
    let entry = reset & !1;
    sp > layout::RAM_START
        && sp <= layout::RAM_END
        && reset & 1 == 1
        && entry >= code_start
        && entry < code_end
}

/// The flash, or a slice, could not supply the bytes asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadError;

/// Reads image bytes: a flash partition in the bootloader, a slice elsewhere.
pub trait Source {
    /// Fills `buf` from `offset`.
    ///
    /// # Errors
    ///
    /// The bytes could not be read.
    fn read(&mut self, offset: u32, buf: &mut [u8]) -> Result<(), ReadError>;
}

impl Source for &[u8] {
    fn read(&mut self, offset: u32, buf: &mut [u8]) -> Result<(), ReadError> {
        let start = usize::try_from(offset).map_err(|_| ReadError)?;
        let end = start.checked_add(buf.len()).ok_or(ReadError)?;
        buf.copy_from_slice(self.get(start..end).ok_or(ReadError)?);
        Ok(())
    }
}

/// What the receiving bootloader expects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Expect {
    pub target: Target,
    /// The installed image's version; 0 when none is installed.
    pub min_version: u32,
}

fn read_array<S: Source, const N: usize>(src: &mut S, offset: u32) -> Result<[u8; N], ImageError> {
    let mut b = [0u8; N];
    src.read(offset, &mut b)
        .map_err(|ReadError| ImageError::Read)?;
    Ok(b)
}

/// Reads and checks the image info and vector table of an `image_len`-byte
/// image (checks 3 and 6 of spec 10.7). The signer runs this on a raw image.
///
/// # Errors
///
/// [`ImageError::Length`], [`ImageError::Info`], [`ImageError::Vectors`] or
/// [`ImageError::Read`].
pub fn check_image<S: Source>(src: &mut S, image_len: u32) -> Result<ImageInfo, ImageError> {
    let max_image = MAX_FILE_LEN.saturating_sub(76);
    if !(MIN_IMAGE_LEN..=max_image).contains(&image_len) {
        return Err(ImageError::Length);
    }
    let info = ImageInfo::parse(&read_array(src, INFO_OFFSET)?)?;
    let [s0, s1, s2, s3, r0, r1, r2, r3] = read_array::<S, 8>(src, 0)?;
    let sp = u32::from_le_bytes([s0, s1, s2, s3]);
    let reset = u32::from_le_bytes([r0, r1, r2, r3]);
    if vectors_ok(sp, reset, image_len) {
        Ok(info)
    } else {
        Err(ImageError::Vectors)
    }
}

/// Checks 1–6 of spec 10.7 on a signed file of `file_len` bytes: everything
/// but the signature. Returns the image info and `image_len`.
///
/// # Errors
///
/// The first check that fails.
pub fn check_unsigned<S: Source>(
    src: &mut S,
    file_len: u32,
    expect: Expect,
) -> Result<(ImageInfo, u32), ImageError> {
    if !(MIN_FILE_LEN..=MAX_FILE_LEN).contains(&file_len) {
        return Err(ImageError::Length);
    }
    // In range: file_len >= MIN_FILE_LEN > 76.
    let image_len = file_len.saturating_sub(76);
    if parse_header(&read_array(src, image_len)?)? != image_len {
        return Err(ImageError::Header);
    }
    let info = ImageInfo::parse(&read_array(src, INFO_OFFSET)?)?;
    if info.target != expect.target {
        return Err(ImageError::Target);
    }
    if info.version < expect.min_version {
        return Err(ImageError::Downgrade);
    }
    check_image(src, image_len).map(|i| (i, image_len))
}

/// SHA-512 of bytes `0..len`, read in 256-byte chunks.
///
/// # Errors
///
/// [`ImageError::Read`].
#[cfg(feature = "fw-verify")]
pub fn digest<S: Source>(src: &mut S, len: u32) -> Result<[u8; 64], ImageError> {
    use sha2::{Digest, Sha512};
    let mut h = Sha512::new();
    let mut chunk = [0u8; 256];
    let mut off = 0u32;
    // p10: allow R2 -- bounded: `off` grows by at least 1 each pass up to `len`
    while off < len {
        let n = len.saturating_sub(off).min(256);
        let part = chunk.get_mut(..n as usize).ok_or(ImageError::Read)?;
        src.read(off, part).map_err(|ReadError| ImageError::Read)?;
        h.update(&*part);
        off = off.saturating_add(n);
    }
    Ok(h.finalize().into())
}

/// Every check of spec 10.7, the signature last: the file is accepted when
/// one of `keys` verifies it. Returns the image info.
///
/// # Errors
///
/// The first check that fails.
#[cfg(feature = "fw-verify")]
pub fn verify<S: Source>(
    src: &mut S,
    file_len: u32,
    expect: Expect,
    keys: &[[u8; 32]],
) -> Result<ImageInfo, ImageError> {
    use ed25519_dalek::{Signature, VerifyingKey};
    let (info, image_len) = check_unsigned(src, file_len, expect)?;
    let signed_len = image_len.saturating_add(12);
    let sig = Signature::from_bytes(&read_array(src, signed_len)?);
    let msg = digest(src, signed_len)?;
    let ok = keys
        .iter()
        .any(|k| VerifyingKey::from_bytes(k).is_ok_and(|vk| vk.verify_strict(&msg, &sig).is_ok()));
    if ok {
        Ok(info)
    } else {
        Err(ImageError::Signature)
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects)]
mod tests {
    use super::layout::*;
    use super::*;

    /// A minimal image: vector table, image info, a few bytes of "code".
    fn image(target: Target, version: u32, len: usize) -> [u8; 512] {
        let mut b = [0xA5u8; 512];
        b[..4].copy_from_slice(&RAM_END.to_le_bytes());
        b[4..8].copy_from_slice(&(ACTIVE_START + 0x111).to_le_bytes());
        b[0x100..0x110].copy_from_slice(&ImageInfo { target, version }.to_bytes());
        assert!(len <= 512);
        b
    }

    fn file(img: &[u8], image_len: u32) -> [u8; 600] {
        let mut f = [0u8; 600];
        let n = image_len as usize;
        f[..n].copy_from_slice(&img[..n]);
        f[n..n + 12].copy_from_slice(&header_bytes(image_len));
        f
    }

    const EXPECT: Expect = Expect {
        target: Target::Modem,
        min_version: 0x0100,
    };

    #[test]
    fn info_round_trips_and_rejects_every_corruption() {
        for t in [Target::TagWisblock, Target::TagRevB, Target::Modem] {
            let info = ImageInfo {
                target: t,
                version: 0x0001_0203,
            };
            assert_eq!(ImageInfo::parse(&info.to_bytes()), Ok(info));
            assert_eq!(Target::from_u8(t as u8), Some(t));
            for i in 0..INFO_LEN {
                // The version bytes are free; every other byte is checked.
                if (8..12).contains(&i) {
                    continue;
                }
                let mut b = info.to_bytes();
                b[i] ^= 0x40;
                assert_eq!(ImageInfo::parse(&b), Err(ImageError::Info), "byte {i}");
            }
        }
        let mut b = ImageInfo {
            target: Target::Modem,
            version: 1,
        }
        .to_bytes();
        b[5] = 0;
        assert_eq!(ImageInfo::parse(&b), Err(ImageError::Info));
        assert_eq!(Target::from_u8(4), None);
    }

    #[test]
    fn header_round_trips_and_rejects_every_corruption() {
        assert_eq!(parse_header(&header_bytes(0x1234_5678)), Ok(0x1234_5678));
        for i in 0..8 {
            let mut b = header_bytes(300);
            b[i] ^= 0x01;
            assert_eq!(parse_header(&b), Err(ImageError::Header), "byte {i}");
        }
    }

    #[test]
    fn names() {
        assert_eq!(Target::TagWisblock.name(), "tag-wisblock");
        assert_eq!(Target::TagRevB.name(), "tag-rev-b");
        assert_eq!(Target::Modem.name(), "modem");
        let all = [
            (ImageError::Length, "length"),
            (ImageError::Header, "header"),
            (ImageError::Info, "info"),
            (ImageError::Target, "target"),
            (ImageError::Downgrade, "downgrade"),
            (ImageError::Vectors, "vectors"),
            (ImageError::Signature, "signature"),
            (ImageError::Read, "read"),
        ];
        for (e, s) in all {
            assert_eq!(e.as_str(), s);
        }
    }

    #[test]
    fn sizes_are_the_spec_values() {
        // Spec 10.7: the image info at 0x100, 16 bytes; the trailer 12 + 64.
        assert_eq!(MIN_IMAGE_LEN, 0x110);
        assert_eq!(MIN_FILE_LEN, 0x110 + 76);
        assert_eq!(MAX_FILE_LEN, 448 * 1024);
    }

    #[test]
    fn reserved_bytes_must_all_be_zero() {
        // Two equal non-zero bytes: caught however the check combines them.
        let mut b = ImageInfo {
            target: Target::Modem,
            version: 1,
        }
        .to_bytes();
        b[6] = 1;
        b[7] = 1;
        assert_eq!(ImageInfo::parse(&b), Err(ImageError::Info));
        let mut b = ImageInfo {
            target: Target::Modem,
            version: 1,
        }
        .to_bytes();
        for i in [6, 7, 12, 13, 14, 15] {
            b[i] = 0x80;
        }
        assert_eq!(ImageInfo::parse(&b), Err(ImageError::Info));
        let mut h = header_bytes(300);
        h[5] = 2;
        h[6] = 2;
        assert_eq!(parse_header(&h), Err(ImageError::Header));
    }

    #[test]
    fn confirm_token_layout() {
        assert_eq!(&confirm_token(0x0102_0304), b"RBOK\x04\x03\x02\x01");
    }

    #[test]
    fn vector_bounds() {
        let len = 0x200;
        let reset = ACTIVE_START + MIN_IMAGE_LEN + 1;
        assert!(vectors_ok(RAM_END, reset, len));
        assert!(vectors_ok(RAM_START + 4, reset, len));
        assert!(!vectors_ok(RAM_START, reset, len));
        assert!(!vectors_ok(RAM_END + 4, reset, len));
        assert!(!vectors_ok(RAM_END, reset - 1, len), "not Thumb");
        assert!(
            !vectors_ok(RAM_END, reset - 2, len),
            "inside the image info"
        );
        assert!(vectors_ok(RAM_END, ACTIVE_START + len - 1, len));
        assert!(
            !vectors_ok(RAM_END, ACTIVE_START + len + 1, len),
            "past the image"
        );
        assert!(!vectors_ok(0xFFFF_FFFF, 0xFFFF_FFFF, len), "erased flash");
    }

    #[test]
    fn slice_source_bounds() {
        let data = [1u8, 2, 3];
        let mut s: &[u8] = &data;
        let mut b = [0u8; 2];
        assert_eq!(s.read(1, &mut b), Ok(()));
        assert_eq!(b, [2, 3]);
        assert_eq!(s.read(2, &mut b), Err(ReadError));
        assert_eq!(s.read(u32::MAX, &mut b), Err(ReadError));
    }

    #[test]
    fn unsigned_checks_in_order() {
        let img = image(Target::Modem, 0x0100, 300);
        let f = file(&img, 300);
        let ok = |f: &[u8], len: u32, e: Expect| {
            let mut s: &[u8] = f;
            check_unsigned(&mut s, len, e)
        };
        let info = ImageInfo {
            target: Target::Modem,
            version: 0x0100,
        };
        assert_eq!(ok(&f, 376, EXPECT), Ok((info, 300)));
        assert_eq!(ok(&f, MIN_FILE_LEN - 1, EXPECT), Err(ImageError::Length));
        assert_eq!(ok(&f, MAX_FILE_LEN + 1, EXPECT), Err(ImageError::Length));
        // image_len that disagrees with the file length.
        assert_eq!(ok(&f, 377, EXPECT), Err(ImageError::Header));
        let mut g = f;
        g[300 + 8] = 0x2D;
        assert_eq!(ok(&g, 376, EXPECT), Err(ImageError::Header));
        let mut g = f;
        g[0x100] = b'X';
        assert_eq!(ok(&g, 376, EXPECT), Err(ImageError::Info));
        let wrong = Expect {
            target: Target::TagRevB,
            ..EXPECT
        };
        assert_eq!(ok(&f, 376, wrong), Err(ImageError::Target));
        let newer = Expect {
            min_version: 0x0101,
            ..EXPECT
        };
        assert_eq!(ok(&f, 376, newer), Err(ImageError::Downgrade));
        let mut g = f;
        g[..4].copy_from_slice(&[0xFF; 4]);
        assert_eq!(ok(&g, 376, EXPECT), Err(ImageError::Vectors));
        // A file shorter than the length it claims: the reads fail.
        assert_eq!(ok(&f[..100], 376, EXPECT), Err(ImageError::Read));
        let mut short: &[u8] = &f[..0x108];
        assert_eq!(check_image(&mut short, 300), Err(ImageError::Read));
        let mut s: &[u8] = &f;
        assert_eq!(
            check_image(&mut s, MIN_IMAGE_LEN - 1),
            Err(ImageError::Length)
        );
        assert_eq!(
            check_image(&mut s, MAX_FILE_LEN - 75),
            Err(ImageError::Length)
        );
    }

    #[cfg(feature = "fw-verify")]
    mod signed {
        use ed25519_dalek::{Signer, SigningKey};

        use super::*;

        fn sign(f: &mut [u8; 600], image_len: u32, key: &SigningKey) {
            let n = image_len as usize + 12;
            let mut s: &[u8] = &f[..];
            let msg = digest(&mut s, n as u32).unwrap();
            f[n..n + 64].copy_from_slice(&key.sign(&msg).to_bytes());
        }

        #[test]
        fn verifies_under_any_trusted_key_and_nothing_else() {
            let key = SigningKey::from_bytes(&[7u8; 32]);
            let other = SigningKey::from_bytes(&[8u8; 32])
                .verifying_key()
                .to_bytes();
            let mut f = file(&image(Target::Modem, 0x0100, 300), 300);
            sign(&mut f, 300, &key);
            let pk = key.verifying_key().to_bytes();
            let v = |f: &[u8], keys: &[[u8; 32]]| {
                let mut s: &[u8] = f;
                verify(&mut s, 376, EXPECT, keys)
            };
            assert!(v(&f, &[other, pk]).is_ok());
            assert_eq!(v(&f, &[other]), Err(ImageError::Signature));
            assert_eq!(v(&f, &[]), Err(ImageError::Signature));
            // Not a curve point: skipped, not an error.
            assert_eq!(v(&f, &[[0xFF; 32]]), Err(ImageError::Signature));
            for i in [0x120, 0x12B, 300 + 12, 375] {
                let mut g = f;
                g[i] ^= 1;
                assert_eq!(v(&g, &[pk]), Err(ImageError::Signature), "byte {i}");
            }
            let mut g = f;
            g[0x100] ^= 1;
            assert_eq!(v(&g, &[pk]), Err(ImageError::Info));
            assert_eq!(v(&f[..370], &[pk]), Err(ImageError::Read));
        }

        #[test]
        fn digest_reads_in_chunks() {
            let data = [0x61u8; 600];
            let mut s: &[u8] = &data;
            let d = digest(&mut s, 600).unwrap();
            let mut t: &[u8] = &data;
            assert_ne!(d, digest(&mut t, 599).unwrap());
            let mut short: &[u8] = &data[..10];
            assert_eq!(digest(&mut short, 600), Err(ImageError::Read));
        }
    }
}
