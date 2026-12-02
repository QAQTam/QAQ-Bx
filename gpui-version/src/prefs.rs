//! 应用偏好（与 UI 解耦：这里只说「要什么」，不说「怎么画」）。
//!
//! 落盘到 `<data>/prefs-gpui.json`，原子写（先写临时文件再 rename），异常退出
//! 不会留下半截 JSON。所有字段 `#[serde(default)]`，旧配置缺字段也能读。

use std::io::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// 配色方案（UI 层自行映射到 gpui-component 的 `ThemeMode`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Palette {
    #[default]
    Light,
    Dark,
}

impl Palette {
    pub fn toggled(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::Light,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Light => "浅色",
            Self::Dark => "深色",
        }
    }
}

/// 播放清晰度上限（B 站 qn 口径）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QualityCap {
    #[default]
    Q1080,
    Q720,
    Q480,
    Q360,
    /// 不设上限（有大会员时能拿 4K/杜比）。
    Best,
}

impl QualityCap {
    pub const fn qn(self) -> i64 {
        match self {
            Self::Q1080 => 80,
            Self::Q720 => 64,
            Self::Q480 => 32,
            Self::Q360 => 16,
            Self::Best => 127,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Q1080 => "1080P",
            Self::Q720 => "720P",
            Self::Q480 => "480P",
            Self::Q360 => "360P",
            Self::Best => "最高",
        }
    }

    pub const ALL: [Self; 5] = [Self::Q1080, Self::Q720, Self::Q480, Self::Q360, Self::Best];
}

/// 应用偏好。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub palette: Palette,
    pub quality: QualityCap,
    /// 点开视频后自动起播（调外部播放器）。
    pub autoplay: bool,
    /// 外部播放器命令行（`{url}` / `{audio}` / `{title}` 为占位符）。
    pub player_cmd: String,
    /// 首页每页卡片数。
    pub page_size: u32,
    /// 首页默认打开的分栏。
    pub default_tab: HomeTab,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            palette: Palette::Light,
            quality: QualityCap::Q1080,
            autoplay: false,
            player_cmd: default_player_cmd(),
            page_size: 24,
            default_tab: HomeTab::Recommend,
        }
    }
}

/// 默认外部播放器命令行：mpv 支持 `--audio-file` 播放 DASH 分离音轨。
pub fn default_player_cmd() -> String {
    "mpv --referrer=https://www.bilibili.com --force-media-title={title} --audio-file={audio} {url}"
        .to_string()
}

/// 首页分栏。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HomeTab {
    #[default]
    Recommend,
    Popular,
    Ranking,
}

impl HomeTab {
    pub const ALL: [Self; 3] = [Self::Recommend, Self::Popular, Self::Ranking];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Recommend => "推荐",
            Self::Popular => "热门",
            Self::Ranking => "排行",
        }
    }
}

/// 偏好仓库：负责读写，不含全局状态（由 UI 层持有并广播变更）。
#[derive(Clone, Debug)]
pub struct PrefsStore {
    path: PathBuf,
}

impl PrefsStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// 数据目录下的默认位置。
    pub fn in_data_dir() -> Self {
        Self::new(crate::paths::data_file("prefs-gpui.json"))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// 读偏好；文件缺失或损坏时回退默认值（坏文件不阻塞启动）。
    pub fn load(&self) -> Prefs {
        match std::fs::read(&self.path) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
            Err(_) => Prefs::default(),
        }
    }

    /// 原子保存：同目录临时文件 → rename。
    pub fn save(&self, prefs: &Prefs) -> std::io::Result<()> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = self.path.with_extension("json.tmp");
        {
            let mut file = std::fs::File::create(&tmp)?;
            let body = serde_json::to_vec_pretty(prefs).map_err(std::io::Error::other)?;
            file.write_all(&body)?;
            file.sync_all()?;
        }
        std::fs::rename(&tmp, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_disk() {
        let dir = tempfile::tempdir().unwrap();
        let store = PrefsStore::new(dir.path().join("prefs.json"));
        let mut prefs = Prefs::default();
        prefs.palette = Palette::Dark;
        prefs.quality = QualityCap::Q720;
        prefs.autoplay = true;
        prefs.page_size = 30;
        store.save(&prefs).unwrap();
        assert_eq!(store.load(), prefs);
    }

    #[test]
    fn missing_file_yields_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let store = PrefsStore::new(dir.path().join("nope.json"));
        assert_eq!(store.load(), Prefs::default());
    }

    #[test]
    fn corrupt_file_yields_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("prefs.json");
        std::fs::write(&path, b"{not json").unwrap();
        assert_eq!(PrefsStore::new(path).load(), Prefs::default());
    }

    #[test]
    fn old_config_without_new_fields_loads() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("prefs.json");
        std::fs::write(&path, br#"{"autoplay":true}"#).unwrap();
        let prefs = PrefsStore::new(path).load();
        assert!(prefs.autoplay);
        assert_eq!(prefs.page_size, 24);
        assert_eq!(prefs.palette, Palette::Light);
    }

    #[test]
    fn quality_caps_map_to_bili_qn() {
        assert_eq!(QualityCap::Q1080.qn(), 80);
        assert_eq!(QualityCap::Q720.qn(), 64);
        assert_eq!(QualityCap::Best.qn(), 127);
    }

    #[test]
    fn palette_toggles() {
        assert_eq!(Palette::Light.toggled(), Palette::Dark);
        assert_eq!(Palette::Dark.toggled(), Palette::Light);
    }
}
