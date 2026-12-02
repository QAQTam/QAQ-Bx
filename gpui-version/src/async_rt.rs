//! 网络与 GPUI 的桥。
//!
//! 设计约束：`reqwest`（hyper/tokio）需要 tokio reactor，而 GPUI 有自己的前台
//! executor。两者不相容，所以这里做两件事：
//!
//! 1. **一个进程级 tokio 运行时**（2 个工作线程，够 4c8T 用；不建多套运行时，
//!    避免每个页面各拉一堆线程）。
//! 2. **结果回前台**：tokio 侧只做 I/O，把结果塞进 `oneshot`；GPUI 侧的
//!    `Task` 等这个 channel，再在实体上下文里应用结果。
//!
//! 这样所有 UI 代码都不必感知 tokio，数据层也不必感知 GPUI。

use std::future::Future;
use std::sync::OnceLock;

use futures::channel::oneshot;
use gpui_kit::{Context, Task};

/// 进程级 tokio 运行时。
fn runtime() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("qaq-bx-net")
            .enable_all()
            .build()
            .expect("无法创建 tokio 运行时")
    })
}

/// 把 future 丢到 tokio 运行时，返回一个可在 GPUI executor 上 await 的接收端。
///
/// 接收端被丢弃（页面提前销毁）时任务照常跑完，只是结果没人收——避免取消
/// 掉已经开始的下游请求，让 reqwest 连接池复用更充分。
pub fn dispatch<T>(fut: impl Future<Output = T> + Send + 'static) -> oneshot::Receiver<T>
where
    T: Send + 'static,
{
    let (tx, rx) = oneshot::channel();
    runtime().spawn(async move {
        let _ = tx.send(fut.await);
    });
    rx
}

/// 在实体上绑定一次后台任务：`apply` 在 GPUI 前台线程、实体上下文里执行。
///
/// 返回的 `Task` 必须由调用方持有（丢弃即取消等待）——惯例是存进页面的
/// `_task` 字段，写新任务时自动取消旧的，天然实现「只认最后一次请求」。
pub fn bind<T, V, F>(cx: &mut Context<V>, job: oneshot::Receiver<T>, mut apply: F) -> Task<()>
where
    V: 'static,
    T: 'static,
    F: FnMut(&mut V, T, &mut Context<V>) + 'static,
{
    cx.spawn(async move |this, cx| {
        // 发送端被取消（运行时已关停）时静默退出。
        let Ok(value) = job.await else {
            return;
        };
        let _ = this.update(cx, |this, cx| {
            apply(this, value, cx);
            cx.notify();
        });
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 运行时必须可重入取用（同一实例），否则每次 dispatch 都会新建线程池。
    #[test]
    fn runtime_is_a_singleton() {
        let a = runtime() as *const _;
        let b = runtime() as *const _;
        assert_eq!(a, b);
    }

    /// 后台任务真的在 tokio 上跑完并把结果送回。
    #[test]
    fn dispatch_delivers_result() {
        let rx = dispatch(async { 1u32 + 41 });
        let got = futures::executor::block_on(rx).expect("value");
        assert_eq!(got, 42);
    }
}
