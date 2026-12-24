//! The payload of a `GIT binary patch`: base85 armour over a zlib stream, in `literal`
//! (the whole content) and `delta` (against the preimage) forms. The stub generates
//! literals only — a valid but uncompressed zlib stream — and reads both forms, so a
//! patch real git wrote applies here and a patch the stub writes applies in real git.

use crate::fail::{Fail, R};

const ALPHABET: &[u8; 85] =
    b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz!#$%&()*+-;<=>?@^_`{|}~";

fn bad() -> Fail {
    Fail::fatal("corrupt binary patch")
}

/// Decode one armoured payload (its `literal`/`delta` body lines, blank line excluded).
pub fn decode_payload(lines: &[&str]) -> R<Vec<u8>> {
    let mut data = Vec::new();
    for line in lines {
        let bytes = line.as_bytes();
        if bytes.is_empty() {
            return Err(bad());
        }
        let count = match bytes[0] {
            c @ b'A'..=b'Z' => (c - b'A' + 1) as usize,
            c @ b'a'..=b'z' => (c - b'a' + 27) as usize,
            _ => return Err(bad()),
        };
        let mut at = 1;
        let mut left = count;
        while left > 0 {
            let take = left.min(4);
            // Every group is five characters, a short final group included: its
            // value is the group's bytes padded with zeros (git's own armour).
            let group = &bytes[at..at + 5.min(bytes.len() - at)];
            if group.len() != 5 {
                return Err(bad());
            }
            let mut value: u32 = 0;
            for c in group {
                let digit = ALPHABET.iter().position(|a| a == c).ok_or_else(bad)? as u32;
                value = value
                    .checked_mul(85)
                    .and_then(|v| v.checked_add(digit))
                    .ok_or_else(bad)?;
            }
            let all = value.to_be_bytes();
            data.extend_from_slice(&all[..take]);
            at += 5;
            left -= take;
        }
        if at != bytes.len() {
            return Err(bad());
        }
    }
    inflate(&data)
}

/// Armour `content` as a `literal` payload's body lines.
pub fn encode_literal(content: &[u8]) -> String {
    let stream = zlib_stored(content);
    let mut out = String::new();
    for chunk in stream.chunks(52) {
        let n = chunk.len();
        let head = if n <= 26 {
            (b'A' + (n as u8 - 1)) as char
        } else {
            (b'a' + (n as u8 - 27)) as char
        };
        out.push(head);
        for group in chunk.chunks(4) {
            let mut value: u32 = 0;
            for i in 0..4 {
                value = (value << 8) | group.get(i).copied().unwrap_or(0) as u32;
            }
            let mut chars = [0u8; 5];
            let mut v = value;
            for i in (0..5).rev() {
                chars[i] = ALPHABET[(v % 85) as usize];
                v /= 85;
            }
            out.push_str(std::str::from_utf8(&chars).unwrap());
        }
        out.push('\n');
    }
    out
}

