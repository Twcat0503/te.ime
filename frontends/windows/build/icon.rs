//! The profile icon of the text service, drawn procedurally at build time: a near-black
//! rounded square with a white lowercase "te" made of geometric primitives. Needs no font,
//! image crate or resource compiler, and every pixel is deterministic.

/// Edge lengths of the images in the icon, in pixels.
pub const SIZES: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 96, 128];

/// Samples per pixel edge. 8 x 8 keeps the edges smooth down to 16 px.
const SUPERSAMPLE: u32 = 8;

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const GROUP_ICON_ID: u16 = 1;

type Rgb = [f64; 3];

const PLATE: Rgb = [28.0, 28.0, 32.0];
/// A faint rim keeps the plate visible on a dark taskbar or Settings page.
const RIM: Rgb = [70.0, 70.0, 78.0];
const GLYPH: Rgb = [255.0, 255.0, 255.0];
const PLATE_RADIUS: f64 = 0.22;

// The glyph is laid out in a unit square with y pointing down and then scaled around its
// own bounding box, so it stays centred whatever the scale.
const STROKE: f64 = 0.085;
const E_CENTER: (f64, f64) = (0.6525, 0.60);
const E_RADIUS: f64 = 0.1925;
const STEM_X: f64 = 0.2775;
const STEM_TOP: f64 = 0.24;
const BASELINE: f64 = 0.7925;
const X_HEIGHT: f64 = 0.4075;
const CROSSBAR_HALF: f64 = 0.10;
const HOOK_RADIUS: f64 = 0.09;
const HOOK_TAIL: f64 = 0.04;
const GLYPH_CENTER: (f64, f64) = (
    (STEM_X - CROSSBAR_HALF + E_CENTER.0 + E_RADIUS) / 2.0,
    (STEM_TOP + BASELINE) / 2.0,
);

/// One image of the icon.
#[derive(Debug)]
pub struct Image {
    pub size: u32,
    /// BITMAPINFOHEADER, bottom-up straight (non-premultiplied) BGRA pixels, then the 1-bpp
    /// AND mask (bit set where the pixel is transparent) with rows padded to 4 bytes.
    pub dib: Vec<u8>,
}

pub fn images() -> Vec<Image> {
    SIZES
        .iter()
        .map(|&size| Image {
            size,
            dib: dib(size, &render(size)),
        })
        .collect()
}

/// Size-dependent drawing parameters. Small icons get a bigger glyph, slightly heavier
/// strokes and a wider opening in the "e", which would otherwise close up at 16 px.
struct Style {
    scale: f64,
    stroke: f64,
    gap_slope: f64,
    rim: f64,
}

impl Style {
    fn new(size: u32) -> Style {
        let small = ((40.0 - f64::from(size)) / 24.0).clamp(0.0, 1.0);
        Style {
            scale: 1.0 + 0.25 * small,
            stroke: STROKE + 0.012 * small,
            gap_slope: 1.0 + 0.6 * small,
            rim: (1.0 / f64::from(size)).max(0.012),
        }
    }

    /// Whether the point (unit square, y down) lies on the white glyph.
    fn glyph_contains(&self, x: f64, y: f64) -> bool {
        let x = (x - 0.5) / self.scale + GLYPH_CENTER.0;
        let y = (y - 0.5) / self.scale + GLYPH_CENTER.1;
        let stroke = self.stroke / self.scale;
        let half = stroke / 2.0;
        self.tee(x, y, stroke, half) || self.ee(x, y, stroke, half)
    }

