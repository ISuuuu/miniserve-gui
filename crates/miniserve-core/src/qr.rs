use std::io::Cursor;

use image::{DynamicImage, ImageFormat, Luma};
use qrcode::QrCode;

use crate::state::QrImage;

/// 生成二维码内存图像（同时提供 RGBA 像素缓冲与 PNG 字节）。
pub fn generate_qr_image(data: &str) -> Result<QrImage, String> {
    let code = QrCode::new(data.as_bytes()).map_err(|e| e.to_string())?;
    let luma = code.render::<Luma<u8>>().min_dimensions(260, 260).build();
    let rgba_img = DynamicImage::ImageLuma8(luma).into_rgba8();
    let (width, height) = rgba_img.dimensions();

    let mut png_bytes = Vec::new();
    let mut cursor = Cursor::new(&mut png_bytes);
    DynamicImage::ImageRgba8(rgba_img.clone())
        .write_to(&mut cursor, ImageFormat::Png)
        .map_err(|e| e.to_string())?;

    Ok(QrImage {
        width,
        height,
        rgba: rgba_img.into_raw(),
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
        assert_eq!(img.rgba.len(), (img.width * img.height * 4) as usize);
        assert!(img.png_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
    }
}