/// A zlib stream holding `content` in stored (uncompressed) deflate blocks.
fn zlib_stored(content: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    let mut chunks = content.chunks(65535).peekable();
    if chunks.peek().is_none() {
        out.extend_from_slice(&[0x01, 0x00, 0x00, 0xFF, 0xFF]);
    }
    while let Some(chunk) = chunks.next() {
        let last = chunks.peek().is_none();
        out.push(if last { 0x01 } else { 0x00 });
        let len = chunk.len() as u16;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(chunk);
    }
    out.extend_from_slice(&adler32(content).to_be_bytes());
    out
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for byte in data {
        a = (a + *byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

/// Apply a git binary delta (`base` is the preimage) and return the postimage.
pub fn apply_delta(base: &[u8], delta: &[u8]) -> R<Vec<u8>> {
    let mut at = 0;
    let take_varint = |at: &mut usize| -> R<usize> {
        let mut value = 0usize;
        let mut shift = 0;
        loop {
            let byte = *delta.get(*at).ok_or_else(bad)?;
            *at += 1;
            value |= ((byte & 0x7F) as usize) << shift;
            shift += 7;
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
    };
    if take_varint(&mut at)? != base.len() {
        return Err(bad());
    }
    let target = take_varint(&mut at)?;
    let mut out = Vec::with_capacity(target);
    while at < delta.len() {
        let op = delta[at];
        at += 1;
        if op & 0x80 != 0 {
            let mut offset = 0usize;
            let mut size = 0usize;
            for i in 0..4 {
                if op & (1 << i) != 0 {
                    offset |= (delta.get(at).copied().ok_or_else(bad)? as usize) << (8 * i);
                    at += 1;
                }
            }
            for i in 0..2 {
                if op & (0x10 << i) != 0 {
                    size |= (delta.get(at).copied().ok_or_else(bad)? as usize) << (8 * i);
                    at += 1;
                }
            }
            if size == 0 {
                size = 0x10000;
            }
            let slice = base.get(offset..offset + size).ok_or_else(bad)?;
            out.extend_from_slice(slice);
        } else if op != 0 {
            let slice = delta.get(at..at + op as usize).ok_or_else(bad)?;
            out.extend_from_slice(slice);
            at += op as usize;
        } else {
            return Err(bad());
        }
    }
    if out.len() != target {
        return Err(bad());
    }
    Ok(out)
}

/// Bit reader over a deflate stream, least-significant bit first, tracked as an
/// absolute bit position so a stored block can switch to byte reads and back.
struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Bits<'a> {
    fn new(data: &'a [u8]) -> Bits<'a> {
        Bits { data, pos: 0 }
    }

    fn take(&mut self, n: usize) -> R<u32> {
        let mut value = 0u32;
        for i in 0..n {
            let byte = self.data.get(self.pos / 8).copied().ok_or_else(bad)?;
            value |= (((byte >> (self.pos % 8)) & 1) as u32) << i;
            self.pos += 1;
        }
        Ok(value)
    }

    fn align_byte(&mut self) {
        self.pos = self.pos.div_ceil(8) * 8;
    }

    /// The bytes starting at the current (aligned) position, and advance past `n` of them.
    fn bytes(&mut self, n: usize) -> R<&'a [u8]> {
        let start = self.pos / 8;
        let slice = self.data.get(start..start + n).ok_or_else(bad)?;
        self.pos += n * 8;
        Ok(slice)
    }
}

/// A canonical Huffman decoder built from code lengths (puff's counting decode).
struct Huffman {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Huffman {
    fn new(lengths: &[u8]) -> R<Huffman> {
        let mut counts = [0u16; 16];
        for &len in lengths {
            if len > 15 {
                return Err(bad());
            }
            counts[len as usize] += 1;
        }
        counts[0] = 0;
        let mut offsets = [0u16; 16];
        for i in 1..16 {
            offsets[i] = offsets[i - 1] + counts[i - 1];
        }
        let mut symbols = vec![0u16; lengths.iter().filter(|&&l| l > 0).count()];
        for (symbol, &len) in lengths.iter().enumerate() {
            if len > 0 {
                symbols[offsets[len as usize] as usize] = symbol as u16;
                offsets[len as usize] += 1;
            }
        }
        Ok(Huffman { counts, symbols })
    }

    fn decode(&self, bits: &mut Bits) -> R<u16> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..16 {
            code |= bits.take(1)? as i32;
            let count = self.counts[len] as i32;
            if code - count < first {
                return Ok(self.symbols[(index + (code - first)) as usize]);
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err(bad())
    }
}

const LENGTH_BASE: [usize; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LENGTH_EXTRA: [usize; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [usize; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [usize; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

/// Inflate a zlib stream (the only compression a binary patch payload carries).
pub fn inflate(data: &[u8]) -> R<Vec<u8>> {
    let (cmf, flg) = (
        data.first().copied().ok_or_else(bad)?,
        data.get(1).copied().ok_or_else(bad)?,
    );
    if cmf & 0x0F != 8 || !((cmf as u32) << 8 | flg as u32).is_multiple_of(31) {
        return Err(bad());
    }
    let mut bits = Bits::new(&data[2..]);
    let mut out = Vec::new();
    loop {
        let last = bits.take(1)?;
        match bits.take(2)? {
            0 => {
                bits.align_byte();
                let header = bits.bytes(4)?;
                let len = u16::from_le_bytes([header[0], header[1]]) as usize;
                let nlen = u16::from_le_bytes([header[2], header[3]]) as usize;
                if len != (!nlen & 0xFFFF) {
                    return Err(bad());
                }
                let body = bits.bytes(len)?;
                out.extend_from_slice(body);
            }
            1 => {
                let mut lit_lengths = [0u8; 288];
                for (i, len) in lit_lengths.iter_mut().enumerate() {
                    *len = if i < 144 {
                        8
                    } else if i < 256 {
                        9
                    } else if i < 280 {
                        7
                    } else {
                        8
                    };
                }
                let lit = Huffman::new(&lit_lengths)?;
                let dist = Huffman::new(&[5u8; 30])?;
                inflate_block(&mut bits, &lit, &dist, &mut out)?;
            }
            2 => {
                let (lit, dist) = dynamic_tables(&mut bits)?;
                inflate_block(&mut bits, &lit, &dist, &mut out)?;
            }
            _ => return Err(bad()),
        }
        if last == 1 {
            return Ok(out);
        }
    }
}

fn dynamic_tables(bits: &mut Bits) -> R<(Huffman, Huffman)> {
    let hlit = bits.take(5)? as usize + 257;
    let hdist = bits.take(5)? as usize + 1;
    let hclen = bits.take(4)? as usize + 4;
    const ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    let mut code_lengths = [0u8; 19];
    for i in 0..hclen {
        code_lengths[ORDER[i]] = bits.take(3)? as u8;
    }
    let codes = Huffman::new(&code_lengths)?;
    let total = hlit + hdist;
    let mut lengths = vec![0u8; total];
    let mut i = 0;
    while i < total {
        let symbol = codes.decode(bits)?;
        match symbol {
            0..=15 => {
                lengths[i] = symbol as u8;
                i += 1;
            }
            16 => {
                if i == 0 {
                    return Err(bad());
                }
                let previous = lengths[i - 1];
                let repeat = 3 + bits.take(2)? as usize;
                for _ in 0..repeat {
                    lengths
                        .get_mut(i)
                        .ok_or_else(bad)
                        .map(|slot| *slot = previous)?;
                    i += 1;
                }
            }
            17 => {
                let repeat = 3 + bits.take(3)? as usize;
                i += repeat;
                if i > total {
                    return Err(bad());
                }
            }
            18 => {
                let repeat = 11 + bits.take(7)? as usize;
                i += repeat;
                if i > total {
                    return Err(bad());
                }
            }
            _ => return Err(bad()),
        }
    }
    if i != total {
        return Err(bad());
    }
    let lit = Huffman::new(&lengths[..hlit])?;
    let dist = Huffman::new(&lengths[hlit..])?;
    Ok((lit, dist))
}

fn inflate_block(bits: &mut Bits, lit: &Huffman, dist: &Huffman, out: &mut Vec<u8>) -> R<()> {
    loop {
        let symbol = lit.decode(bits)?;
        match symbol {
            0..=255 => out.push(symbol as u8),
            256 => return Ok(()),
            257..=285 => {
                let slot = (symbol - 257) as usize;
                let length = LENGTH_BASE[slot] + bits.take(LENGTH_EXTRA[slot])? as usize;
                let dist_symbol = dist.decode(bits)? as usize;
                if dist_symbol > 29 {
                    return Err(bad());
                }
                let distance =
                    DIST_BASE[dist_symbol] + bits.take(DIST_EXTRA[dist_symbol])? as usize;
                if distance > out.len() {
                    return Err(bad());
                }
                let start = out.len() - distance;
                for k in 0..length {
                    let byte = out[start + k];
                    out.push(byte);
                }
            }
            _ => return Err(bad()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_literal_payload_round_trips() {
        // Given
        let content: Vec<u8> = (0..300u32).map(|i| (i % 251) as u8).collect();
        // When
        let encoded = encode_literal(&content);
        let lines: Vec<&str> = encoded.lines().collect();
        let decoded = decode_payload(&lines).unwrap();
        // Then
        assert_eq!(decoded, content);
    }

    #[test]
    fn a_real_zlib_stream_inflates() {
        // Given: zlib.compress(level 9) of a repetitive text plus every byte value,
        // produced by Python's zlib (the same deflate git's zlib writes).
        let stream: [u8; 337] = [
            120, 218, 43, 201, 72, 85, 40, 44, 205, 76, 206, 86, 72, 42, 202, 47, 207, 83, 72, 203,
            175, 80, 200, 42, 205, 45, 40, 86, 200, 47, 75, 45, 82, 40, 1, 74, 231, 36, 86, 85, 42,
            164, 228, 167, 115, 149, 140, 170, 29, 85, 59, 170, 118, 84, 237, 168, 218, 81, 181,
            67, 68, 45, 3, 35, 19, 51, 11, 43, 27, 59, 7, 39, 23, 55, 15, 47, 31, 191, 128, 160,
            144, 176, 136, 168, 152, 184, 132, 164, 148, 180, 140, 172, 156, 188, 130, 162, 146,
            178, 138, 170, 154, 186, 134, 166, 150, 182, 142, 174, 158, 190, 129, 161, 145, 177,
            137, 169, 153, 185, 133, 165, 149, 181, 141, 173, 157, 189, 131, 163, 147, 179, 139,
            171, 155, 187, 135, 167, 151, 183, 143, 175, 159, 127, 64, 96, 80, 112, 72, 104, 88,
            120, 68, 100, 84, 116, 76, 108, 92, 124, 66, 98, 82, 114, 74, 106, 90, 122, 70, 102,
            86, 118, 78, 110, 94, 126, 65, 97, 81, 113, 73, 105, 89, 121, 69, 101, 85, 117, 77,
            109, 93, 125, 67, 99, 83, 115, 75, 107, 91, 123, 71, 103, 87, 119, 79, 111, 95, 255,
            132, 137, 147, 38, 79, 153, 58, 109, 250, 140, 153, 179, 102, 207, 153, 59, 111, 254,
            130, 133, 139, 22, 47, 89, 186, 108, 249, 138, 149, 171, 86, 175, 89, 187, 110, 253,
            134, 141, 155, 54, 111, 217, 186, 109, 251, 142, 157, 187, 118, 239, 217, 187, 111,
            255, 129, 131, 135, 14, 31, 57, 122, 236, 248, 137, 147, 167, 78, 159, 57, 123, 238,
            252, 133, 139, 151, 46, 95, 185, 122, 237, 250, 141, 155, 183, 110, 223, 185, 123, 239,
            254, 131, 135, 143, 30, 63, 121, 250, 236, 249, 139, 151, 175, 94, 191, 121, 251, 238,
            253, 135, 143, 159, 62, 127, 249, 250, 237, 251, 143, 159, 191, 126, 255, 249, 251,
            239, 63, 0, 14, 144, 0, 38,
        ];
        // When
        let decoded = inflate(&stream).unwrap();
        // Then
        assert_eq!(decoded.len(), 2016);
        assert_eq!(
            decoded[..44],
            *b"the quick brown fox jumps over the lazy dog\n"
        );
        assert_eq!(
            decoded[decoded.len() - 256..],
            (0..=255).collect::<Vec<u8>>()
        );
    }

    #[test]
    fn a_git_written_literal_decodes() {
        // Given: the body lines of a `literal 200` patch real git wrote for 200
        // incompressible bytes (its final group is three bytes in five characters).
        let lines = [
            "zcmV;(05|`oP0AQ0FuNUX6D;1=BYQ5{9zSv)%NcPOM3mM^Je^!LV7@UR9%=sCpzi3o",
            "znSWe-DVhDR<&z~m)>N-e`qvaEpsut2=_4<S@*y9d<dMa(3+%O4JNzDRlR|#W$o?r+",
            "z<;{*p+>X?@!gft6T1|F$2KZfukOE59y`w-I>B!5>$u;)PA7LVD;Zr!S8Z-b+GrA2V",
            "zYQRi^vAXg;JNfSQ_n#|CG_QyCQVVIhOAVMVg}YU@a;S1+dd+lZ{I(7bkMV?Ku;j96",
            "CDr83h",
        ];
        // When
        let decoded = decode_payload(&lines).unwrap();
        // Then
        assert_eq!(decoded.len(), 200);
        assert_eq!(decoded[..4], [165, 77, 202, 24]);
        assert_eq!(decoded[196..], [99, 176, 228, 178]);
    }

    #[test]
    fn a_git_written_delta_applies() {
        // Given: the forward section of a `delta 8` patch real git wrote for
        // "hello\0world" x10 -> x12, and that preimage.
        let lines = ["Pcmd06VVsaR(N_!r4g~_{"];
        let preimage = b"hello\0world".repeat(10);
        // When
        let delta = decode_payload(&lines).unwrap();
        let postimage = apply_delta(&preimage, &delta).unwrap();
        // Then
        assert_eq!(postimage, b"hello\0world".repeat(12));
    }

    #[test]
    fn an_empty_literal_is_the_zero_stream() {
        // Given / When
        let encoded = encode_literal(b"");
        let lines: Vec<&str> = encoded.lines().collect();
        // Then
        assert_eq!(decode_payload(&lines).unwrap(), Vec::<u8>::new());
    }
}
