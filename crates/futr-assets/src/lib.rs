//! Bounded, platform-neutral texture asset storage.

use std::collections::HashMap;
use std::io::Cursor;
use std::sync::{Arc, RwLock};

use thiserror::Error;

pub const MAX_TEXTURE_DIMENSION: u32 = 4096;
pub const MAX_TEXTURE_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_TEXTURE_ID_BYTES: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Texture {
    width: u32,
    height: u32,
    rgba: Arc<[u8]>,
}

impl Texture {
    /// Creates an RGBA8 texture. Input bytes are copied into immutable shared storage.
    pub fn new(width: u32, height: u32, rgba: impl Into<Arc<[u8]>>) -> Result<Self, TextureError> {
        if width == 0 || height == 0 || width > MAX_TEXTURE_DIMENSION || height > MAX_TEXTURE_DIMENSION {
            return Err(TextureError::InvalidDimensions { width, height });
        }
        let rgba = rgba.into();
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or(TextureError::SizeOverflow)?;
        if expected > MAX_TEXTURE_BYTES {
            return Err(TextureError::TextureTooLarge(expected));
        }
        if rgba.len() != expected {
            return Err(TextureError::InvalidByteLength { expected, actual: rgba.len() });
        }
        Ok(Self { width, height, rgba })
    }

    pub fn width(&self) -> u32 { self.width }
    pub fn height(&self) -> u32 { self.height }
    pub fn rgba(&self) -> &[u8] { &self.rgba }
}

#[derive(Debug, Default)]
pub struct TextureStore {
    textures: RwLock<HashMap<String, Arc<Texture>>>,
}

impl TextureStore {
    pub fn new() -> Self { Self::default() }

    pub fn put(&self, id: impl Into<String>, texture: Texture) -> Result<(), TextureError> {
        let id = id.into();
        if id.trim().is_empty() { return Err(TextureError::BlankId); }
        if id.len() > MAX_TEXTURE_ID_BYTES { return Err(TextureError::IdTooLong(id.len())); }
        self.textures.write().map_err(|_| TextureError::LockPoisoned)?
            .insert(id, Arc::new(texture));
        Ok(())
    }

    pub fn get(&self, id: &str) -> Result<Option<Arc<Texture>>, TextureError> {
        Ok(self.textures.read().map_err(|_| TextureError::LockPoisoned)?.get(id).cloned())
    }

    pub fn size(&self) -> Result<usize, TextureError> {
        Ok(self.textures.read().map_err(|_| TextureError::LockPoisoned)?.len())
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum TextureError {
    #[error("texture dimensions {width}x{height} are outside the allowed range")]
    InvalidDimensions { width: u32, height: u32 },
    #[error("texture byte size overflow")]
    SizeOverflow,
    #[error("texture requires {0} bytes; maximum is 67108864")]
    TextureTooLarge(usize),
    #[error("texture has {actual} bytes; expected {expected}")]
    InvalidByteLength { expected: usize, actual: usize },
    #[error("texture id cannot be blank")]
    BlankId,
    #[error("texture id is {0} bytes; maximum is 256")]
    IdTooLong(usize),
    #[error("texture store lock is poisoned")]
    LockPoisoned,
    #[error("PNG decoding failed: {0}")]
    PngDecode(String),
    #[error("only RGBA8 PNG images are supported")]
    UnsupportedPngFormat,
}

/// Decode a bounded RGBA8 PNG into an immutable texture.
pub fn decode_png(bytes: &[u8]) -> Result<Texture, TextureError> {
    let decoder = png::Decoder::new(Cursor::new(bytes));
    let mut reader = decoder.read_info().map_err(|error| TextureError::PngDecode(error.to_string()))?;
    let info = reader.info();
    let (width, height) = (info.width, info.height);
    if width == 0 || height == 0 || width > MAX_TEXTURE_DIMENSION || height > MAX_TEXTURE_DIMENSION {
        return Err(TextureError::InvalidDimensions { width, height });
    }
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return Err(TextureError::UnsupportedPngFormat);
    }
    let expected = (width as usize).checked_mul(height as usize)
        .and_then(|pixels| pixels.checked_mul(4)).ok_or(TextureError::SizeOverflow)?;
    if expected > MAX_TEXTURE_BYTES {
        return Err(TextureError::TextureTooLarge(expected));
    }
    let mut decoded = vec![0; reader.output_buffer_size()];
    let output = reader.next_frame(&mut decoded)
        .map_err(|error| TextureError::PngDecode(error.to_string()))?;
    if output.width != width || output.height != height || output.color_type != png::ColorType::Rgba
        || output.bit_depth != png::BitDepth::Eight || output.buffer_size() != expected {
        return Err(TextureError::UnsupportedPngFormat);
    }
    decoded.truncate(expected);
    Texture::new(width, height, decoded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_rgba8_png() {
        let mut encoded = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut encoded, 1, 1);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&[12, 34, 56, 255]).unwrap();
        }
        let texture = decode_png(&encoded).unwrap();
        assert_eq!((texture.width(), texture.height()), (1, 1));
        assert_eq!(texture.rgba(), &[12, 34, 56, 255]);
    }

    #[test]
    fn rejects_invalid_png_data() {
        assert!(matches!(decode_png(b"not a png"), Err(TextureError::PngDecode(_))));
    }

    #[test]
    fn rejects_non_rgba_png() {
        let mut encoded = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut encoded, 1, 1);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&[12, 34, 56]).unwrap();
        }
        assert!(matches!(decode_png(&encoded), Err(TextureError::UnsupportedPngFormat)));
    }

    #[test]
    fn stores_and_retrieves_immutable_rgba_texture() {
        let store = TextureStore::new();
        let texture = Texture::new(2, 1, vec![255, 0, 0, 255, 0, 255, 0, 255]).unwrap();
        store.put("ui/icon", texture).unwrap();
        let found = store.get("ui/icon").unwrap().unwrap();
        assert_eq!((found.width(), found.height()), (2, 1));
        assert_eq!(found.rgba(), &[255, 0, 0, 255, 0, 255, 0, 255]);
        assert_eq!(store.size().unwrap(), 1);
    }

    #[test]
    fn replacement_keeps_one_registry_entry() {
        let store = TextureStore::new();
        store.put("icon", Texture::new(1, 1, vec![0; 4]).unwrap()).unwrap();
        store.put("icon", Texture::new(1, 1, vec![1; 4]).unwrap()).unwrap();
        assert_eq!(store.size().unwrap(), 1);
        assert_eq!(store.get("icon").unwrap().unwrap().rgba(), &[1; 4]);
    }

    #[test]
    fn rejects_invalid_dimensions_and_byte_lengths() {
        assert!(matches!(Texture::new(0, 1, Vec::new()), Err(TextureError::InvalidDimensions { .. })));
        assert!(matches!(Texture::new(2, 2, vec![0; 4]), Err(TextureError::InvalidByteLength { .. })));
    }

    #[test]
    fn rejects_blank_and_oversized_identifiers() {
        let store = TextureStore::new();
        let texture = Texture::new(1, 1, vec![0; 4]).unwrap();
        assert_eq!(store.put("  ", texture.clone()).unwrap_err(), TextureError::BlankId);
        assert!(matches!(
            store.put("x".repeat(MAX_TEXTURE_ID_BYTES + 1), texture),
            Err(TextureError::IdTooLong(_))
        ));
    }

    #[test]
    fn dimensions_are_bounded_before_allocation() {
        assert!(matches!(Texture::new(4097, 1, Vec::new()), Err(TextureError::InvalidDimensions { .. })));
    }
}