    fn tee(&self, x: f64, y: f64, stroke: f64, half: f64) -> bool {
        let hook_y = BASELINE - half - HOOK_RADIUS;
        let stem = (x - STEM_X).abs() <= half && (STEM_TOP..=hook_y).contains(&y);
        let crossbar =
            (x - STEM_X).abs() <= CROSSBAR_HALF && (X_HEIGHT..=X_HEIGHT + stroke).contains(&y);
        // Quarter ring curling from the stem towards the right.
        let (dx, dy) = (x - STEM_X - HOOK_RADIUS, y - hook_y);
        let distance2 = dx * dx + dy * dy;
        let hook = dx <= 0.0
            && dy >= 0.0
            && distance2 >= (HOOK_RADIUS - half).powi(2)
            && distance2 <= (HOOK_RADIUS + half).powi(2);
        let tail = (STEM_X + HOOK_RADIUS..=STEM_X + HOOK_RADIUS + HOOK_TAIL).contains(&x)
            && (BASELINE - stroke..=BASELINE).contains(&y);
        stem || crossbar || hook || tail
    }

    fn ee(&self, x: f64, y: f64, stroke: f64, half: f64) -> bool {
        let (dx, dy) = (x - E_CENTER.0, y - E_CENTER.1);
        let distance2 = dx * dx + dy * dy;
        let outer2 = E_RADIUS * E_RADIUS;
        let inner2 = (E_RADIUS - stroke).powi(2);
        // The ring is open between the bar (3 o'clock) and a terminal further down; the
        // slope is the tangent of that angle, which avoids trigonometry in the build.
        let in_opening = dx > 0.0 && dy > 0.0 && dy < self.gap_slope * dx;
        let ring = distance2 <= outer2 && distance2 >= inner2 && !in_opening;
        let bar = distance2 <= outer2 && dy.abs() <= half;
        ring || bar
    }
}

/// Signed distance to the rounded square (negative inside), in unit-square coordinates.
fn plate_distance(x: f64, y: f64) -> f64 {
    let ex = ((x - 0.5).abs() - (0.5 - PLATE_RADIUS)).max(0.0);
    let ey = ((y - 0.5).abs() - (0.5 - PLATE_RADIUS)).max(0.0);
    (ex * ex + ey * ey).sqrt() - PLATE_RADIUS
}

/// Straight BGRA pixels, top-down. Samples are averaged in a gamma 2.0 space (squares and
/// square roots are exact, so the output does not depend on the platform's libm), which
/// keeps the white strokes from looking thinner than the black plate around them.
fn render(size: u32) -> Vec<[u8; 4]> {
    let style = Style::new(size);
    let step = 1.0 / f64::from(size * SUPERSAMPLE);
    let samples = f64::from(SUPERSAMPLE * SUPERSAMPLE);
    let mut pixels = Vec::with_capacity((size * size) as usize);
    for py in 0..size {
        for px in 0..size {
            let mut covered = 0u32;
            let mut sum = [0.0f64; 3];
            for sy in 0..SUPERSAMPLE {
                for sx in 0..SUPERSAMPLE {
                    let x = (f64::from(px * SUPERSAMPLE + sx) + 0.5) * step;
                    let y = (f64::from(py * SUPERSAMPLE + sy) + 0.5) * step;
                    let distance = plate_distance(x, y);
                    if distance > 0.0 {
                        continue;
                    }
                    covered += 1;
                    let color = if style.glyph_contains(x, y) {
                        GLYPH
                    } else if distance > -style.rim {
                        RIM
                    } else {
                        PLATE
                    };
                    for (total, channel) in sum.iter_mut().zip(color) {
                        let level = channel / 255.0;
                        *total += level * level;
                    }
                }
            }
            if covered == 0 {
                pixels.push([0; 4]);
                continue;
            }
            let encode = |total: f64| (255.0 * (total / f64::from(covered)).sqrt()).round() as u8;
            let alpha = (255.0 * f64::from(covered) / samples).round() as u8;
            pixels.push([encode(sum[2]), encode(sum[1]), encode(sum[0]), alpha]);
        }
    }
    pixels
}

