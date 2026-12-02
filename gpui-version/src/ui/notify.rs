//! 全局 Toast 总线：Shell 顶层挂一个 Ely [`ToastViewport`]，任何页面/动作
//! 通过 [`notify`] 发操作结果（成功/失败），替代静默成功与部分行内错误条。
//!
//! 总线是 gpui `Global`：页面不需要持有 Toaster 实体，测试环境未初始化时
//! 静默丢弃（无壳渲染不会 panic）。

use ely_core::feedback::{Toast, ToastViewport, Toaster};
use ely_core::primitives::Severity;
use gpui::{App, AppContext as _, Entity, Global, SharedString};

/// 窗口级 Toast 队列（Shell 渲染其 viewport）。
struct ToastBus(Entity<Toaster>);

impl Global for ToastBus {}

/// Shell 装配时调用一次：建 Toaster 实体并挂上全局总线。
pub fn init(cx: &mut App) {
    let toaster = cx.new(|_| Toaster::default());
    cx.set_global(ToastBus(toaster));
}

/// 发一条 Toast；总线未初始化时静默丢弃。
pub fn notify(cx: &mut App, title: impl Into<SharedString>, severity: Severity) {
    let Some(toaster) = bus(cx) else {
        return;
    };
    let toast = Toast::new(title).severity(severity);
    toaster.update(cx, |toaster, cx| {
        toaster.push(toast, cx);
    });
}

/// Shell 顶层渲染的 viewport；总线未初始化时返回 None。
pub fn viewport(cx: &App) -> Option<ToastViewport> {
    bus(cx).map(|toaster| ToastViewport::new("shell-toasts", &toaster))
}

fn bus(cx: &App) -> Option<Entity<Toaster>> {
    cx.try_global::<ToastBus>().map(|bus| bus.0.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    #[gpui::test]
    fn notify_without_bus_is_silent(cx: &mut TestAppContext) {
        cx.update(|cx| {
            // 未 init：不能 panic，也不该有副作用。
            notify(cx, "不该出现", Severity::Info);
            assert!(viewport(cx).is_none());
        });
    }

    #[gpui::test]
    fn notify_after_init_pushes_a_toast(cx: &mut TestAppContext) {
        cx.update(|cx| {
            init(cx);
            notify(cx, "已保存", Severity::Success);
            let toaster = bus(cx).expect("总线已装配");
            let shown = toaster.read(cx).shown();
            assert_eq!(shown.len(), 1);
            assert_eq!(shown[0].0, "已保存");
            assert_eq!(shown[0].1, Some(Severity::Success));
        });
    }
}
