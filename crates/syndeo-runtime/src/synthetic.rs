//! An explicitly labelled synthetic frame source: a test card, not a browser.
//!
//! The mock engine sends these frames so that a viewer's streaming, input,
//! control and reconnection can be built and tested with no browser. Each
//! frame says across its top, in large letters, `SYNTHETIC FRAME - NO
//! BROWSER`, so that it cannot be mistaken for a page. Passing a test with
//! these frames shows nothing about any browser's compatibility.
//!
//! A frame shows the last pointer position the engine received, so a test
//! can check that input reached it. It never shows typed text.

/// The card's size, in CSS pixels at scale 1.
pub const WIDTH: u32 = 640;
pub const HEIGHT: u32 = 400;
/// The label band across the top.
pub const BAND_HEIGHT: u32 = 44;
pub const BAND_RGB: [u8; 3] = [176, 0, 112];
pub const BACKGROUND_RGB: [u8; 3] = [236, 236, 236];
pub const GRID_RGB: [u8; 3] = [210, 210, 210];
pub const TEXT_RGB: [u8; 3] = [255, 255, 255];
pub const NOTE_RGB: [u8; 3] = [90, 90, 90];
/// The pointer marker: a 7 by 7 square centred on the last position, and a
/// cross through it.
pub const POINTER_RGB: [u8; 3] = [0, 84, 255];
pub const LABEL: &str = "SYNTHETIC FRAME - NO BROWSER";
const NOTE: &str = "TEST CARD - NOT A WEB PAGE";

/// What a card shows besides its label.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Card {
    /// The last pointer position the engine received, if any.
    pub pointer: Option<(f64, f64)>,
}

/// Render a card as a PNG image.
pub fn render(card: &Card) -> Vec<u8> {
    let mut c = Canvas::new(WIDTH, HEIGHT, BACKGROUND_RGB);
    for x in (0..WIDTH).step_by(40) {
        c.fill(x as i64, 0, 1, HEIGHT as i64, GRID_RGB);
    }
    for y in (0..HEIGHT).step_by(40) {
        c.fill(0, y as i64, WIDTH as i64, 1, GRID_RGB);
    }
    c.fill(0, 0, WIDTH as i64, BAND_HEIGHT as i64, BAND_RGB);
    c.text(12, 11, 3, LABEL, TEXT_RGB);
    c.text(12, BAND_HEIGHT as i64 + 14, 2, NOTE, NOTE_RGB);
    if let Some((x, y)) = card.pointer {
        let (x, y) = (x.round() as i64, y.round() as i64);
        c.fill(x - 12, y, 25, 1, POINTER_RGB);
        c.fill(x, y - 12, 1, 25, POINTER_RGB);
        c.fill(x - 3, y - 3, 7, 7, POINTER_RGB);
    }
    png(c.width, c.height, &c.rgb)
}

struct Canvas {
    width: u32,
    height: u32,
    rgb: Vec<u8>,
}

impl Canvas {
    fn new(width: u32, height: u32, background: [u8; 3]) -> Canvas {
        Canvas {
            width,
            height,
            rgb: background.repeat((width * height) as usize),
        }
    }

    /// Fill a rectangle, clipped to the canvas.
    fn fill(&mut self, x: i64, y: i64, w: i64, h: i64, rgb: [u8; 3]) {
        let (x0, y0) = (x.max(0), y.max(0));
        let x1 = (x + w).min(self.width as i64);
        let y1 = (y + h).min(self.height as i64);
        for yy in y0..y1 {
            for xx in x0..x1 {
                let i = ((yy as u32 * self.width + xx as u32) * 3) as usize;
                self.rgb[i..i + 3].copy_from_slice(&rgb);
            }
        }
    }

    /// Draw text in a 5 by 7 font, each dot `scale` pixels square.
    fn text(&mut self, x: i64, y: i64, scale: i64, text: &str, rgb: [u8; 3]) {
        for (n, ch) in text.chars().enumerate() {
            let left = x + n as i64 * 6 * scale;
            for (row, bits) in glyph(ch).iter().enumerate() {
                for col in 0..5 {
                    if bits & (0b10000 >> col) != 0 {
                        self.fill(
                            left + col * scale,
                            y + row as i64 * scale,
                            scale,
                            scale,
                            rgb,
                        );
                    }
                }
            }
        }
    }
}

