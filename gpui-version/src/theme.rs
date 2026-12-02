//! 主题：把哔哩哔哩品牌色投影到 gpui-component 的设计令牌上。
//!
//! 只有这一处「品牌 → 令牌」的映射；页面里禁止出现裸色值（一律 `cx.theme()`）。

use gpui::{App, Hsla, Pixels, px};
use gpui_kit::component::{ActiveTheme, Theme, ThemeMode};

use crate::brand;
use crate::prefs::Palette;

/// 品牌粉（Hsla，渲染用）。
pub fn pink() -> Hsla {
    brand::pink().into()
}

/// 品牌粉深档。
pub fn pink_deep() -> Hsla {
    brand::pink_deep().into()
}

/// 品牌蓝。
pub fn blue() -> Hsla {
    brand::blue().into()
}

const WHITE: Hsla = Hsla {
    h: 0.,
    s: 0.,
    l: 1.,
    a: 1.,
};

/// 全局字号（与 `prefs` 无关，纯视觉基线）。
pub const BODY: Pixels = px(13.);
pub const TITLE: Pixels = px(15.);
pub const HERO: Pixels = px(19.);
pub const CAPTION: Pixels = px(11.);
/// 卡片封面宽高比（16:9）。
pub const COVER_ASPECT: f32 = 9. / 16.;

/// 切换配色并重新投影品牌令牌。
///
/// `Theme::change` 会把颜色重置回主题文件里的值，所以品牌覆盖必须放在它之后；
/// 每次换肤都走这条路径，保证「换肤不丢品牌色」。
pub fn apply(cx: &mut App, palette: Palette) {
    let mode = match palette {
        Palette::Light => ThemeMode::Light,
        Palette::Dark => ThemeMode::Dark,
    };
    Theme::change(mode, None, cx);

    // ── Ely 组件库主题同步（展厅页用；Ely 未初始化时跳过）────────
    // Ely 有独立的 Theme 全局，光暗、品牌色与字体都要跟着本仓口径走，否则
    // 展厅页会出现「壳是暗的、组件是亮的」的割裂。品牌色走 `set_palette`
    // 的 per-mode custom 注入（光/暗两套都装上，换肤或切模式都会 fade 到
    // 当前模式的 custom，品牌粉不在任何一路丢失）。必须在 gpui-kit 的
    // `Theme::global_mut` 借用开始之前完成（两边是不同的全局，借用不互斥）。
    if cx.has_global::<ely_core::theme::Theme>() {
        let ely_mode = match palette {
            Palette::Light => ely_core::theme::Mode::Light,
            Palette::Dark => ely_core::theme::Mode::Dark,
        };
        ely_core::theme::Theme::set_palette(
            ely_core::theme::Mode::Light,
            Some(ely_palette(Palette::Light)),
            cx,
        );
        ely_core::theme::Theme::set_palette(
            ely_core::theme::Mode::Dark,
            Some(ely_palette(Palette::Dark)),
            cx,
        );
        ely_core::theme::Theme::set_mode(ely_mode, cx);
        ely_core::theme::Theme::update(cx, |ely| {
            if let Some(font) = preferred_font() {
                ely.font_family = font.into();
            }
        });
    }

    let pink = pink();
    let pink_deep = pink_deep();

    let theme = Theme::global_mut(cx);
    theme.radius = px(10.);
    theme.radius_lg = px(16.);
    theme.window_radius = px(0.);
    theme.font_size = px(14.);
    theme.mono_font_size = px(13.);

    // 中文字体优先：`.SystemUIFont` 在部分桌面上解析成没有 CJK 的字族，逐个字形回落
    // 既慢又难看，所以启动时用 fontconfig 问一次「简体中文的 sans 是谁」，直接定名。
    if let Some(font) = preferred_font() {
        log::info!("UI 字体：{font}（可用 QAQ_BX_FONT 覆盖）");
        theme.font_family = font.into();
    }

    // ── 品牌令牌 ──────────────────────────────────────────────
    theme.accent = pink;
    theme.accent_foreground = WHITE;
    theme.primary = pink;
    theme.primary_hover = pink_deep;
    theme.primary_active = pink_deep;
    theme.primary_foreground = WHITE;
    theme.button_primary = pink;
    theme.button_primary_hover = pink_deep;
    theme.button_primary_active = pink_deep;
    theme.button_primary_foreground = WHITE;
    theme.sidebar_accent = pink;
    theme.sidebar_accent_foreground = WHITE;
    theme.sidebar_primary = pink;
    theme.sidebar_primary_foreground = WHITE;
    theme.switch = pink;
    theme.switch_thumb = WHITE;
    theme.slider_thumb = pink;
    theme.slider_bar = pink;
    theme.progress_bar = pink;
    theme.tab_active = pink;
    theme.tab_active_foreground = WHITE;
    theme.selection = pink.opacity(0.22);
    theme.drop_target = pink;
    theme.ring = pink;
    theme.link = blue();
    theme.link_hover = brand::blue().into();
    theme.chart_1 = pink;
    theme.chart_2 = blue();
    theme.chart_3 = brand::violet().into();

    // ── 面/线：卡片与侧栏的层次（暗色下提亮一档，避免糊成一片）────
    match palette {
        Palette::Light => {
            theme.background = ui_rgb(0xF6_F6F8);
            theme.sidebar = ui_rgb(0xFF_FFFF);
            theme.sidebar_border = ui_rgb(0xE6_E6EA);
            theme.title_bar = ui_rgb(0xFF_FFFF);
            theme.title_bar_border = ui_rgb(0xE6_E6EA);
            theme.popover = ui_rgb(0xFF_FFFF);
            theme.colors.list = ui_rgb(0xFF_FFFF);
            theme.list_hover = ui_rgb(0xF2_F2F5);
            theme.skeleton = ui_rgb(0xE8_E8EC);
            theme.border = ui_rgb(0xE1_E1E7);
        }
        Palette::Dark => {
            theme.background = ui_rgb(0x11_1113);
            theme.sidebar = ui_rgb(0x18_181B);
            theme.sidebar_border = ui_rgb(0x2A_2A30);
            theme.title_bar = ui_rgb(0x18_181B);
            theme.title_bar_border = ui_rgb(0x2A_2A30);
            theme.popover = ui_rgb(0x1C_1C20);
            theme.colors.list = ui_rgb(0x1C_1C20);
            theme.list_hover = ui_rgb(0x26_262C);
            theme.skeleton = ui_rgb(0x2A_2A30);
            theme.border = ui_rgb(0x30_3038);
        }
    }
}

