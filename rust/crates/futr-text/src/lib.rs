//! Unicode bidirectional analysis and OpenType shaping for FUTR.
//!
//! The crate converts UTF-8 text and a selected font into visual-order runs of
//! positioned glyph IDs. It deliberately does not rasterize glyphs or choose
//! fallback fonts; those responsibilities belong to higher-level layout and
//! rendering components.
//!
//! Shaping positions are in font units (units per em). Consumers must scale
//! advances and offsets for the output size.

use harfrust::{shape, Buffer, Direction, Font, ShapeOptions, ShaperFont};
use std::fmt;
use std::ops::Range;
use unicode_bidi::{BidiInfo, Level};

pub const MAX_TEXT_BYTES: usize = 1 * 1024 * 1024;
pub const MAX_FONT_BYTES: usize = 32 * 1024 * 1024;
pub const MAX_PARAGRAPHS: usize = 4_096;
pub const MAX_GLYPHS: usize = 65_536;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BaseDirection {
    Auto,
    LeftToRight,
    RightToLeft,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextDirection {
    LeftToRight,
    RightToLeft,
}

impl TextDirection {
    fn harfrust(self) -> Direction {
        match self {
            Self::LeftToRight => Direction::LeftToRight,
            Self::RightToLeft => Direction::RightToLeft,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisualRun {
    /// UTF-8 byte range in the original input string.
    pub source_range: Range<usize>,
    pub direction: TextDirection,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisualParagraph {
    /// UTF-8 byte range in the original input string.
    pub source_range: Range<usize>,
    /// Runs are in visual (display) order, not logical source order.
    pub runs: Vec<VisualRun>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShapedGlyph {
    pub glyph_id: u32,
    /// UTF-8 byte offset in the original input string.
    pub cluster: u32,
    pub x_advance: i32,
    pub y_advance: i32,
    pub x_offset: i32,
    pub y_offset: i32,
    pub unsafe_to_break: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShapedRun {
    pub source_range: Range<usize>,
    pub direction: TextDirection,
    /// Glyphs are already ordered for the run's writing direction.
    pub glyphs: Vec<ShapedGlyph>,
    pub total_x_advance: i64,
    pub total_y_advance: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShapedParagraph {
    pub source_range: Range<usize>,
    /// Runs are in visual order.
    pub runs: Vec<ShapedRun>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShapedText {
    pub paragraphs: Vec<ShapedParagraph>,
}

impl ShapedText {
    pub fn glyph_count(&self) -> usize {
        self.paragraphs.iter().flat_map(|p| &p.runs).map(|r| r.glyphs.len()).sum()
    }
}

#[derive(Debug)]
pub enum TextError {
    TextTooLarge(usize),
    FontTooLarge(usize),
    InvalidFont,
    TooManyParagraphs(usize),
    TooManyGlyphs(usize),
    BufferAllocationFailed,
    ShapeFailed(String),
    InvalidCluster(usize),
}

impl fmt::Display for TextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TextTooLarge(size) => write!(f, "text exceeds {MAX_TEXT_BYTES} UTF-8 bytes: {size}"),
            Self::FontTooLarge(size) => write!(f, "font exceeds {MAX_FONT_BYTES} bytes: {size}"),
            Self::InvalidFont => write!(f, "font data is invalid or unsupported"),
            Self::TooManyParagraphs(count) => write!(f, "paragraph count exceeds {MAX_PARAGRAPHS}: {count}"),
            Self::TooManyGlyphs(count) => write!(f, "shaped glyph count exceeds {MAX_GLYPHS}: {count}"),
            Self::BufferAllocationFailed => write!(f, "text shaping buffer could not allocate within its limits"),
            Self::ShapeFailed(message) => write!(f, "OpenType shaping failed: {message}"),
            Self::InvalidCluster(offset) => write!(f, "shaper returned a cluster outside its source run: {offset}"),
        }
    }
}
impl std::error::Error for TextError {}

pub struct FontFace {
    font: Font,
    units_per_em: u16,
}

impl FontFace {
    /// Parse the first face in a TTF/OTF file or font collection.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, TextError> {
        if bytes.len() > MAX_FONT_BYTES {
            return Err(TextError::FontTooLarge(bytes.len()));
        }
        if bytes.is_empty() {
            return Err(TextError::InvalidFont);
        }
        let font = Font::new(bytes.to_vec(), 0).ok_or(TextError::InvalidFont)?;
        let units_per_em = font.units_per_em();
        if units_per_em == 0 {
            return Err(TextError::InvalidFont);
        }
        Ok(Self { font, units_per_em })
    }

    pub fn units_per_em(&self) -> u16 {
        self.units_per_em
    }
}

/// Computes paragraph boundaries and Unicode Bidirectional Algorithm runs.
///
/// The resulting source ranges are UTF-8 byte ranges. A caller should shape
/// each run with the returned direction and then place runs in their listed
/// visual order.
pub fn resolve_visual_runs(
    text: &str,
    base_direction: BaseDirection,
) -> Result<Vec<VisualParagraph>, TextError> {
    validate_text(text)?;
    if text.is_empty() {
        return Ok(Vec::new());
    }

    let paragraph_level = match base_direction {
        BaseDirection::Auto => None,
        BaseDirection::LeftToRight => Some(Level::ltr()),
        BaseDirection::RightToLeft => Some(Level::rtl()),
    };
    let bidi = BidiInfo::new(text, paragraph_level);
    if bidi.paragraphs.len() > MAX_PARAGRAPHS {
        return Err(TextError::TooManyParagraphs(bidi.paragraphs.len()));
    }

    let mut paragraphs = Vec::with_capacity(bidi.paragraphs.len());
    for paragraph in &bidi.paragraphs {
        let (_, visual_runs) = bidi.visual_runs(paragraph, paragraph.range.clone());
        let mut runs = Vec::with_capacity(visual_runs.len());
        for range in visual_runs {
            if range.start >= range.end {
                continue;
            }
            let level = bidi.levels.get(range.start).ok_or(TextError::InvalidCluster(range.start))?;
            runs.push(VisualRun {
                source_range: range,
                direction: if level.is_rtl() {
                    TextDirection::RightToLeft
                } else {
                    TextDirection::LeftToRight
                },
            });
        }
        paragraphs.push(VisualParagraph {
            source_range: paragraph.range.clone(),
            runs,
        });
    }
    Ok(paragraphs)
}

pub struct TextShaper;

impl TextShaper {
    /// Shape text with one selected font. Font fallback and line layout are
    /// intentionally separate stages; missing glyphs remain glyph ID zero.
    pub fn shape_text(
        &self,
        font: &FontFace,
        text: &str,
        base_direction: BaseDirection,
    ) -> Result<ShapedText, TextError> {
        validate_text(text)?;
        let character_count = text.chars().count();
        if character_count > MAX_GLYPHS {
            return Err(TextError::TooManyGlyphs(character_count));
        }
        let visual_paragraphs = resolve_visual_runs(text, base_direction)?;
        let mut shaped = ShapedText {
            paragraphs: Vec::with_capacity(visual_paragraphs.len()),
        };
        let mut total_glyphs = 0usize;

        for paragraph in visual_paragraphs {
            let mut shaped_paragraph = ShapedParagraph {
                source_range: paragraph.source_range,
                runs: Vec::with_capacity(paragraph.runs.len()),
            };
            for run in paragraph.runs {
                let source = text.get(run.source_range.clone())
                    .ok_or(TextError::InvalidCluster(run.source_range.start))?;
                let shaper_font = ShaperFont::new(&font.font);
                let mut buffer = Buffer::new();
                buffer.push_str(source);
                if !buffer.allocation_successful() {
                    return Err(TextError::BufferAllocationFailed);
                }
                buffer.set_direction(run.direction.harfrust());
                buffer.guess_segment_properties();
                shape(&shaper_font, &mut buffer, ShapeOptions::new())
                    .map_err(|error| TextError::ShapeFailed(error.to_string()))?;
                if !buffer.allocation_successful() {
                    return Err(TextError::BufferAllocationFailed);
                }

                let infos = buffer.glyph_infos();
                let positions = buffer.glyph_positions();
                if infos.len() != positions.len() {
                    return Err(TextError::ShapeFailed("glyph and position arrays differ in length".into()));
                }
                total_glyphs = total_glyphs.checked_add(infos.len())
                    .ok_or(TextError::TooManyGlyphs(usize::MAX))?;
                if total_glyphs > MAX_GLYPHS {
                    return Err(TextError::TooManyGlyphs(total_glyphs));
                }

                let mut glyphs = Vec::with_capacity(infos.len());
                let mut total_x_advance = 0i64;
                let mut total_y_advance = 0i64;
                for (info, position) in infos.iter().zip(positions) {
                    let cluster = usize::try_from(info.cluster)
                        .map_err(|_| TextError::InvalidCluster(usize::MAX))?;
                    if cluster > source.len() {
                        return Err(TextError::InvalidCluster(cluster));
                    }
                    let absolute_cluster = run.source_range.start.checked_add(cluster)
                        .ok_or(TextError::InvalidCluster(usize::MAX))?;
                    let cluster = u32::try_from(absolute_cluster)
                        .map_err(|_| TextError::InvalidCluster(absolute_cluster))?;
                    total_x_advance = total_x_advance.saturating_add(i64::from(position.x_advance));
                    total_y_advance = total_y_advance.saturating_add(i64::from(position.y_advance));
                    glyphs.push(ShapedGlyph {
                        glyph_id: info.glyph_id,
                        cluster,
                        x_advance: position.x_advance,
                        y_advance: position.y_advance,
                        x_offset: position.x_offset,
                        y_offset: position.y_offset,
                        unsafe_to_break: info.unsafe_to_break(),
                    });
                }
                shaped_paragraph.runs.push(ShapedRun {
                    source_range: run.source_range,
                    direction: run.direction,
                    glyphs,
                    total_x_advance,
                    total_y_advance,
                });
            }
            shaped.paragraphs.push(shaped_paragraph);
        }
        Ok(shaped)
    }
}

fn validate_text(text: &str) -> Result<(), TextError> {
    if text.len() > MAX_TEXT_BYTES {
        Err(TextError::TextTooLarge(text.len()))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_mixed_ltr_and_rtl_runs_with_byte_ranges() {
        let text = concat!("Hello ", "שלום");
        let paragraphs = resolve_visual_runs(text, BaseDirection::LeftToRight).unwrap();
        assert_eq!(paragraphs.len(), 1);
        let runs = &paragraphs[0].runs;
        assert!(runs.iter().any(|run| run.direction == TextDirection::LeftToRight));
        assert!(runs.iter().any(|run| run.direction == TextDirection::RightToLeft));
        for run in runs {
            assert!(text.is_char_boundary(run.source_range.start));
            assert!(text.is_char_boundary(run.source_range.end));
            assert!(!run.source_range.is_empty());
        }
    }

    #[test]
    fn auto_direction_detects_rtl_paragraph() {
        let text = concat!("مرحبا", " world");
        let paragraphs = resolve_visual_runs(text, BaseDirection::Auto).unwrap();
        assert_eq!(paragraphs.len(), 1);
        assert!(paragraphs[0].runs.iter().any(|run| run.direction == TextDirection::RightToLeft));
    }

    #[test]
    fn rejects_invalid_or_oversized_inputs() {
        assert!(matches!(FontFace::from_bytes(&[]), Err(TextError::InvalidFont)));
        let oversized = "x".repeat(MAX_TEXT_BYTES + 1);
        assert!(matches!(
            resolve_visual_runs(&oversized, BaseDirection::Auto),
            Err(TextError::TextTooLarge(_))
        ));
        assert!(matches!(
            FontFace::from_bytes(&vec![0; MAX_FONT_BYTES + 1]),
            Err(TextError::FontTooLarge(_))
        ));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn shapes_latin_and_rtl_text_with_reference_font() {
        let path = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf";
        let bytes = std::fs::read(path).expect("CI installs fonts-dejavu-core");
        let font = FontFace::from_bytes(&bytes).unwrap();
        assert!(font.units_per_em() > 0);
        let text = concat!("office ", "مرحبا");
        let shaped = TextShaper.shape_text(&font, text, BaseDirection::Auto).unwrap();
        assert!(shaped.glyph_count() > 0);
        assert!(shaped.paragraphs[0].runs.iter().any(|run| {
            run.direction == TextDirection::RightToLeft && !run.glyphs.is_empty()
        }));
    }
}
