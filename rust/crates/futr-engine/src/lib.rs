//! FUTR's first native Rust renderer.
//!
//! This crate provides a CPU raster backend for schema-1 2D scenes and the
//! geometry data primitives carried over from the Java alpha. It does not
//! claim GPU, shader, or full Unicode shaping compatibility.

pub mod geometry;

use fontdue::{Font, FontSettings};
use futr_text::{BaseDirection, FontFace, TextShaper};
use futr_ir::{RenderCommand, Scene, MAX_DIMENSION};
use image::codecs::gif::GifDecoder;
use image::{AnimationDecoder, DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, Rgba, RgbaImage};
use std::collections::HashMap;
use std::fmt;
use std::io::Cursor;

pub const MAX_RENDER_VALUE: f64 = 1_000_000.0;
pub const MAX_RENDER_STACK: usize = 64;
pub const MAX_TEXTURE_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_TEXTURE_COUNT: usize = 128;
pub const MAX_TEXTURE_PIXELS: u64 = 16_777_216;
pub const MAX_ANIMATION_FRAMES: usize = 120;
pub const MAX_ANIMATION_DECODED_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_SVG_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_REGISTERED_FONTS: usize = 32;
pub const MAX_FONT_STORE_BYTES: usize = 128 * 1024 * 1024;

#[derive(Debug)]
pub enum RenderError {
    InvalidValue(&'static str),
    StackUnderflow,
    StackOverflow,
    UnbalancedStack,
    MissingTexture(String),
    InvalidTexture(String),
    MissingFont(String),
    Font(String),
    Image(String),
    Json(String),
}
impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidValue(v) => write!(f, "invalid render value: {v}"),
            Self::StackUnderflow => write!(f, "render state stack underflow"),
            Self::StackOverflow => write!(f, "render state stack limit exceeded"),
            Self::UnbalancedStack => write!(f, "unbalanced render state stack"),
            Self::MissingTexture(id) => write!(f, "missing texture asset: {id}"),
            Self::InvalidTexture(message) => write!(f, "invalid texture: {message}"),
            Self::MissingFont(name) => write!(f, "no usable font registered for family: {name}"),
            Self::Font(message) => write!(f, "font error: {message}"),
            Self::Image(message) => write!(f, "image error: {message}"),
            Self::Json(message) => write!(f, "scene error: {message}"),
        }
    }
}
impl std::error::Error for RenderError {}

#[derive(Default)]
pub struct TextureStore {
    textures: HashMap<String, RgbaImage>,
    total_pixels: u64,
}
fn texture_decode_limits() -> Limits {
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    limits.max_alloc = Some(128 * 1024 * 1024);
    limits
}

fn validate_asset_input(id: &str, bytes: &[u8]) -> Result<(), RenderError> {
    if id.trim().is_empty() || id.len() > 128 {
        return Err(RenderError::InvalidTexture("asset ID outside supported range".into()));
    }
    if bytes.is_empty() || bytes.len() > MAX_TEXTURE_BYTES {
        return Err(RenderError::InvalidTexture("encoded asset exceeds 4 MiB".into()));
    }
    Ok(())
}

impl TextureStore {
    pub fn new() -> Self { Self::default() }
    pub fn len(&self) -> usize { self.textures.len() }
    pub fn is_empty(&self) -> bool { self.textures.is_empty() }
    pub fn insert_encoded(&mut self, id: impl Into<String>, bytes: &[u8]) -> Result<(), RenderError> {
        let reader = ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()
            .map_err(|error| RenderError::InvalidTexture(error.to_string()))?;
        let format = reader.format()
            .ok_or_else(|| RenderError::InvalidTexture("image format could not be determined; use insert_encoded_as with an explicit ImageFormat".into()))?;
        self.insert_decoded(id.into(), bytes, format)
    }

    /// Insert an encoded image when the source format is known explicitly.
    /// Useful for formats such as TGA and PNM that do not always have a
    /// reliable magic signature for automatic detection.
    pub fn insert_encoded_as(
        &mut self,
        id: impl Into<String>,
        bytes: &[u8],
        format: ImageFormat,
    ) -> Result<(), RenderError> {
        self.insert_decoded(id.into(), bytes, format)
    }

    fn insert_decoded(&mut self, id: String, bytes: &[u8], format: ImageFormat) -> Result<(), RenderError> {
        validate_asset_input(&id, bytes)?;
        if !self.textures.contains_key(&id) && self.textures.len() >= MAX_TEXTURE_COUNT {
            return Err(RenderError::InvalidTexture("too many texture assets".into()));
        }
        let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
        reader.limits(texture_decode_limits());
        let image = reader.decode().map_err(|error| RenderError::InvalidTexture(error.to_string()))?.to_rgba8();
        let (width, height) = image.dimensions();
        if width == 0 || height == 0 || width > MAX_DIMENSION || height > MAX_DIMENSION {
            return Err(RenderError::InvalidTexture("dimensions outside 1..=4096".into()));
        }
        let pixels = u64::from(width) * u64::from(height);
        let old_pixels = self.textures.get(&id).map_or(0, |old| u64::from(old.width()) * u64::from(old.height()));
        let next_total = self.total_pixels - old_pixels + pixels;
        if next_total > MAX_TEXTURE_PIXELS {
            return Err(RenderError::InvalidTexture("combined decoded texture area exceeds limit".into()));
        }
        self.total_pixels = next_total;
        self.textures.insert(id, image);
        Ok(())
    }
    pub fn insert_rgba(&mut self, id: impl Into<String>, image: RgbaImage) -> Result<(), RenderError> {
        let id = id.into();
        if id.trim().is_empty() || id.len() > 128 { return Err(RenderError::InvalidTexture("asset ID outside supported range".into())); }
        let (width, height) = image.dimensions();
        if width == 0 || height == 0 || width > MAX_DIMENSION || height > MAX_DIMENSION {
            return Err(RenderError::InvalidTexture("dimensions outside 1..=4096".into()));
        }
        if !self.textures.contains_key(&id) && self.textures.len() >= MAX_TEXTURE_COUNT {
            return Err(RenderError::InvalidTexture("too many texture assets".into()));
        }
        let pixels = u64::from(width) * u64::from(height);
        let old_pixels = self.textures.get(&id).map_or(0, |old| u64::from(old.width()) * u64::from(old.height()));
        let next_total = self.total_pixels - old_pixels + pixels;
        if next_total > MAX_TEXTURE_PIXELS { return Err(RenderError::InvalidTexture("combined decoded texture area exceeds limit".into())); }
        self.total_pixels = next_total;
        self.textures.insert(id, image);
        Ok(())
    }
    pub fn get(&self, id: &str) -> Option<&RgbaImage> { self.textures.get(id) }
}

