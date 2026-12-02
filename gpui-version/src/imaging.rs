//! 图片字节识别（与 UI 无关的纯逻辑，供下载层与 UI 层共用）。

use gpui::ImageFormat;

/// 按文件头识别图片格式。
///
/// 不引 `image` crate 做猜测：gpui 渲染时自己解码，这里只需要给出**容器类型**。
/// B 站图床实际只下发 png / jpeg / webp，扫码二维码是 png。
pub fn sniff_format(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some(ImageFormat::Png)
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        Some(ImageFormat::Jpeg)
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(ImageFormat::Webp)
    } else if bytes.starts_with(b"GIF8") {
        Some(ImageFormat::Gif)
    } else if bytes.starts_with(b"BM") {
        Some(ImageFormat::Bmp)
    } else if bytes.windows(4).any(|w| w == b"<svg") {
        Some(ImageFormat::Svg)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_png() {
        assert_eq!(
            sniff_format(&[0x89, b'P', b'N', b'G', 0x0D]),
            Some(ImageFormat::Png)
        );
    }

    #[test]
    fn detects_jpeg() {
        assert_eq!(
            sniff_format(&[0xFF, 0xD8, 0xFF, 0xE0]),
            Some(ImageFormat::Jpeg)
        );
    }

    #[test]
    fn detects_webp() {
        let mut webp = b"RIFF".to_vec();
        webp.extend_from_slice(&[0, 0, 0, 0]);
        webp.extend_from_slice(b"WEBP");
        assert_eq!(sniff_format(&webp), Some(ImageFormat::Webp));
    }

    #[test]
    fn detects_gif_bmp_svg() {
        assert_eq!(sniff_format(b"GIF89a"), Some(ImageFormat::Gif));
        assert_eq!(sniff_format(b"BM...."), Some(ImageFormat::Bmp));
        assert_eq!(
            sniff_format(b"<?xml version=\"1.0\"?><svg xmlns=\"...\"/>"),
            Some(ImageFormat::Svg)
        );
    }

    #[test]
    fn rejects_unknown_payloads() {
        assert_eq!(sniff_format(b""), None);
        assert_eq!(sniff_format(b"{\"code\":0}"), None);
    }
}
