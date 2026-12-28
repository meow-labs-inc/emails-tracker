//! Dynamic transparent PNG builder with prime dimensions and a per-pixel `tEXt` hash chunk.

pub(crate) const PIXEL_WIDTH: u32 = 5;
pub(crate) const PIXEL_HEIGHT: u32 = 3;

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

fn crc32_update(mut crc: u32, bytes: &[u8]) -> u32 {
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    crc
}

fn crc32_chunk(chunk_type: &[u8; 4], data: &[u8]) -> u32 {
    !crc32_update(crc32_update(!0u32, chunk_type), data)
}

fn adler32(data: &[u8]) -> u32 {
    const MOD: u32 = 65521;
    let mut s1: u32 = 1;
    let mut s2: u32 = 0;
    for &b in data {
        s1 = (s1 + u32::from(b)) % MOD;
        s2 = (s2 + s1) % MOD;
    }
    (s2 << 16) | s1
}

fn zlib_stored(raw: &[u8]) -> Vec<u8> {
    debug_assert!(raw.len() <= u16::MAX as usize);
    let len = raw.len() as u16;
    let mut out = Vec::with_capacity(2 + 5 + raw.len() + 4);
    // Zlib header (CM=8 deflate, CINFO=7 32K window, FCHECK makes 0x7801 % 31 == 0)
    out.extend_from_slice(&[0x78, 0x01]);
    // Single final uncompressed DEFLATE block (BFINAL=1, BTYPE=00)
    out.push(0x01);
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&(!len).to_le_bytes());
    out.extend_from_slice(raw);
    out.extend_from_slice(&adler32(raw).to_be_bytes());
    out
}

fn append_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    out.extend_from_slice(&crc32_chunk(chunk_type, data).to_be_bytes());
}

/// Deterministic 4-hex-char hash of the pixel name (folded 32-bit FNV-1a).
pub(crate) fn pixel_hash4(pixel_name: &str) -> String {
    let mut h: u32 = 0x811c_9dc5;
    for &b in pixel_name.as_bytes() {
        h ^= u32::from(b);
        h = h.wrapping_mul(0x0100_0193);
    }
    let folded = ((h >> 16) ^ (h & 0xffff)) as u16;
    format!("{folded:04x}")
}

/// Builds a valid transparent `PIXEL_WIDTH × PIXEL_HEIGHT` PNG with a `tEXt`
/// chunk (`Comment\0<4-char-hash>`) derived from `pixel_name`.
pub(crate) fn transparent_pixel(pixel_name: &str) -> Vec<u8> {
    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&PIXEL_WIDTH.to_be_bytes());
    ihdr[4..8].copy_from_slice(&PIXEL_HEIGHT.to_be_bytes());
    ihdr[8] = 8; // bit depth: 8
    ihdr[9] = 4; // color type: grayscale + alpha

    // Each scanline: 1 filter byte (0=None) + width * 2 bytes (gray=0, alpha=0)
    let raw_len = (1 + (PIXEL_WIDTH as usize) * 2) * (PIXEL_HEIGHT as usize);
    let idat = zlib_stored(&vec![0u8; raw_len]);

    let hash = pixel_hash4(pixel_name);
    let mut text = Vec::with_capacity(8 + 4);
    text.extend_from_slice(b"Comment\0");
    text.extend_from_slice(hash.as_bytes());

    let mut out = Vec::with_capacity(140);
    out.extend_from_slice(&PNG_SIGNATURE);
    append_chunk(&mut out, b"IHDR", &ihdr);
    append_chunk(&mut out, b"IDAT", &idat);
    append_chunk(&mut out, b"tEXt", &text);
    append_chunk(&mut out, b"IEND", &[]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_chunks(png: &[u8]) -> Vec<([u8; 4], Vec<u8>)> {
        assert!(png.starts_with(&PNG_SIGNATURE));
        let mut pos = PNG_SIGNATURE.len();
        let mut chunks = Vec::new();
        while pos < png.len() {
            let len = u32::from_be_bytes(png[pos..pos + 4].try_into().unwrap()) as usize;
            let ctype: [u8; 4] = png[pos + 4..pos + 8].try_into().unwrap();
            let data = png[pos + 8..pos + 8 + len].to_vec();
            let crc = u32::from_be_bytes(png[pos + 8 + len..pos + 12 + len].try_into().unwrap());
            assert_eq!(crc, crc32_chunk(&ctype, &data), "CRC mismatch on {ctype:?}");
            chunks.push((ctype, data));
            pos += 12 + len;
        }
        chunks
    }

    #[test]
    fn builds_valid_prime_png_with_text_hash() {
        let bytes = transparent_pixel("img/20261227-test.png");
        let chunks = parse_chunks(&bytes);
        let types: Vec<&[u8; 4]> = chunks.iter().map(|(t, _)| t).collect();
        assert_eq!(types, vec![b"IHDR", b"IDAT", b"tEXt", b"IEND"]);

        let ihdr = &chunks[0].1;
        assert_eq!(
            u32::from_be_bytes(ihdr[0..4].try_into().unwrap()),
            PIXEL_WIDTH
        );
        assert_eq!(
            u32::from_be_bytes(ihdr[4..8].try_into().unwrap()),
            PIXEL_HEIGHT
        );

        let text = &chunks[2].1;
        let expected_hash = pixel_hash4("img/20261227-test.png");
        assert_eq!(expected_hash.len(), 4);
        assert!(expected_hash.chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(text, format!("Comment\0{expected_hash}").as_bytes());
    }

    #[test]
    fn hash_is_deterministic_and_varies_by_pixel_name() {
        let a1 = transparent_pixel("img/alpha.png");
        let a2 = transparent_pixel("img/alpha.png");
        let b = transparent_pixel("img/beta.png");
        assert_eq!(a1, a2);
        assert_ne!(a1, b);
    }
}