/// One fully composited GIF frame. Delay is preserved as an exact millisecond ratio.
#[derive(Clone, Debug)]
pub struct AnimatedFrame {
    pub image: RgbaImage,
    pub delay_numerator_ms: u32,
    pub delay_denominator: u32,
}

/// Bounded decoded GIF animation. Playback is separate from the static
/// TextureStore and schema-1 texture command.
#[derive(Clone, Debug)]
pub struct AnimatedTexture {
    pub width: u32,
    pub height: u32,
    pub frames: Vec<AnimatedFrame>,
}

impl AnimatedTexture {
    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    pub fn decoded_bytes(&self) -> u64 {
        self.frames.iter().map(|frame| {
            u64::from(frame.image.width())
                .saturating_mul(u64::from(frame.image.height()))
                .saturating_mul(4)
        }).sum()
    }
}

/// Decode a GIF into bounded full-canvas RGBA frames. This function does not
/// schedule playback or create a background task.
pub fn decode_gif_animation(bytes: &[u8]) -> Result<AnimatedTexture, RenderError> {
    if bytes.is_empty() || bytes.len() > MAX_TEXTURE_BYTES {
        return Err(RenderError::InvalidTexture("GIF input must be 1..=4 MiB".into()));
    }

    let mut decoder = GifDecoder::new(Cursor::new(bytes))
        .map_err(|error| RenderError::InvalidTexture(error.to_string()))?;
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 || width > MAX_DIMENSION || height > MAX_DIMENSION {
        return Err(RenderError::InvalidTexture("GIF canvas dimensions outside 1..=4096".into()));
    }

    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    limits.max_alloc = Some(128 * 1024 * 1024);
    decoder.set_limits(limits)
        .map_err(|error| RenderError::InvalidTexture(error.to_string()))?;

    let mut frames = Vec::new();
    let mut total_bytes = 0u64;
    for decoded in decoder.into_frames() {
        if frames.len() >= MAX_ANIMATION_FRAMES {
            return Err(RenderError::InvalidTexture(
                format!("GIF exceeds {MAX_ANIMATION_FRAMES} frames")
            ));
        }
        let frame = decoded
            .map_err(|error| RenderError::InvalidTexture(error.to_string()))?;
        let (numerator, denominator) = frame.delay().numer_denom_ms();
        let image = frame.into_buffer();
        if image.width() != width || image.height() != height {
            return Err(RenderError::InvalidTexture("GIF decoder returned an inconsistent frame canvas".into()));
        }
        let frame_bytes = u64::from(width)
            .checked_mul(u64::from(height))
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or_else(|| RenderError::InvalidTexture("GIF frame byte count overflow".into()))?;
        total_bytes = total_bytes.checked_add(frame_bytes)
            .ok_or_else(|| RenderError::InvalidTexture("GIF animation byte count overflow".into()))?;
        if total_bytes > MAX_ANIMATION_DECODED_BYTES {
            return Err(RenderError::InvalidTexture(
                format!("decoded GIF exceeds {MAX_ANIMATION_DECODED_BYTES} retained bytes")
            ));
        }
        frames.push(AnimatedFrame {
            image,
            delay_numerator_ms: numerator,
            delay_denominator: denominator.max(1),
        });
    }

    if frames.is_empty() {
        return Err(RenderError::InvalidTexture("GIF contains no frames".into()));
    }

    Ok(AnimatedTexture { width, height, frames })
}

struct FontEntry {
    raster: Font,
    shaping: FontFace,
    bytes: Vec<u8>,
}

#[derive(Default)]
pub struct FontStore {
    fonts: HashMap<String, FontEntry>,
    total_bytes: usize,
}
impl FontStore {
    pub fn new() -> Self { Self::default() }
    pub fn insert(&mut self, family: impl Into<String>, bytes: &[u8]) -> Result<(), RenderError> {
        let family = family.into();
        if family.trim().is_empty() || family.len() > 128 { return Err(RenderError::Font("invalid family name".into())); }
        let key = family.to_lowercase();
        let old_bytes = self.fonts.get(&key).map_or(0, |entry| entry.bytes.len());
        if bytes.is_empty() || bytes.len() > 32 * 1024 * 1024 {
            return Err(RenderError::Font("font file must be 1..=32 MiB".into()));
        }
        if !self.fonts.contains_key(&key) && self.fonts.len() >= MAX_REGISTERED_FONTS {
            return Err(RenderError::Font(format!("font store exceeds {MAX_REGISTERED_FONTS} families")));
        }
        let next_total = self.total_bytes.saturating_sub(old_bytes).saturating_add(bytes.len());
        if next_total > MAX_FONT_STORE_BYTES {
            return Err(RenderError::Font(format!("font store exceeds {MAX_FONT_STORE_BYTES} bytes")));
        }
        let shaping = FontFace::from_bytes(bytes)
            .map_err(|error| RenderError::Font(error.to_string()))?;
        let raster = Font::from_bytes(bytes, FontSettings::default())
            .map_err(|e| RenderError::Font(format!("{e:?}")))?;
        self.total_bytes = next_total;
        self.fonts.insert(key, FontEntry { raster, shaping, bytes: bytes.to_vec() });
        Ok(())
    }
    pub fn load_system_default(&mut self) -> Result<(), RenderError> {
        let candidates = [
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/System/Library/Fonts/Helvetica.ttc",
            "C:\\Windows\\Fonts\\arial.ttf",
        ];
        for path in candidates {
            if let Ok(bytes) = std::fs::read(path)
                && self.insert("SansSerif", &bytes).is_ok()
            {
                return Ok(());
            }
        }
        Err(RenderError::MissingFont("SansSerif (register a .ttf/.otf font explicitly)".into()))
    }
    fn get(&self, family: &str) -> Option<&FontEntry> {
        self.fonts.get(&family.to_lowercase()).or_else(|| self.fonts.get("sansserif"))
    }
}

