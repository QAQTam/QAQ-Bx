//! QAQ-Bx（GPUI 版）：Linux 桌面哔哩哔哩三方客户端。
//!
//! 分层（依赖只允许向下，禁止回指）：
//!
//! ```text
//! ui/           页面与视觉件（依赖 models / state / theme / brand）
//! state/        可观察状态实体（依赖 data / models / prefs）
//! data.rs       网络服务装配（依赖 qaq-bx-core 契约层）
//! models.rs     契约模型 → 视图模型（纯函数）
//! theme/brand   视觉常量与主题投影
//! async_rt      tokio ↔ GPUI 的桥
//! ```
//!
//! 所有 B 站接口口径来自本仓 `api/openapi/` 与 `qaq-bx-core`，与 Windows 版
//! 共用同一套契约，不在本 crate 里重新发明解析逻辑。

pub mod app;
pub mod assets;
pub mod async_rt;
pub mod brand;
pub mod data;
pub mod imaging;
pub mod models;
pub mod paths;
pub mod player;
pub mod prefs;
pub mod selfcheck;
pub mod state;
pub mod theme;
pub mod ui;

/// 重导出：便于集成测试直接使用契约类型。
pub use qaq_bx_core as core;

/// Ely 组件库（rev 钉死）与 gpui-kit 的共存冒烟：两边都构建在
/// gpui-pre =0.3.14 同一快照上，`ely_core::init` 的签名引用的
/// `gpui::App` 必须与本 crate extern prelude 里的 `gpui::App`
/// 是**同一类型**——版本一旦分裂这里编译失败。
#[cfg(test)]
mod ely_compat {
    #[test]
    fn ely_core_shares_our_gpui_snapshot() {
        let init: fn(&mut gpui::App) -> anyhow::Result<()> = ely_core::init;
        assert!(std::hint::black_box(init as usize) != 0);
    }
}
