//! 素材源（素材 = 图标 + 应用自有 SVG）。
//!
//! `gpui-kit-assets::AllAssets` 内置 1830 个 Lucide 图标；本模块在其之上叠加
//! 应用自有的 `icons/app-logo.svg`，其余路径原样透传，从而「一套 AssetSource
//! 同时供 `IconName` 与 `img()` 使用」。

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};
use gpui_kit::assets::AllAssets;

/// 应用 logo 资源路径（`svg()` / `img()` 均可用）。
pub const APP_LOGO: &str = "icons/app-logo.svg";

const APP_LOGO_BYTES: &[u8] = include_bytes!("../assets/app-logo.svg");

/// 应用素材源：kit 全量图标 + 应用自有 logo。
#[derive(Clone, Copy, Debug, Default)]
pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == APP_LOGO {
            return Ok(Some(Cow::Borrowed(APP_LOGO_BYTES)));
        }
        AllAssets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = AllAssets.list(path)?;
        if APP_LOGO.starts_with(path) {
            paths.push(APP_LOGO.into());
        }
        Ok(paths)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_app_logo_from_memory() {
        let bytes = AppAssets.load(APP_LOGO).expect("load").expect("present");
        assert!(bytes.starts_with(b"<?xml"));
        assert!(bytes.windows(5).any(|w| w == b"<svg "));
    }

    #[test]
    fn delegates_kit_icons() {
        // 来自 lucide 的通用图标，默认素材包里一定有。
        let path = "icons/search.svg";
        let bytes = AppAssets.load(path).expect("load").expect("present");
        assert!(!bytes.is_empty());
    }

    #[test]
    fn unknown_asset_is_none() {
        assert!(
            AppAssets
                .load("icons/definitely-not-a-real-icon.svg")
                .is_err()
        );
    }
}
