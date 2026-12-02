//! 实网冒烟（默认 `#[ignore]`，CI 里按需跑：`cargo test --test net_smoke -- --ignored`）。
//!
//! 只跑**匿名可访问**的接口（热门列表 / 搜索），不涉及登录态，因此不需要任何
//! 令牌，也不会留下凭据（数据目录用临时目录）。

use qaq_bx_gpui::data::Services;

fn services() -> (tempfile::TempDir, std::sync::Arc<Services>) {
    let dir = tempfile::tempdir().expect("tempdir");
    let services = Services::new(dir.path()).expect("services");
    (dir, services)
}

fn block_on<F: std::future::Future>(fut: F) -> F::Output {
    // 复用应用自己的 tokio 运行时语义：这里直接起一个单线程运行时跑一次。
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime")
        .block_on(fut)
}

#[test]
#[ignore = "需要网络；用 --ignored 手动触发"]
fn popular_feed_reaches_bilibili() {
    let (_dir, services) = services();
    let items = block_on(services.popular(1, 12)).expect("热门列表");
    assert!(!items.is_empty(), "热门列表不该为空");
    let first = &items[0];
    assert!(
        first.bvid.starts_with("BV"),
        "bvid 形态不对：{}",
        first.bvid
    );
    assert!(!first.title.is_empty());
    assert!(first.cover.starts_with("https://"));
    assert!(first.duration_secs > 0);
}

#[test]
#[ignore = "需要网络；用 --ignored 手动触发"]
fn search_reaches_bilibili() {
    let (_dir, services) = services();
    let (items, total) = block_on(services.search("哔哩哔哩", 1, 10)).expect("搜索");
    assert!(!items.is_empty(), "搜索结果不该为空");
    assert!(total.unwrap_or(0) > 0);
}
