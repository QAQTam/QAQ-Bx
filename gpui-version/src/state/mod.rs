//! 应用级状态（实体）。
//!
//! 状态与页面解耦：页面只持有 `Entity<Xxx>` 句柄，状态变化通过事件广播，
//! 页面各自 `cx.notify()`——避免「一个页面改了，另一个页面不知道」。

pub mod covers;
pub mod session;
pub mod settings;