fn dib(size: u32, pixels: &[[u8; 4]]) -> Vec<u8> {
    let edge = size as usize;
    let mask_row = size.div_ceil(32) as usize * 4;
    let image_bytes = edge * edge * 4 + mask_row * edge;
    let mut out = Vec::with_capacity(40 + image_bytes);
    put_u32(&mut out, 40);
    put_u32(&mut out, size);
    put_u32(&mut out, 2 * size);
    put_u16(&mut out, 1);
    put_u16(&mut out, 32);
    put_u32(&mut out, 0);
    put_u32(&mut out, len32(image_bytes));
    for _ in 0..4 {
        put_u32(&mut out, 0);
    }
    for row in pixels.chunks(edge).rev() {
        row.iter().for_each(|pixel| out.extend_from_slice(pixel));
    }
    for row in pixels.chunks(edge).rev() {
        let mut mask = vec![0u8; mask_row];
        for (x, pixel) in row.iter().enumerate() {
            if pixel[3] == 0 {
                mask[x / 8] |= 0x80 >> (x % 8);
            }
        }
        out.extend_from_slice(&mask);
    }
    out
}

/// The images in an `.ico` container; only used as a preview of what the DLL carries.
pub fn ico_file(images: &[Image]) -> Vec<u8> {
    let mut out = Vec::new();
    put_u16(&mut out, 0);
    put_u16(&mut out, 1);
    put_u16(&mut out, len16(images.len()));
    let mut offset = 6 + 16 * images.len();
    for image in images {
        let edge = u8::try_from(image.size).expect("icon edges below 256 fit in a byte");
        out.extend_from_slice(&[edge, edge, 0, 0]);
        put_u16(&mut out, 1);
        put_u16(&mut out, 32);
        put_u32(&mut out, len32(image.dib.len()));
        put_u32(&mut out, len32(offset));
        offset += image.dib.len();
    }
    for image in images {
        out.extend_from_slice(&image.dib);
    }
    out
}

/// A 32-bit resource file (`.res`) holding the images as `RT_ICON` and one `RT_GROUP_ICON`,
/// ready to be passed to `link.exe`, which converts it with `cvtres` itself.
pub fn res_file(images: &[Image]) -> Vec<u8> {
    let mut out = Vec::new();
    resource(&mut out, 0, 0, 0, &[]);
    for (id, image) in (1u16..).zip(images) {
        resource(&mut out, RT_ICON, id, 0x1010, &image.dib);
    }
    let mut group = Vec::new();
    put_u16(&mut group, 0);
    put_u16(&mut group, 1);
    put_u16(&mut group, len16(images.len()));
    for (id, image) in (1u16..).zip(images) {
        let edge = u8::try_from(image.size).expect("icon edges below 256 fit in a byte");
        group.extend_from_slice(&[edge, edge, 0, 0]);
        put_u16(&mut group, 1);
        put_u16(&mut group, 32);
        put_u32(&mut group, len32(image.dib.len()));
        put_u16(&mut group, id);
    }
    resource(&mut out, RT_GROUP_ICON, GROUP_ICON_ID, 0x1030, &group);
    out
}

/// One resource entry with ordinal type and name, language neutral, data padded to a DWORD.
fn resource(out: &mut Vec<u8>, type_id: u16, name_id: u16, flags: u16, data: &[u8]) {
    put_u32(out, len32(data.len()));
    put_u32(out, 32);
    put_u16(out, 0xFFFF);
    put_u16(out, type_id);
    put_u16(out, 0xFFFF);
    put_u16(out, name_id);
    put_u32(out, 0);
    put_u16(out, flags);
    put_u16(out, 0);
    put_u32(out, 0);
    put_u32(out, 0);
    out.extend_from_slice(data);
    out.resize(out.len().next_multiple_of(4), 0);
}

fn put_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn put_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn len16(len: usize) -> u16 {
    u16::try_from(len).expect("fits in a WORD")
}

fn len32(len: usize) -> u32 {
    u32::try_from(len).expect("fits in a DWORD")
}