fn ui_rgb(hex: u32) -> Hsla {
    gpui::rgb(hex).into()
}

/// 本仓品牌与面色 → Ely `Palette`（`Theme::set_palette` 的 custom 注入）。
///
/// 以 Ely 内置的对应模式为底，覆盖品牌语义（accent / focus / link /
/// selection / chart 前三色，与下方 gpui-kit 侧的投影一一对应）和本仓的面/
/// 线口径；fg 系列与 success/warning/danger/info 等中性语义保留 Ely 内置，
/// 不重新发明配色。
fn ely_palette(palette: Palette) -> ely_core::theme::Palette {
    use ely_core::theme::Palette as ElyPalette;

    let pink = pink();
    let mut p = match palette {
        Palette::Light => ElyPalette::light(false),
        Palette::Dark => ElyPalette::dark(false),
    };
    p.accent = pink;
    p.accent_hover = pink_deep();
    p.on_accent = WHITE;
    p.focus = pink;
    p.link = blue();
    p.selection = pink.opacity(0.22);
    p.chart[0] = pink;
    p.chart[1] = blue();
    p.chart[2] = brand::violet().into();
    match palette {
        Palette::Light => {
            p.bg = ui_rgb(0xF6_F6F8);
            p.surface = ui_rgb(0xFF_FFFF);
            p.overlay = ui_rgb(0xFF_FFFF);
            p.sunken = ui_rgb(0xE8_E8EC);
            p.hover = ui_rgb(0xF2_F2F5);
            p.border = ui_rgb(0xE1_E1E7);
        }
        Palette::Dark => {
            p.bg = ui_rgb(0x11_1113);
            p.surface = ui_rgb(0x1C_1C20);
            p.overlay = ui_rgb(0x1C_1C20);
            p.sunken = ui_rgb(0x2A_2A30);
            p.hover = ui_rgb(0x26_262C);
            p.border = ui_rgb(0x30_3038);
        }
    }
    p
}