#[derive(Clone, Copy, Debug)]
struct Transform { a: f64, b: f64, c: f64, d: f64, e: f64, f: f64 }
impl Default for Transform {
    fn default() -> Self { Self { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: 0.0, f: 0.0 } }
}
impl Transform {
    fn point(self, x: f64, y: f64) -> (f64, f64) { (self.a*x + self.c*y + self.e, self.b*x + self.d*y + self.f) }
    fn inverse(self) -> Option<Self> {
        let det = self.a*self.d - self.b*self.c;
        if !det.is_finite() || det.abs() < 1e-12 { return None; }
        let a = self.d/det; let b = -self.b/det; let c = -self.c/det; let d = self.a/det;
        Some(Self { a, b, c, d, e: -(a*self.e + c*self.f), f: -(b*self.e + d*self.f) })
    }
    fn translate(&mut self, x: f64, y: f64) { self.e += self.a*x + self.c*y; self.f += self.b*x + self.d*y; }
    fn scale(&mut self, x: f64, y: f64) { self.a *= x; self.b *= x; self.c *= y; self.d *= y; }
    fn rotate(&mut self, degrees: f64) {
        let radians = degrees.to_radians(); let (sin, cos) = radians.sin_cos();
        let (a,b,c,d) = (self.a,self.b,self.c,self.d);
        self.a = a*cos + c*sin; self.b = b*cos + d*sin;
        self.c = -a*sin + c*cos; self.d = -b*sin + d*cos;
    }
}

#[derive(Clone, Default)]
struct State { transform: Transform, clips: Vec<[(f64, f64); 4]> }

#[derive(Clone, Copy)]
struct Rect { x: f64, y: f64, width: f64, height: f64 }

struct GlyphBitmap<'a> {
    x: f64,
    y: f64,
    width: usize,
    height: usize,
    coverage: &'a [u8],
}

pub struct FrameRenderer {
    fonts: FontStore,
}
impl Default for FrameRenderer {
    fn default() -> Self { Self::new() }
}
impl FrameRenderer {
    pub fn new() -> Self { Self { fonts: FontStore::new() } }
    pub fn with_system_font() -> Result<Self, RenderError> {
        let mut renderer = Self::new();
        renderer.fonts.load_system_default()?;
        Ok(renderer)
    }
    pub fn fonts_mut(&mut self) -> &mut FontStore { &mut self.fonts }

    /// Rasterize a static SVG to a bounded RGBA target. DTD/entity declarations
    /// and nested image references (external or data-URI) are disabled.
    pub fn rasterize_svg(&self, bytes: &[u8], width: u32, height: u32) -> Result<RgbaImage, RenderError> {
        if bytes.is_empty() || bytes.len() > MAX_SVG_BYTES {
            return Err(RenderError::InvalidTexture(format!("SVG input must be 1..={MAX_SVG_BYTES} bytes")));
        }
        if width == 0 || height == 0 || width > MAX_DIMENSION || height > MAX_DIMENSION
            || u64::from(width) * u64::from(height) > MAX_TEXTURE_PIXELS
        {
            return Err(RenderError::InvalidTexture("SVG output dimensions exceed renderer limits".into()));
        }

        let source = std::str::from_utf8(bytes)
            .map_err(|error| RenderError::InvalidTexture(format!("SVG is not UTF-8: {error}")))?;
        let upper_source = source.to_ascii_uppercase();
        if upper_source.contains("<!DOCTYPE") || upper_source.contains("<!ENTITY") {
            return Err(RenderError::InvalidTexture("SVG DTD and entity declarations are not supported".into()));
        }

        // Nested image decoding is disabled until it has independent per-image
        // allocation and aggregate byte limits.
        let mut options = resvg::usvg::Options {
            resources_dir: None,
            max_depth: 64,
            image_href_resolver: resvg::usvg::ImageHrefResolver {
                resolve_data: Box::new(|_, _, _| None),
                resolve_string: Box::new(|_, _| None),
            },
            ..Default::default()
        };
        for font in self.fonts.fonts.values() {
            options.fontdb_mut().load_font_data(font.bytes.clone());
        }
        let tree = resvg::usvg::Tree::from_data_nested(bytes, &options)
            .map_err(|error| RenderError::InvalidTexture(format!("SVG parse failed: {error}")))?;
        let source_size = tree.size();
        if !source_size.width().is_finite() || !source_size.height().is_finite()
            || source_size.width() <= 0.0 || source_size.height() <= 0.0
        {
            return Err(RenderError::InvalidTexture("SVG has an invalid viewport size".into()));
        }

        let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)
            .ok_or_else(|| RenderError::InvalidTexture("could not allocate SVG output pixmap".into()))?;
        let transform = resvg::tiny_skia::Transform::from_scale(
            width as f32 / source_size.width(),
            height as f32 / source_size.height(),
        );
        resvg::render(&tree, transform, &mut pixmap.as_mut());

