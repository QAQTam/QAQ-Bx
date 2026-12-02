//! 偏好实体的包装：把纯数据的 [`crate::prefs::Prefs`] 变成可观察的 UI 状态。

use gpui::{EventEmitter, prelude::*};

use crate::prefs::{HomeTab, Palette, Prefs, PrefsStore, QualityCap};

/// 偏好发生变化（Shell 订阅后重新投影主题）。
#[derive(Clone, Debug)]
pub struct PrefsChanged;

/// 应用偏好状态。
pub struct Settings {
    store: PrefsStore,
    prefs: Prefs,
}

impl Settings {
    pub fn new(store: PrefsStore) -> Self {
        let prefs = store.load();
        Self { store, prefs }
    }

    pub fn prefs(&self) -> &Prefs {
        &self.prefs
    }

    pub fn palette(&self) -> Palette {
        self.prefs.palette
    }

    pub fn quality(&self) -> QualityCap {
        self.prefs.quality
    }

    pub fn page_size(&self) -> u32 {
        self.prefs.page_size.clamp(6, 60)
    }

    pub fn default_tab(&self) -> HomeTab {
        self.prefs.default_tab
    }

    /// 改一项偏好：内存立即生效 → 落盘（失败只记日志）→ 广播。
    pub fn mutate(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Prefs)) {
        change(&mut self.prefs);
        if let Err(e) = self.store.save(&self.prefs) {
            log::warn!("偏好落盘失败: {e}");
        }
        cx.emit(PrefsChanged);
        cx.notify();
    }

    pub fn toggle_palette(&mut self, cx: &mut Context<Self>) {
        let next = self.prefs.palette.toggled();
        self.mutate(cx, |prefs| prefs.palette = next);
    }
}

impl EventEmitter<PrefsChanged> for Settings {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_when_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let settings = Settings::new(PrefsStore::new(dir.path().join("prefs.json")));
        assert_eq!(settings.palette(), Palette::Light);
        assert_eq!(settings.page_size(), 24);
        assert_eq!(settings.default_tab(), HomeTab::Recommend);
    }

    #[test]
    fn page_size_is_clamped() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("prefs.json");
        let mut prefs = Prefs::default();
        prefs.page_size = 5;
        PrefsStore::new(&path).save(&prefs).unwrap();
        let settings = Settings::new(PrefsStore::new(path));
        assert_eq!(settings.page_size(), 6);
    }
}
