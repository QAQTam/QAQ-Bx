//! UI 层。
//!
//! 依赖方向（单向，禁止回指）：
//! `ui/* → models / data / state / theme / brand`
//!
//! 页面之间互不引用；页面要「跳转」时只发事件（[`OpenVideo`]），由
//! [`shell::Shell`] 统一决定怎么呈现——新增页面不改旧页面。

pub mod detail;
pub mod ely_showcase;
pub mod home;
pub mod login;
pub mod notify;
pub mod search;
pub mod settings;
pub mod shell;
#[cfg(test)]
pub(crate) mod testing;
pub mod widgets;

use crate::models::VideoItem;

/// 请求打开某个视频（任意页面 → Shell）。
#[derive(Clone, Debug)]
pub struct OpenVideo(pub VideoItem);

/// 请求把焦点交给搜索框（顶栏 → 搜索页）。
#[derive(Clone, Copy, Debug)]
pub struct FocusSearch;

/// 页面加载态（三页共用；`Failed` 里带可展示的文案）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum LoadStatus {
    #[default]
    Idle,
    Loading,
    Ready,
    Failed(String),
}

impl LoadStatus {
    pub fn is_loading(&self) -> bool {
        matches!(self, Self::Loading)
    }

    pub fn error(&self) -> Option<&str> {
        match self {
            Self::Failed(message) => Some(message.as_str()),
            _ => None,
        }
    }
}

/// 布局常量：网格列宽计算（卡片最小宽度 + 间距）在 shell 与页面间共享。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridMetrics {
    pub columns: usize,
    pub card_width: f32,
}

impl GridMetrics {
    /// 按可用宽度算列数与卡片宽度（2..=6 列）。
    pub fn compute(available: f32) -> Self {
        let gap = f32::from(gpui::px(16.));
        let min = f32::from(crate::brand::CARD_MIN_WIDTH);
        let usable = (available - gap).max(min);
        let columns = ((usable + gap) / (min + gap)).floor() as usize;
        let columns = columns.clamp(2, 6);
        let card_width = ((usable - gap * (columns as f32 - 1.0)) / columns as f32).max(160.);
        Self {
            columns,
            card_width,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrow_window_keeps_two_columns() {
        let m = GridMetrics::compute(400.);
        assert_eq!(m.columns, 2);
        assert!(m.card_width >= 160.);
    }

    #[test]
    fn width_grows_column_count() {
        let small = GridMetrics::compute(900.);
        let large = GridMetrics::compute(1800.);
        assert!(large.columns >= small.columns);
        assert!(large.columns <= 6);
        // 卡片宽度必须能装满一行（误差允许一个像素）
        let total = m_total(large);
        assert!((total - (1800. - 16.)).abs() < 2.);
    }

    fn m_total(m: GridMetrics) -> f32 {
        m.card_width * m.columns as f32 + 16. * (m.columns as f32 - 1.)
    }
}