        // tiny-skia stores premultiplied RGBA; convert to straight RGBA for
        // image::RgbaImage so the rest of FUTR uses one consistent format.
        let mut pixels = pixmap.data().to_vec();
        let (rgba_pixels, remainder) = pixels.as_chunks_mut::<4>();
        if !remainder.is_empty() {
            return Err(RenderError::InvalidTexture("SVG raster output is not RGBA-aligned".into()));
        }
        for pixel in rgba_pixels {
            let alpha = u32::from(pixel[3]);
            if alpha == 0 {
                pixel[0] = 0;
                pixel[1] = 0;
                pixel[2] = 0;
            } else if alpha < 255 {
                for channel in &mut pixel[..3] {
                    *channel = ((u32::from(*channel) * 255 + alpha / 2) / alpha).min(255) as u8;
                }
            }
        }
        RgbaImage::from_raw(width, height, pixels)
            .ok_or_else(|| RenderError::InvalidTexture("SVG raster output buffer has invalid dimensions".into()))
    }

    /// Rasterize an SVG with this renderer's registered fonts and insert the
    /// result into a TextureStore as an ordinary static texture.
    pub fn insert_svg_texture(
        &self,
        textures: &mut TextureStore,
        id: impl Into<String>,
        bytes: &[u8],
        width: u32,
        height: u32,
    ) -> Result<(), RenderError> {
        let image = self.rasterize_svg(bytes, width, height)?;
        textures.insert_rgba(id, image)
    }

    pub fn render_rgba(&self, scene: &Scene, textures: &TextureStore) -> Result<RgbaImage, RenderError> {
        scene.validate().map_err(|e| RenderError::Json(e.to_string()))?;
        let mut canvas = RgbaImage::from_pixel(scene.width, scene.height, Rgba([0,0,0,0]));
        let mut state = State::default();
        let mut stack: Vec<State> = Vec::new();
        for command in &scene.commands {
            match command {
                RenderCommand::Push => {
                    if stack.len() >= MAX_RENDER_STACK { return Err(RenderError::StackOverflow); }
                    stack.push(state.clone());
                }
                RenderCommand::Pop => { state = stack.pop().ok_or(RenderError::StackUnderflow)?; }
                RenderCommand::Translate { x, y } => { check_values(&[*x,*y])?; state.transform.translate(*x,*y); }
                RenderCommand::Scale { x, y } => { check_values(&[*x,*y])?; state.transform.scale(*x,*y); }
                RenderCommand::Rotate { degrees } => { check_values(&[*degrees])?; state.transform.rotate(*degrees); }
                RenderCommand::Clip { x,y,width,height } => {
                    check_rect(*x,*y,*width,*height)?;
                    let t=state.transform;
                    state.clips.push([t.point(*x,*y),t.point(*x+*width,*y),t.point(*x+*width,*y+*height),t.point(*x,*y+*height)]);
                }
                RenderCommand::FillRect { x,y,width,height,argb } => {
                    check_rect(*x,*y,*width,*height)?;
                    let rect = Rect { x: *x, y: *y, width: *width, height: *height };
                    self.draw_shape(&mut canvas, &state, rect,
                        |px, py| px >= 0.0 && py >= 0.0 && px < rect.width && py < rect.height,
                        argb_to_rgba(*argb))?;
                }
                RenderCommand::StrokeRect { x,y,width,height,line_width,argb } => {
                    check_rect(*x,*y,*width,*height)?; check_values(&[*line_width])?;
                    if *line_width <= 0.0 { return Err(RenderError::InvalidValue("line width must be positive")); }
                    let rect = Rect { x: *x, y: *y, width: *width, height: *height };
                    let lw = *line_width;
                    self.draw_shape(&mut canvas, &state, rect, move |px, py|
                        px >= 0.0 && py >= 0.0 && px < rect.width && py < rect.height
                            && (px < lw || py < lw || px >= rect.width - lw || py >= rect.height - lw),
                        argb_to_rgba(*argb))?;
                }
                RenderCommand::RoundRect { x,y,width,height,radius,argb } => {
                    check_rect(*x,*y,*width,*height)?; check_values(&[*radius])?;
                    if *radius < 0.0 { return Err(RenderError::InvalidValue("corner radius cannot be negative")); }
                    let rect = Rect { x: *x, y: *y, width: *width, height: *height };
                    let r = radius.min(rect.width / 2.0).min(rect.height / 2.0);
                    self.draw_shape(&mut canvas, &state, rect, move |px, py| {
                        if px < 0.0 || py < 0.0 || px >= rect.width || py >= rect.height { return false; }
                        let cx = if px < r { r } else if px > rect.width - r { rect.width - r } else { px };
                        let cy = if py < r { r } else if py > rect.height - r { rect.height - r } else { py };
                        (px-cx).powi(2)+(py-cy).powi(2) <= r*r
                            || (px >= r && px < rect.width-r)
                            || (py >= r && py < rect.height-r)
                    }, argb_to_rgba(*argb))?;
                }
                RenderCommand::Text { text,x,baseline_y,font,size,argb } => {
                    check_values(&[*x,*baseline_y,*size])?;
                    if *size <= 0.0 || *size > 512.0 || text.encode_utf16().count()>16_384 || font.encode_utf16().count()>128 { return Err(RenderError::InvalidValue("text outside supported range")); }
                    let selected = self.fonts.get(font).ok_or_else(|| RenderError::MissingFont(font.clone()))?;
                    let shaped = TextShaper.shape_text(&selected.shaping, text, BaseDirection::Auto)
                        .map_err(|error| RenderError::Font(error.to_string()))?;
                    let units_scale = *size / f64::from(selected.shaping.units_per_em());
                    let color = argb_to_rgba(*argb);
                    let mut line_baseline = *baseline_y;
                    for paragraph in &shaped.paragraphs {
                        check_values(&[line_baseline])?;
                        let mut run_start_x = *x;
                        for run in &paragraph.runs {
                            let run_width = (run.total_x_advance.abs() as f64) * units_scale;
                            let mut pen_x = if run.total_x_advance < 0 {
                                run_start_x + run_width
                            } else {
                                run_start_x
                            };
                            for glyph in &run.glyphs {
                                let glyph_index = u16::try_from(glyph.glyph_id)
                                    .map_err(|_| RenderError::Font("shaped glyph index exceeds fontdue range".into()))?;
                                if glyph_index >= selected.raster.glyph_count() {
                                    return Err(RenderError::Font("shaper returned a glyph index outside the selected font".into()));
                                }
                                let (metrics, bitmap) = selected.raster.rasterize_indexed(glyph_index, *size as f32);
                                let glyph_x = pen_x
                                    + f64::from(glyph.x_offset) * units_scale
                                    + f64::from(metrics.xmin);
                                let glyph_y = line_baseline
                                    - f64::from(glyph.y_offset) * units_scale
                                    - f64::from(metrics.ymin + metrics.height as i32);
                                self.draw_mask(&mut canvas, &state, GlyphBitmap {
                                    x: glyph_x, y: glyph_y, width: metrics.width,
                                    height: metrics.height, coverage: &bitmap,
                                }, color)?;
                                pen_x += f64::from(glyph.x_advance) * units_scale;
                            }
                            run_start_x += run_width;
                        }
                        line_baseline += *size * 1.2;
                    }
                }
                RenderCommand::Texture { asset_id,x,y,width,height } => {
                    check_rect(*x,*y,*width,*height)?;
                    if asset_id.trim().is_empty() || asset_id.len()>128 { return Err(RenderError::InvalidValue("texture ID outside supported range")); }
                    let texture = textures.get(asset_id).ok_or_else(|| RenderError::MissingTexture(asset_id.clone()))?;
                    self.draw_texture(&mut canvas, &state,
                        Rect { x: *x, y: *y, width: *width, height: *height }, texture)?;
                }
            }
        }
        if !stack.is_empty() { return Err(RenderError::UnbalancedStack); }
        Ok(canvas)
    }
    pub fn render_png(&self, scene: &Scene, textures: &TextureStore) -> Result<Vec<u8>, RenderError> {
        let image = self.render_rgba(scene,textures)?;
        let mut cursor = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(image).write_to(&mut cursor,ImageFormat::Png)
            .map_err(|e|RenderError::Image(e.to_string()))?;
        Ok(cursor.into_inner())
    }
    fn draw_shape<F>(&self, canvas: &mut RgbaImage, state: &State, rect: Rect, inside: F, color: Rgba<u8>) -> Result<(), RenderError>
    where F: Fn(f64, f64) -> bool {
        let inv = state.transform.inverse().ok_or(RenderError::InvalidValue("singular transform"))?;
        let bounds = transformed_bounds(state.transform, rect.x, rect.y, rect.width, rect.height, canvas.width(), canvas.height())?;
        let (left, top, right, bottom) = clip_bounds(&state.clips, bounds, canvas.width(), canvas.height());
        // A small fixed coverage grid gives transformed edges and clips
        // fractional alpha instead of the previous hard pixel-center cutoff.
        const SAMPLES: u32 = 4;
        const SAMPLE_COUNT: u32 = SAMPLES * SAMPLES;
        for py in top..bottom {
            for px in left..right {
                let mut covered = 0u32;
                for sy in 0..SAMPLES {
                    for sx in 0..SAMPLES {
                        let device_x = f64::from(px) + (f64::from(sx) + 0.5) / f64::from(SAMPLES);
                        let device_y = f64::from(py) + (f64::from(sy) + 0.5) / f64::from(SAMPLES);
                        if !clips_contain(&state.clips, device_x, device_y) {
                            continue;
                        }
                        let (local_x, local_y) = inv.point(device_x, device_y);
                        if inside(local_x - rect.x, local_y - rect.y) {
                            covered += 1;
                        }
                    }
                }
                if covered != 0 {
                    let mut pixel = color;
                    pixel.0[3] = ((u32::from(color.0[3]) * covered + SAMPLE_COUNT / 2)
                        / SAMPLE_COUNT) as u8;
                    blend_pixel(canvas, px, py, pixel);
                }
            }
        }
        Ok(())
    }

    fn draw_mask(&self, canvas: &mut RgbaImage, state: &State, glyph: GlyphBitmap<'_>, color: Rgba<u8>) -> Result<(), RenderError> {
        if glyph.width == 0 || glyph.height == 0 { return Ok(()); }
        let expected = glyph.width.checked_mul(glyph.height).ok_or(RenderError::InvalidValue("glyph dimensions overflow"))?;
        if glyph.coverage.len() != expected { return Err(RenderError::Font("invalid glyph bitmap".into())); }
        let inv = state.transform.inverse().ok_or(RenderError::InvalidValue("singular transform"))?;
        let bounds = transformed_bounds(state.transform, glyph.x, glyph.y, glyph.width as f64, glyph.height as f64, canvas.width(), canvas.height())?;
        let (left, top, right, bottom) = clip_bounds(&state.clips, bounds, canvas.width(), canvas.height());
        const SAMPLES: u32 = 4;
        const SAMPLE_COUNT: u32 = SAMPLES * SAMPLES;
        for py in top..bottom {
            for px in left..right {
                let mut alpha_sum = 0u64;
                for sy in 0..SAMPLES {
                    for sx in 0..SAMPLES {
                        let dx = f64::from(px) + (f64::from(sx) + 0.5) / f64::from(SAMPLES);
                        let dy = f64::from(py) + (f64::from(sy) + 0.5) / f64::from(SAMPLES);
                        if !clips_contain(&state.clips, dx, dy) { continue; }
                        let (lx, ly) = inv.point(dx, dy);
                        let gx = (lx - glyph.x).floor() as i64;
                        let gy = (ly - glyph.y).floor() as i64;
                        if gx < 0 || gy < 0 || gx >= glyph.width as i64 || gy >= glyph.height as i64 { continue; }
                        alpha_sum += u64::from(glyph.coverage[gy as usize * glyph.width + gx as usize])
                            * u64::from(color.0[3]);
                    }
                }
                if alpha_sum != 0 {
                    let mut covered = color;
                    covered.0[3] = ((alpha_sum + u64::from(SAMPLE_COUNT) * 127)
                        / (u64::from(SAMPLE_COUNT) * 255)) as u8;
                    blend_pixel(canvas, px, py, covered);
                }
            }
        }
        Ok(())
    }

    fn draw_texture(&self, canvas: &mut RgbaImage, state: &State, rect: Rect, texture: &RgbaImage) -> Result<(), RenderError> {
        let inv = state.transform.inverse().ok_or(RenderError::InvalidValue("singular transform"))?;
        let bounds = transformed_bounds(state.transform, rect.x, rect.y, rect.width, rect.height, canvas.width(), canvas.height())?;
        let (left, top, right, bottom) = clip_bounds(&state.clips, bounds, canvas.width(), canvas.height());
        const SAMPLES: u32 = 4;
        const SAMPLE_COUNT: u64 = u64::from(SAMPLES * SAMPLES);
        for py in top..bottom {
            for px in left..right {
                let mut alpha_sum = 0u64;
                let mut premultiplied = [0u64; 3];
                for sy in 0..SAMPLES {
                    for sx in 0..SAMPLES {
                        let dx = f64::from(px) + (f64::from(sx) + 0.5) / f64::from(SAMPLES);
                        let dy = f64::from(py) + (f64::from(sy) + 0.5) / f64::from(SAMPLES);
                        if !clips_contain(&state.clips, dx, dy) { continue; }
                        let (lx, ly) = inv.point(dx, dy);
                        let u = (lx - rect.x) / rect.width;
                        let v = (ly - rect.y) / rect.height;
                        if u < 0.0 || v < 0.0 || u >= 1.0 || v >= 1.0 { continue; }
                        let tx = (u * f64::from(texture.width())).floor() as u32;
                        let ty = (v * f64::from(texture.height())).floor() as u32;
                        let sample = texture.get_pixel(tx, ty);
                        let alpha = u64::from(sample.0[3]);
                        alpha_sum += alpha;
                        for channel in 0..3 {
                            premultiplied[channel] += u64::from(sample.0[channel]) * alpha;
                        }
                    }
                }
                if alpha_sum != 0 {
                    let mut pixel = Rgba([0, 0, 0, ((alpha_sum + SAMPLE_COUNT / 2) / SAMPLE_COUNT) as u8]);
                    for channel in 0..3 {
                        pixel.0[channel] = ((premultiplied[channel] + alpha_sum / 2) / alpha_sum) as u8;
                    }
                    blend_pixel(canvas, px, py, pixel);
                }
            }
        }
        Ok(())
    }
}

