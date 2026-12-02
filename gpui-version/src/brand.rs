//! 品牌常量：颜色 / 文案 / 尺寸的唯一来源。
//!
//! 全仓只允许在这里写死颜色值；其余模块一律引用本模块（改色只改一处）。

use gpui::{Pixels, Rgba, px, rgb};

/// 应用显示名（窗口标题、关于页）。
pub const APP_NAME: &str = "QAQ-Bx";
/// 桌面环境用的窗口应用标识（任务栏分组 / Wayland app_id）。
pub const APP_ID: &str = "qaq-bx";
/// 版本号：与 `Cargo.toml` 单一来源。
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// 哔哩哔哩主品牌粉。
pub fn pink() -> Rgba {
    rgb(0xFB72_99)
}

/// 品牌粉的深色档（按下 / 强调描边）。
pub fn pink_deep() -> Rgba {
    rgb(0xE4_577B)
}

/// 哔哩哔哩蓝（链接 / 次要强调）。
pub fn blue() -> Rgba {
    rgb(0x00AE_EC)
}

/// 品牌渐变的第二档（顶栏 / 选中态）。
pub fn violet() -> Rgba {
    rgb(0x9B_7BD8)
}

/// 卡片封面兜底底色（无图 / 加载中）。
pub fn cover_placeholder() -> Rgba {
    rgb(0x2A_2A2E)
}

/// 导航栏宽度。
pub const RAIL_WIDTH: Pixels = px(76.);
/// 卡片最小宽度（网格自适应列数用）。
pub const CARD_MIN_WIDTH: Pixels = px(232.);
/// 卡片间距。
pub const GRID_GAP: Pixels = px(16.);
/// 页内容最大宽度（超宽屏不散架）。
pub const CONTENT_MAX_WIDTH: Pixels = px(1440.);

/// 格式化时长（秒 → `mm:ss` / `h:mm:ss`）。
pub fn duration_text(secs: i64) -> String {
    let secs = secs.max(0);
    let (h, m, s) = (secs / 3600, (secs % 3600) / 60, secs % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// 中文口径的计数缩写（1.2万 / 3.4亿）。
pub fn count_text(n: u64) -> String {
    let n = n as f64;
    if n >= 1e8 {
        format!("{:.1}亿", n / 1e8)
    } else if n >= 1e4 {
        format!("{:.1}万", n / 1e4)
    } else {
        format!("{}", n as u64)
    }
}

/// unix 秒 → `YYYY-MM-DD`（不引第三方日期库；civil_from_days 为公开算法）。
pub fn date_text(unix_secs: i64) -> String {
    if unix_secs <= 0 {
        return String::new();
    }
    let days = unix_secs.div_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Howard Hinnant 的 `civil_from_days`。
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duration_formats_minutes_and_hours() {
        assert_eq!(duration_text(0), "00:00");
        assert_eq!(duration_text(75), "01:15");
        assert_eq!(duration_text(3_725), "1:02:05");
        assert_eq!(duration_text(-5), "00:00");
    }

    #[test]
    fn counts_use_chinese_units() {
        assert_eq!(count_text(0), "0");
        assert_eq!(count_text(9_999), "9999");
        assert_eq!(count_text(12_345), "1.2万");
        assert_eq!(count_text(345_000_000), "3.5亿");
    }

    #[test]
    fn dates_round_trip_known_epochs() {
        assert_eq!(date_text(0), "");
        // 2026-11-26T00:00:00Z
        assert_eq!(date_text(1_795_660_800), "2026-11-26");
        // 1700000000 = 2023-11-14T22:13:20Z
        assert_eq!(date_text(1_700_000_000), "2023-11-14");
    }
}
