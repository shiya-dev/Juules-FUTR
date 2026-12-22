//! Small deterministic CPU raster backend.
//!
//! The initial backend supports solid rectangles and alpha compositing. Text is
//! intentionally reported as unsupported until a real shaping and font pipeline
//! is integrated; it is never silently replaced with placeholder glyphs.

use futr_assets::Texture;
use futr_core::{Color, DrawCommand, Scene, ValidationError};
use thiserror::Error;
use std::io::Cursor;

pub const MAX_RENDER_PIXELS: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImage {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl RgbaImage {
    pub fn new(width: u32, height: u32, clear: Color) -> Result<Self, RenderError> {
        if width == 0 || height == 0 {
            return Err(RenderError::InvalidImageDimensions { width, height });
        }
        if u64::from(width) * u64::from(height) > MAX_RENDER_PIXELS {
            return Err(RenderError::ImageTooLarge);
        }
        let len = (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(4))
            .ok_or(RenderError::ImageTooLarge)?;
        let mut pixels = vec![0; len];
        for pixel in pixels.chunks_exact_mut(4) {
            pixel.copy_from_slice(&[clear.r, clear.g, clear.b, clear.a]);
        }
        Ok(Self { width, height, pixels })
    }

    pub fn width(&self) -> u32 { self.width }
    pub fn height(&self) -> u32 { self.height }
    pub fn pixels(&self) -> &[u8] { &self.pixels }

    /// Encode this image as a standards-compliant RGBA PNG.
    pub fn encode_png(&self) -> Result<Vec<u8>, RenderError> {
        let mut output = Cursor::new(Vec::new());
        {
            let mut encoder = png::Encoder::new(&mut output, self.width, self.height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().map_err(RenderError::Png)?;
            writer.write_image_data(&self.pixels).map_err(RenderError::Png)?;
        }
        Ok(output.into_inner())
    }

    fn blend_pixel(&mut self, x: u32, y: u32, source: Color) {
        let offset = ((y * self.width + x) * 4) as usize;
        let destination = &mut self.pixels[offset..offset + 4];
        let sa = u32::from(source.a);
        let da = u32::from(destination[3]);
        let out_a = sa + (da * (255 - sa) + 127) / 255;

        if out_a == 0 {
            destination.fill(0);
            return;
        }

        for (channel, src) in [source.r, source.g, source.b].into_iter().enumerate() {
            let src_premul = u32::from(src) * sa;
            let dst_premul = u32::from(destination[channel]) * da * (255 - sa) / 255;
            destination[channel] = ((src_premul + dst_premul + out_a / 2) / out_a) as u8;
        }
        destination[3] = out_a as u8;
    }


    /// Draw an RGBA8 texture using nearest-neighbour sampling and source-over alpha.
    pub fn draw_texture(
        &mut self, texture: &Texture, x: f32, y: f32, width: f32, height: f32,
    ) -> Result<(), RenderError> {
        if ![x, y, width, height].iter().all(|value| value.is_finite())
            || width <= 0.0 || height <= 0.0
            || !(x + width).is_finite() || !(y + height).is_finite()
        {
            return Err(RenderError::InvalidTextureGeometry);
        }
        let left = x.floor().max(0.0).min(self.width as f32) as u32;
        let top = y.floor().max(0.0).min(self.height as f32) as u32;
        let right = (x + width).ceil().max(0.0).min(self.width as f32) as u32;
        let bottom = (y + height).ceil().max(0.0).min(self.height as f32) as u32;
        if left >= right || top >= bottom { return Ok(()); }

        let texture_width = texture.width() as usize;
        let texture_height = texture.height() as usize;
        let pixels = texture.rgba();
        for py in top..bottom {
            let v = (((py as f32 + 0.5 - y) / height) * texture_height as f32)
                .floor().clamp(0.0, texture_height as f32 - 1.0) as usize;
            for px in left..right {
                let u = (((px as f32 + 0.5 - x) / width) * texture_width as f32)
                    .floor().clamp(0.0, texture_width as f32 - 1.0) as usize;
                let offset = (v * texture_width + u) * 4;
                self.blend_pixel(px, py, Color::rgba(
                    pixels[offset], pixels[offset + 1], pixels[offset + 2], pixels[offset + 3],
                ));
            }
        }
        Ok(())
    }

    fn fill_rect(&mut self, x: f32, y: f32, width: f32, height: f32, color: Color) {
        let left = x.floor().max(0.0) as u32;
        let top = y.floor().max(0.0) as u32;
        let right = (x + width).ceil().max(0.0).min(self.width as f32) as u32;
        let bottom = (y + height).ceil().max(0.0).min(self.height as f32) as u32;

        for py in top..bottom {
            for px in left..right {
                self.blend_pixel(px, py, color);
            }
        }
    }
}

pub fn render_scene(scene: &Scene, clear: Color) -> Result<RgbaImage, RenderError> {
    render_scene_with_textures(scene, clear, &futr_assets::TextureStore::new())
}

/// Render a scene using a caller-owned texture registry.
pub fn render_scene_with_textures(
    scene: &Scene,
    clear: Color,
    textures: &futr_assets::TextureStore,
) -> Result<RgbaImage, RenderError> {
    scene.validate()?;
    let mut image = RgbaImage::new(scene.width, scene.height, clear)?;

    for (index, command) in scene.commands.iter().enumerate() {
        match command {
            DrawCommand::Rect { x, y, width, height, color } => {
                image.fill_rect(*x, *y, *width, *height, *color);
            }
            DrawCommand::Texture { asset, x, y, width, height } => {
                let texture = textures.get(asset)?
                    .ok_or_else(|| RenderError::MissingTexture { index, asset: asset.clone() })?;
                image.draw_texture(&texture, *x, *y, *width, *height)?;
            }
            DrawCommand::Text { .. } => {
                return Err(RenderError::UnsupportedCommand { index, command: "text" });
            }
        }
    }

    Ok(image)
}

#[derive(Debug, Error)]
pub enum RenderError {
    #[error("invalid image dimensions {width}x{height}")]
    InvalidImageDimensions { width: u32, height: u32 },
    #[error("requested image is too large for this platform")]
    ImageTooLarge,
    #[error("texture destination geometry must be finite with positive extents")]
    InvalidTextureGeometry,
    #[error("scene command {index} references missing texture asset '{asset}'")]
    MissingTexture { index: usize, asset: String },
    #[error("texture store error: {0}")]
    TextureStore(#[from] futr_assets::TextureError),
    #[error("PNG encoding failed: {0}")]
    Png(#[source] png::EncodingError),
    #[error("scene validation failed: {0}")]
    InvalidScene(#[from] ValidationError),
    #[error("command {index} ({command}) is not supported by this backend")]
    UnsupportedCommand { index: usize, command: &'static str },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_clipped_rectangle_into_rgba_buffer() {
        let mut scene = Scene::new(4, 3);
        scene.commands.push(DrawCommand::Rect {
            x: 2.0, y: 1.0, width: 4.0, height: 4.0,
            color: Color::rgba(255, 0, 0, 255),
        });
        let image = render_scene(&scene, Color::rgba(0, 0, 0, 255)).unwrap();
        assert_eq!(&image.pixels()[24..][..4], &[255, 0, 0, 255]);
        assert_eq!(&image.pixels()[0..4], &[0, 0, 0, 255]);
    }

    #[test]
    fn alpha_blends_over_clear_color() {
        let mut scene = Scene::new(1, 1);
        scene.commands.push(DrawCommand::Rect {
            x: 0.0, y: 0.0, width: 1.0, height: 1.0,
            color: Color::rgba(255, 0, 0, 128),
        });
        let image = render_scene(&scene, Color::rgba(0, 0, 255, 255)).unwrap();
        assert_eq!(&image.pixels()[..4], &[128, 0, 127, 255]);
    }



    #[test]
    fn renders_texture_command_from_registry() {
        let texture = Texture::new(1, 1, vec![10, 20, 30, 255]).unwrap();
        let store = futr_assets::TextureStore::new();
        store.put("ui/logo", texture).unwrap();
        let mut scene = Scene::new(2, 1);
        scene.commands.push(DrawCommand::Texture {
            asset: "ui/logo".into(), x: 1.0, y: 0.0, width: 1.0, height: 1.0,
        });
        let image = render_scene_with_textures(&scene, Color::rgba(0, 0, 0, 255), &store).unwrap();
        assert_eq!(&image.pixels()[0..4], &[0, 0, 0, 255]);
        assert_eq!(&image.pixels()[4..8], &[10, 20, 30, 255]);
    }

    #[test]
    fn reports_missing_texture_assets() {
        let mut scene = Scene::new(1, 1);
        scene.commands.push(DrawCommand::Texture {
            asset: "missing".into(), x: 0.0, y: 0.0, width: 1.0, height: 1.0,
        });
        assert!(matches!(
            render_scene_with_textures(&scene, Color::rgba(0, 0, 0, 0), &futr_assets::TextureStore::new()),
            Err(RenderError::MissingTexture { index: 0, .. })
        ));
    }

    #[test]
    fn draws_texture_with_nearest_sampling_and_alpha() {
        let texture = Texture::new(2, 1, vec![255, 0, 0, 255, 0, 255, 0, 128]).unwrap();
        let mut image = RgbaImage::new(4, 1, Color::rgba(0, 0, 0, 255)).unwrap();
        image.draw_texture(&texture, 0.0, 0.0, 4.0, 1.0).unwrap();
        assert_eq!(&image.pixels()[0..4], &[255, 0, 0, 255]);
        assert_eq!(&image.pixels()[4..8], &[255, 0, 0, 255]);
        assert_eq!(&image.pixels()[8..12], &[0, 128, 0, 255]);
        assert_eq!(&image.pixels()[12..16], &[0, 128, 0, 255]);
    }

    #[test]
    fn clips_texture_to_image_bounds() {
        let texture = Texture::new(1, 1, vec![9, 8, 7, 255]).unwrap();
        let mut image = RgbaImage::new(2, 1, Color::rgba(0, 0, 0, 255)).unwrap();
        image.draw_texture(&texture, -1.0, 0.0, 2.0, 1.0).unwrap();
        assert_eq!(&image.pixels()[0..4], &[9, 8, 7, 255]);
        assert_eq!(&image.pixels()[4..8], &[0, 0, 0, 255]);
    }

    #[test]
    fn rejects_invalid_texture_destination_geometry() {
        let texture = Texture::new(1, 1, vec![0; 4]).unwrap();
        let mut image = RgbaImage::new(1, 1, Color::rgba(0, 0, 0, 0)).unwrap();
        assert!(matches!(
            image.draw_texture(&texture, 0.0, 0.0, f32::NAN, 1.0),
            Err(RenderError::InvalidTextureGeometry)
        ));
    }

    #[test]
    fn encodes_rgba_png() {
        let image = RgbaImage::new(2, 1, Color::rgba(1, 2, 3, 255)).unwrap();
        let encoded = image.encode_png().unwrap();
        assert_eq!(&encoded[..8], b"\x89PNG\r\n\x1a\n");
    }

    #[test]
    fn rejects_unreasonably_large_images_before_allocating() {
        assert!(matches!(
            RgbaImage::new(16_384, 16_384, Color::rgba(0, 0, 0, 0)),
            Err(RenderError::ImageTooLarge)
        ));
    }

    #[test]
    fn reports_text_as_unsupported_instead_of_faking_it() {
        let mut scene = Scene::new(8, 8);
        scene.commands.push(DrawCommand::Text {
            x: 0.0, y: 0.0, text: "hello".into(),
            color: Color::rgba(255, 255, 255, 255), font_size: 12.0,
        });
        assert!(matches!(
            render_scene(&scene, Color::rgba(0, 0, 0, 255)),
            Err(RenderError::UnsupportedCommand { index: 0, command: "text" })
        ));
    }
}
