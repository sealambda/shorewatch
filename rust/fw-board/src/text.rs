//! A fixed-capacity text buffer implementing `core::fmt::Write`.

use core::fmt;

/// Stack string. Writes past capacity are truncated and flagged.
#[derive(Clone)]
pub struct TextBuf<const N: usize> {
    buf: [u8; N],
    len: usize,
    pub truncated: bool,
}

impl<const N: usize> Default for TextBuf<N> {
    fn default() -> Self {
        Self {
            buf: [0; N],
            len: 0,
            truncated: false,
        }
    }
}

impl<const N: usize> TextBuf<N> {
    pub fn as_bytes(&self) -> &[u8] {
        self.buf.get(..self.len).unwrap_or(&[])
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(self.as_bytes()).unwrap_or("")
    }

    pub fn clear(&mut self) {
        self.len = 0;
        self.truncated = false;
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl<const N: usize> fmt::Write for TextBuf<N> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for ch in s.chars() {
            let mut tmp = [0u8; 4];
            let enc = ch.encode_utf8(&mut tmp).as_bytes();
            match self.buf.get_mut(self.len..self.len + enc.len()) {
                Some(dst) => {
                    dst.copy_from_slice(enc);
                    self.len += enc.len();
                }
                None => {
                    self.truncated = true;
                    return Err(fmt::Error);
                }
            }
        }
        Ok(())
    }
}

impl<const N: usize> fmt::Debug for TextBuf<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::fmt::Write;

    #[test]
    fn writes_and_truncates() {
        let mut t: TextBuf<8> = TextBuf::default();
        write!(t, "id {}", 42).unwrap();
        assert_eq!(t.as_str(), "id 42");
        assert!(write!(t, "toolong").is_err());
        assert!(t.truncated);
        assert_eq!(t.as_str(), "id 42too");
    }
}