fn check_values(values:&[f64])->Result<(),RenderError>{
    if values.iter().any(|v|!v.is_finite()||v.abs()>MAX_RENDER_VALUE){Err(RenderError::InvalidValue("non-finite or outside safe bounds"))}else{Ok(())}
}
fn check_rect(x:f64,y:f64,w:f64,h:f64)->Result<(),RenderError>{
    check_values(&[x,y,w,h])?;
    if w<0.0||h<0.0{Err(RenderError::InvalidValue("negative rectangle dimension"))}else{Ok(())}
}
fn argb_to_rgba(argb:i32)->Rgba<u8>{
    let v=argb as u32; Rgba([((v>>16)&255) as u8,((v>>8)&255) as u8,(v&255) as u8,((v>>24)&255) as u8])
}
fn blend_pixel(canvas:&mut RgbaImage,x:i32,y:i32,src:Rgba<u8>){
    if x<0||y<0||x>=canvas.width() as i32||y>=canvas.height() as i32||src.0[3]==0{return;}
    let dst=canvas.get_pixel_mut(x as u32,y as u32);
    let sa=u32::from(src.0[3]);let da=u32::from(dst.0[3]);let out_a=sa+(da*(255-sa)+127)/255;
    if out_a==0{return;}
    for channel in 0..3 {
        let s=u32::from(src.0[channel]);let d=u32::from(dst.0[channel]);
        let premul=s*sa+(d*da*(255-sa)+127)/255;
        dst.0[channel]=((premul+out_a/2)/out_a).min(255) as u8;
    }
    dst.0[3]=out_a.min(255) as u8;
}
fn transformed_bounds(t:Transform,x:f64,y:f64,w:f64,h:f64,canvas_w:u32,canvas_h:u32)->Result<(i32,i32,i32,i32),RenderError>{
    check_values(&[x,y,w,h])?;
    let pts=[t.point(x,y),t.point(x+w,y),t.point(x,y+h),t.point(x+w,y+h)];
    if pts.iter().any(|(a,b)|!a.is_finite()||!b.is_finite()||a.abs()>MAX_RENDER_VALUE*16.0||b.abs()>MAX_RENDER_VALUE*16.0){return Err(RenderError::InvalidValue("transformed bounds outside safe range"));}
    let min_x=pts.iter().map(|p|p.0).fold(f64::INFINITY,f64::min).floor().max(0.0) as i32;
    let min_y=pts.iter().map(|p|p.1).fold(f64::INFINITY,f64::min).floor().max(0.0) as i32;
    let max_x=pts.iter().map(|p|p.0).fold(f64::NEG_INFINITY,f64::max).ceil().min(f64::from(canvas_w)) as i32;
    let max_y=pts.iter().map(|p|p.1).fold(f64::NEG_INFINITY,f64::max).ceil().min(f64::from(canvas_h)) as i32;
    Ok((min_x,min_y,max_x,max_y))
}
fn clip_bounds(clips:&[[(f64,f64);4]],bounds:(i32,i32,i32,i32),w:u32,h:u32)->(i32,i32,i32,i32){let mut r=bounds;for p in clips{let x0=p.iter().map(|v|v.0).fold(f64::INFINITY,f64::min).floor().max(0.0) as i32;let y0=p.iter().map(|v|v.1).fold(f64::INFINITY,f64::min).floor().max(0.0) as i32;let x1=p.iter().map(|v|v.0).fold(f64::NEG_INFINITY,f64::max).ceil().min(f64::from(w)) as i32;let y1=p.iter().map(|v|v.1).fold(f64::NEG_INFINITY,f64::max).ceil().min(f64::from(h)) as i32;r=(r.0.max(x0),r.1.max(y0),r.2.min(x1),r.3.min(y1));}(r.0.max(0),r.1.max(0),r.2.min(w as i32),r.3.min(h as i32))}
fn clips_contain(clips:&[[(f64,f64);4]],x:f64,y:f64)->bool{clips.iter().all(|p|{let mut sign=0i8;for i in 0..4{let a=p[i];let b=p[(i+1)%4];let c=(b.0-a.0)*(y-a.1)-(b.1-a.1)*(x-a.0);if c.abs()<=1e-9{continue;}let n=if c>0.0{1}else{-1};if sign!=0&&sign!=n{return false;}sign=n;}true})}

