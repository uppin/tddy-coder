//! Shared pixel and keysym helpers used by screensharing bridge implementations.

/// Convert an RGBA pixel buffer to ABGR (required by LiveKit's yuv_helper).
pub fn rgba_to_abgr(pixels: &[u8]) -> Vec<u8> {
    let mut abgr = Vec::with_capacity(pixels.len());
    for chunk in pixels.chunks_exact(4) {
        abgr.push(chunk[3]); // A
        abgr.push(chunk[2]); // B
        abgr.push(chunk[1]); // G
        abgr.push(chunk[0]); // R
    }
    abgr
}

pub use crate::api::char_to_keysym;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgba_to_abgr_swaps_channels() {
        let rgba = vec![10u8, 20, 30, 40];
        let abgr = rgba_to_abgr(&rgba);
        assert_eq!(abgr, vec![40, 30, 20, 10]);
    }

    #[test]
    fn char_to_keysym_ascii_passthrough() {
        assert_eq!(char_to_keysym('A'), Some(0x41));
        assert_eq!(char_to_keysym(' '), Some(0x20));
    }

    #[test]
    fn char_to_keysym_special_keys() {
        assert_eq!(char_to_keysym('\r'), Some(0xff0d));
        assert_eq!(char_to_keysym('\t'), Some(0xff09));
    }
}