/// 解析 UI 字体：`QAQ_BX_FONT` > `fc-match sans:lang=zh-cn` > 交给 gpui 默认回落。
///
/// `fc-match` 永远返回一个**已安装**的字族（找不到就退回默认字体），所以这里
/// 最坏情况只是拿到一个普通西文字体，不会把主题设成不存在的名字。
pub fn preferred_font() -> Option<String> {
    if let Ok(font) = std::env::var("QAQ_BX_FONT") {
        let font = font.trim();
        if !font.is_empty() {
            return Some(font.to_string());
        }
    }
    let output = std::process::Command::new("fc-match")
        .args(["-f", "%{family}", "sans:lang=zh-cn"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let raw = String::from_utf8(output.stdout).ok()?;
    // 可能返回逗号分隔的候选列表，取第一个。
    let family = raw.split(',').next()?.trim().to_string();
    if family.is_empty() || family.starts_with('.') {
        None
    } else {
        Some(family)
    }
}

/// 卡片底色（浅色=白卡；暗色=抬升一档的面）。
pub fn card_bg(cx: &App) -> Hsla {
    cx.theme().popover
}

/// 次要文字（UP 主名 / 计数）。
pub fn muted(cx: &App) -> Hsla {
    cx.theme().muted_foreground
}

/// 封面占位底色。
pub fn cover_bg(cx: &App) -> Hsla {
    let _ = cx;
    brand::cover_placeholder().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brand_pink_is_the_official_hex() {
        let rgba = brand::pink();
        // 0xFB7299 → 251,114,153
        assert_eq!(rgba.r, 0xFB as f32 / 255.);
        assert_eq!(rgba.g, 0x72 as f32 / 255.);
        assert_eq!(rgba.b, 0x99 as f32 / 255.);
    }

    #[test]
    fn cover_aspect_matches_16_by_9() {
        assert!((COVER_ASPECT - 0.5625).abs() < f32::EPSILON);
    }

    /// 品牌三色必须原样落到 Ely 的 accent 语义上（Badge::tone(Accent) 的色源）。
    #[test]
    fn ely_palette_keeps_the_brand_colors() {
        for mode in [Palette::Light, Palette::Dark] {
            let p = ely_palette(mode);
            assert_eq!(p.accent, pink(), "{mode:?} accent");
            assert_eq!(p.accent_hover, pink_deep(), "{mode:?} accent_hover");
            assert_eq!(p.on_accent, WHITE, "{mode:?} on_accent");
            assert_eq!(p.link, blue(), "{mode:?} link");
            assert_eq!(p.chart[0], pink(), "{mode:?} chart[0]");
            assert_eq!(p.chart[1], blue(), "{mode:?} chart[1]");
        }
    }

    /// Ely 的面/线必须跟本仓口径（apply 里 gpui-kit 侧的同一组值），组件页不割裂。
    #[test]
    fn ely_palette_follows_our_surfaces() {
        let light = ely_palette(Palette::Light);
        assert_eq!(light.bg, ui_rgb(0xF6_F6F8));
        assert_eq!(light.surface, ui_rgb(0xFF_FFFF));
        assert_eq!(light.border, ui_rgb(0xE1_E1E7));
        let dark = ely_palette(Palette::Dark);
        assert_eq!(dark.bg, ui_rgb(0x11_1113));
        assert_eq!(dark.surface, ui_rgb(0x1C_1C20));
        assert_eq!(dark.border, ui_rgb(0x30_3038));
    }

    /// `QAQ_BX_FONT` 一旦设置就必须原样采用（不被 fontconfig 结论覆盖）。
    #[test]
    fn env_font_wins() {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let prev = std::env::var_os("QAQ_BX_FONT");
        unsafe { std::env::set_var("QAQ_BX_FONT", "Test Sans") };
        assert_eq!(preferred_font().as_deref(), Some("Test Sans"));
        match prev {
            Some(v) => unsafe { std::env::set_var("QAQ_BX_FONT", v) },
            None => unsafe { std::env::remove_var("QAQ_BX_FONT") },
        }
    }
}