#[cfg(test)]
mod tests{
    use super::*;
    use futr_ir::{RenderCommand,Scene};
    use image::codecs::gif::{GifEncoder, Repeat};
    use image::{Delay, Frame};
    #[test]
    fn paints_rectangles_and_transforms(){
        let scene=Scene::new(8,8,vec![
            RenderCommand::FillRect{x:0.0,y:0.0,width:2.0,height:2.0,argb:-1},
            RenderCommand::Push,
            RenderCommand::Translate{x:3.0,y:3.0},
            RenderCommand::FillRect{x:0.0,y:0.0,width:2.0,height:2.0,argb:-65536},
            RenderCommand::Pop,
        ]).unwrap();
        let image=FrameRenderer::new().render_rgba(&scene,&TextureStore::new()).unwrap();
        assert_eq!(image.get_pixel(0,0).0,[255,255,255,255]);
        assert_eq!(image.get_pixel(3,3).0,[255,0,0,255]);
        assert_eq!(image.get_pixel(7,7).0,[0,0,0,0]);
    }

    #[test]
    fn rotated_clip_preserves_transformed_geometry(){let scene=Scene::new(16,16,vec![RenderCommand::Push,RenderCommand::Translate{x:8.0,y:8.0},RenderCommand::Rotate{degrees:45.0},RenderCommand::Clip{x:-3.0,y:-3.0,width:6.0,height:6.0},RenderCommand::FillRect{x:-8.0,y:-8.0,width:16.0,height:16.0,argb:-1},RenderCommand::Pop]).unwrap();let image=FrameRenderer::new().render_rgba(&scene,&TextureStore::new()).unwrap();assert_eq!(image.get_pixel(8,8).0,[255,255,255,255]);assert_eq!(image.get_pixel(4,4).0,[0,0,0,0]);assert_eq!(image.get_pixel(11,11).0,[0,0,0,0]);assert!(image.pixels().filter(|p|p.0[3]>0).count()<64);}
    #[test]
    fn nested_clips_intersect_in_device_space(){let scene=Scene::new(12,12,vec![RenderCommand::Push,RenderCommand::Clip{x:1.0,y:1.0,width:10.0,height:10.0},RenderCommand::Translate{x:3.0,y:0.0},RenderCommand::Clip{x:0.0,y:0.0,width:5.0,height:12.0},RenderCommand::FillRect{x:0.0,y:0.0,width:12.0,height:12.0,argb:-1},RenderCommand::Pop]).unwrap();let image=FrameRenderer::new().render_rgba(&scene,&TextureStore::new()).unwrap();assert_eq!(image.get_pixel(3,5).0[3],255);assert_eq!(image.get_pixel(2,5).0[3],0);assert_eq!(image.get_pixel(8,5).0[3],0);}
    #[test]
    fn fractional_shape_edges_use_coverage_alpha() {
        let scene = Scene::new(3, 2, vec![
            RenderCommand::FillRect {
                x: 0.25, y: 0.0, width: 1.0, height: 1.0, argb: -1,
            },
        ]).unwrap();
        let image = FrameRenderer::new()
            .render_rgba(&scene, &TextureStore::new()).unwrap();
        assert_eq!(image.get_pixel(0, 0).0[3], 191);
        assert_eq!(image.get_pixel(1, 0).0[3], 64);
        assert_eq!(image.get_pixel(2, 0).0[3], 0);
    }

