//! 无头测试辅助（仅 `cfg(test)` 编译）：开一个与生产一致的测试窗口。
//!
//! 三个模块（detail/settings/login）的渲染测试共用，别再复制第三份。

use gpui::{Entity, Render, Window};
use gpui_kit::{App as KitApp, Bounds, Point, Size, TestAppContext, WindowBounds, WindowOptions};

/// 开一个 1280×840 的 headless 测试窗口（与 tests/ui_smoke.rs 同套路）。
/// 内部先装 gpui_kit 与 Ely 的主题全局（坑：渲染目标里有 Ely 组件时，
/// 测试环境只 `Theme::init`，不要 `ely_core::init`——后者要资产源）。
pub(crate) fn test_window<V: Render>(
    cx: &mut TestAppContext,
    build: impl FnOnce(&mut Window, &mut KitApp) -> Entity<V>,
) -> (gpui_kit::WindowHandle<gpui_kit::base::Root>, Entity<V>) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        ely_core::theme::Theme::init(cx);
        let bounds = Bounds {
            origin: Point::default(),
            size: Size {
                width: gpui_kit::px(1280.),
                height: gpui_kit::px(840.),
            },
        };
        let (window, content) = gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            cx,
            build,
        )
        .expect("打开测试窗口");
        let handle = window.downcast::<gpui_kit::base::Root>().expect("Root");
        (handle, content)
    })
}
