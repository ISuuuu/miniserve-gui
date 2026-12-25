use std::io::Cursor;

use image::{DynamicImage, ImageFormat, Luma};
use qrcode::QrCode;

use crate::state::QrImage;

/// 生成二维码内存图像（PNG 字节）。
pub fn generate_qr_image(data: &str) -> Result<QrImage, String> {
    let code = QrCode::new(data.as_bytes()).map_err(|e| e.to_string())?;
    let luma = code.render::<Luma<u8>>().min_dimensions(260, 260).build();
    let (width, height) = luma.dimensions();

    let mut png_bytes = Vec::new();
    let mut cursor = Cursor::new(&mut png_bytes);
    DynamicImage::ImageLuma8(luma)
        .write_to(&mut cursor, ImageFormat::Png)
        .map_err(|e| e.to_string())?;

    Ok(QrImage {
        width,
        height,
        png_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_qr_image() {
        let img = generate_qr_image("http://127.0.0.1:8080").unwrap();
        assert!(img.width >= 260);
        assert!(img.height >= 260);
        assert!(img.png_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
    }
}