    #[test]
    fn texture_clip_edges_receive_fractional_coverage() {
        let mut textures = TextureStore::new();
        textures.insert_rgba("solid", RgbaImage::from_pixel(1, 1, Rgba([255, 0, 0, 255]))).unwrap();
        let scene = Scene::new(3, 2, vec![
            RenderCommand::Clip { x: 0.25, y: 0.0, width: 1.0, height: 1.0 },
            RenderCommand::Texture { asset_id: "solid".into(), x: 0.0, y: 0.0, width: 3.0, height: 2.0 },
        ]).unwrap();
        let image = FrameRenderer::new().render_rgba(&scene, &textures).unwrap();
        assert_eq!(image.get_pixel(0, 0).0[3], 191);
        assert_eq!(image.get_pixel(1, 0).0[3], 64);
        assert_eq!(image.get_pixel(2, 0).0[3], 0);
    }

    #[test]
    fn rejects_unbalanced_state(){
        let scene=Scene::new(1,1,vec![RenderCommand::Push]).unwrap();
        assert!(matches!(FrameRenderer::new().render_rgba(&scene,&TextureStore::new()),Err(RenderError::UnbalancedStack)));
    }
    #[test]
    fn decodes_and_draws_bounded_texture_assets(){
        let source=Scene::new(1,1,vec![RenderCommand::FillRect{x:0.0,y:0.0,width:1.0,height:1.0,argb:-16711936}]).unwrap();
        let png=FrameRenderer::new().render_png(&source,&TextureStore::new()).unwrap();
        let mut textures=TextureStore::new();
        textures.insert_encoded("pixel",&png).unwrap();
        let scene=Scene::new(2,2,vec![RenderCommand::Texture{asset_id:"pixel".into(),x:0.0,y:0.0,width:2.0,height:2.0}]).unwrap();
        let rendered=FrameRenderer::new().render_rgba(&scene,&textures).unwrap();
        assert_eq!(rendered.get_pixel(0,0).0,[0,255,0,255]);
        assert!(textures.insert_encoded("bad",&[0,1,2,3]).is_err());
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn rasterizes_shaped_latin_and_arabic_glyphs() {
        let font_bytes = std::fs::read("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf")
            .expect("CI installs fonts-dejavu-core");
        let mut renderer = FrameRenderer::new();
        renderer.fonts_mut().insert("DejaVu", &font_bytes).unwrap();
        let scene = Scene::new(320, 72, vec![
            RenderCommand::Text {
                text: "office مرحبا שלום".into(),
                x: 8.0,
                baseline_y: 48.0,
                font: "DejaVu".into(),
                size: 24.0,
                argb: -1,
            },
        ]).unwrap();
        let image = renderer.render_rgba(&scene, &TextureStore::new()).unwrap();
        assert!(image.pixels().any(|pixel| pixel.0[3] > 0));
    }

    #[test]
    fn decodes_additional_still_image_formats() {
        let source = RgbaImage::from_pixel(2, 2, Rgba([30, 90, 180, 255]));
        for format in [ImageFormat::Qoi, ImageFormat::Tga, ImageFormat::Pnm] {
            let mut cursor = Cursor::new(Vec::new());
            DynamicImage::ImageRgba8(source.clone())
                .write_to(&mut cursor, format)
                .expect("encode test fixture");
            let id = format!("{format:?}");
            let mut store = TextureStore::new();
            store.insert_encoded_as(id.clone(), &cursor.into_inner(), format).unwrap();
            let decoded = store.get(&id).unwrap();
            assert_eq!(decoded.dimensions(), (2, 2));
            assert_eq!(decoded.get_pixel(0, 0).0, [30, 90, 180, 255]);
        }
    }

    #[test]
    fn decodes_bounded_animated_gif_frames_and_delays() {
        let first = Frame::from_parts(
            RgbaImage::from_pixel(2, 2, Rgba([255, 0, 0, 255])),
            0,
            0,
            Delay::from_numer_denom_ms(80, 1),
        );
        let second = Frame::from_parts(
            RgbaImage::from_pixel(2, 2, Rgba([0, 255, 0, 255])),
            0,
            0,
            Delay::from_numer_denom_ms(120, 1),
        );
        let mut output = Cursor::new(Vec::new());
        {
            let mut encoder = GifEncoder::new(&mut output);
            encoder.set_repeat(Repeat::Infinite).unwrap();
            encoder.encode_frames([first, second]).unwrap();
        }

        let animation = decode_gif_animation(&output.into_inner()).unwrap();
        assert_eq!((animation.width, animation.height), (2, 2));
        assert_eq!(animation.frame_count(), 2);
        assert_eq!(animation.decoded_bytes(), 32);
        assert!(animation.frames.iter().any(|frame| frame.delay_numerator_ms > 0));
    }

    #[test]
    fn rejects_oversized_or_non_gif_animation_input() {
        assert!(decode_gif_animation(&[]).is_err());
        assert!(decode_gif_animation(&[0, 1, 2, 3]).is_err());
        assert!(matches!(
            decode_gif_animation(&vec![0; MAX_TEXTURE_BYTES + 1]),
            Err(RenderError::InvalidTexture(_))
        ));
    }

    #[test]
    fn rasterizes_static_svg_with_bounded_output() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10" viewBox="0 0 20 10">
            <rect x="0" y="0" width="20" height="10" fill="#336699"/>
        </svg>"##;
        let renderer = FrameRenderer::new();
        let image = renderer.rasterize_svg(svg, 40, 20).unwrap();
        assert_eq!(image.dimensions(), (40, 20));
        assert_eq!(image.get_pixel(20, 10).0, [51, 102, 153, 255]);

        let mut textures = TextureStore::new();
        renderer.insert_svg_texture(&mut textures, "vector-logo", svg, 20, 10).unwrap();
        assert_eq!(textures.get("vector-logo").unwrap().dimensions(), (20, 10));
    }

