use qrcode::{Color, EcLevel, QrCode};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

const QUIET_ZONE_MODULES: usize = 4;
const TARGET_IMAGE_SIZE: usize = 768;

/// Encode `text` as a QR code and render it to a crisp RGBA image.
///
/// The rendered image includes the four-module quiet zone required by the QR
/// specification. Error correction is tried at level M first, then L so that
/// larger clipboard contents still fit when possible.
pub fn qr_image_for_text(text: &str) -> Result<Image, String> {
    if text.is_empty() {
        return Err("the clipboard is empty".into());
    }

    let code = QrCode::with_error_correction_level(text.as_bytes(), EcLevel::M)
        .or_else(|_| QrCode::with_error_correction_level(text.as_bytes(), EcLevel::L))
        .map_err(|_| {
            "this clipboard content is too large to fit in a QR code (the limit is about 2.9 KB of binary data)"
                .to_string()
        })?;

    Ok(render_qr(&code))
}

fn render_qr(code: &QrCode) -> Image {
    let modules = code.width();
    let modules_with_quiet_zone = modules + QUIET_ZONE_MODULES * 2;
    let scale = (TARGET_IMAGE_SIZE / modules_with_quiet_zone).max(1);
    let size = modules_with_quiet_zone * scale;

    let mut pixels = SharedPixelBuffer::<Rgba8Pixel>::new(size as u32, size as u32);
    let dark = Rgba8Pixel {
        r: 17,
        g: 24,
        b: 39,
        a: 255,
    };
    let light = Rgba8Pixel {
        r: 255,
        g: 255,
        b: 255,
        a: 255,
    };

    let pixel_slice = pixels.make_mut_slice();
    pixel_slice.fill(light);

    let colors = code.to_colors();
    for module_y in 0..modules {
        for module_x in 0..modules {
            if colors[module_y * modules + module_x] == Color::Dark {
                let start_x = (module_x + QUIET_ZONE_MODULES) * scale;
                let start_y = (module_y + QUIET_ZONE_MODULES) * scale;

                for y in start_y..start_y + scale {
                    for x in start_x..start_x + scale {
                        pixel_slice[y * size + x] = dark;
                    }
                }
            }
        }
    }

    Image::from_rgba8(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_a_square_qr_image() {
        let image = qr_image_for_text("https://example.com").expect("QR generation should succeed");
        let size = image.size();

        assert!(size.width >= 29);
        assert_eq!(size.width, size.height);
    }

    #[test]
    fn handles_unicode_text() {
        assert!(qr_image_for_text("Hello, 世界 👋").is_ok());
    }

    #[test]
    fn rejects_content_that_cannot_fit() {
        let oversized = "x".repeat(10_000);
        assert!(qr_image_for_text(&oversized).is_err());
    }
}