/// Rows of a 5 by 7 glyph, the leftmost dot in bit 4. Characters with no
/// glyph are blank.
fn glyph(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        'A' => [
            0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'B' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
        ],
        'C' => [
            0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110,
        ],
        'D' => [
            0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110,
        ],
        'E' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
        ],
        'F' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        'G' => [
            0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111,
        ],
        'H' => [
            0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'I' => [
            0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        'J' => [
            0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100,
        ],
        'K' => [
            0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001,
        ],
        'L' => [
            0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
        ],
        'M' => [
            0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
        ],
        'N' => [
            0b10001, 0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001,
        ],
        'O' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'P' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000,
        ],
        'Q' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101,
        ],
        'R' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ],
        'S' => [
            0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        'T' => [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        'U' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'V' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100,
        ],
        'W' => [
            0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b10101, 0b01010,
        ],
        'X' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001,
        ],
        'Y' => [
            0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        'Z' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111,
        ],
        '-' => [0, 0, 0, 0b11111, 0, 0, 0],
        _ => [0; 7],
    }
}

/// Encode 8-bit RGB as PNG (ISO/IEC 15948): no filtering, zlib-compressed
/// by miniz_oxide, chunk checksums by crc32fast.
fn png(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
    let row = width as usize * 3;
    let mut raw = Vec::with_capacity((row + 1) * height as usize);
    for line in rgb.chunks_exact(row) {
        raw.push(0); // filter type 0: none
        raw.extend_from_slice(line);
    }
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = Vec::with_capacity(13);
    header.extend_from_slice(&width.to_be_bytes());
    header.extend_from_slice(&height.to_be_bytes());
    // bit depth 8, colour type 2 (RGB), deflate, filter method 0, no interlace
    header.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &header);
    chunk(
        &mut out,
        b"IDAT",
        &miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6),
    );
    chunk(&mut out, b"IEND", &[]);
    out
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32fast::hash(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decode what `png` writes, checking every chunk's checksum.
    fn decode(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let (mut at, mut size, mut idat) = (8, (0, 0), Vec::new());
        loop {
            let len = u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
            let body = &bytes[at + 4..at + 8 + len];
            let crc = u32::from_be_bytes(bytes[at + 8 + len..at + 12 + len].try_into().unwrap());
            assert_eq!(crc32fast::hash(body), crc, "chunk checksum");
            match &body[..4] {
                b"IHDR" => {
                    let w = u32::from_be_bytes(body[4..8].try_into().unwrap());
                    let h = u32::from_be_bytes(body[8..12].try_into().unwrap());
                    assert_eq!(&body[12..17], &[8, 2, 0, 0, 0]);
                    size = (w, h);
                }
                b"IDAT" => idat.extend_from_slice(&body[4..]),
                b"IEND" => break,
                other => panic!("unexpected chunk {other:?}"),
            }
            at += 12 + len;
        }
        let raw = miniz_oxide::inflate::decompress_to_vec_zlib(&idat).unwrap();
        let row = size.0 as usize * 3;
        let mut rgb = Vec::new();
        for line in raw.chunks_exact(row + 1) {
            assert_eq!(line[0], 0, "filter type");
            rgb.extend_from_slice(&line[1..]);
        }
        assert_eq!(rgb.len(), row * size.1 as usize);
        (size.0, size.1, rgb)
    }

    fn at(rgb: &[u8], x: u32, y: u32) -> [u8; 3] {
        let i = ((y * WIDTH + x) * 3) as usize;
        [rgb[i], rgb[i + 1], rgb[i + 2]]
    }

    #[test]
    fn a_card_is_labelled_and_marks_the_pointer_and_nothing_else() {
        let (w, h, rgb) = decode(&render(&Card {
            pointer: Some((320.0, 250.0)),
        }));
        assert_eq!((w, h), (WIDTH, HEIGHT));
        assert_eq!(at(&rgb, 2, 2), BAND_RGB);
        // The label's first letter, S, has its top bar at dots 1 to 4.
        assert_eq!(at(&rgb, 12 + 4, 11), TEXT_RGB);
        assert_eq!(at(&rgb, 12, 11), BAND_RGB);
        assert_eq!(at(&rgb, 320, 250), POINTER_RGB);
        assert_eq!(at(&rgb, 320 + 12, 250), POINTER_RGB);
        assert_ne!(at(&rgb, 320 + 20, 250 + 20), POINTER_RGB);
        let (_, _, none) = decode(&render(&Card::default()));
        assert!(
            none.as_chunks::<3>().0.iter().all(|p| *p != POINTER_RGB),
            "no marker without a pointer"
        );
    }

    #[test]
    fn a_card_is_small_enough_to_stream() {
        let bytes = render(&Card {
            pointer: Some((5.0, 5.0)),
        });
        assert!(bytes.len() < 32 * 1024, "{} bytes", bytes.len());
    }
}