    #[test]
    fn ignores_external_svg_image_references_and_rejects_invalid_limits() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">
            <image href="file:///etc/passwd" width="10" height="10"/>
            <rect width="10" height="10" fill="#ff0000"/>
        </svg>"##;
        let renderer = FrameRenderer::new();
        let output = renderer.rasterize_svg(svg, 10, 10).unwrap();
        assert_eq!(output.get_pixel(5, 5).0, [255, 0, 0, 255]);
        assert!(renderer.rasterize_svg(svg, 0, 10).is_err());
        assert!(renderer.rasterize_svg(&vec![b'x'; MAX_SVG_BYTES + 1], 10, 10).is_err());

        let external_only = br##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">
            <image href="file:///etc/passwd" width="10" height="10"/>
        </svg>"##;
        let blocked = renderer.rasterize_svg(external_only, 10, 10).unwrap();
        assert!(blocked.pixels().all(|pixel| pixel.0[3] == 0));

        let dtd = br#"<!DOCTYPE svg [<!ENTITY x "boom">]><svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"/>"#;
        assert!(renderer.rasterize_svg(dtd, 10, 10).is_err());
    }

    #[test]
    fn creates_png(){
        let scene=Scene::new(2,2,vec![RenderCommand::FillRect{x:0.0,y:0.0,width:2.0,height:2.0,argb:-1}]).unwrap();
        let png=FrameRenderer::new().render_png(&scene,&TextureStore::new()).unwrap();
        assert_eq!(&png[..8],b"\x89PNG\r\n\x1a\n");
    }
}
