//! 契约集成测试：用本仓真实抓包 fixture 走一遍「契约模型 → 视图模型」。
//!
//! 价值：上游接口字段变了（或 `qaq-bx-core` 换了序列化口径），这里立刻红，
//! 而不是等 UI 上出现空白卡片。

use qaq_bx_gpui::core::feed::{ArchiveCard, Envelope, FeedCard};
use qaq_bx_gpui::models::{VideoItem, normalize_cover};

fn fixture(name: &str) -> serde_json::Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../api/fixtures")
        .join(name);
    let bytes = std::fs::read(&path)
        .unwrap_or_else(|e| panic!("读取 fixture 失败 {}: {e}", path.display()));
    serde_json::from_slice(&bytes).expect("fixture 必须是合法 JSON")
}

/// fixture 外层是 `{ "json": { code, message, data } }`（导出脚本原样保留）。
fn envelope(name: &str) -> serde_json::Value {
    fixture(name)["json"].clone()
}

#[test]
fn popular_fixture_maps_into_playable_items() {
    let data = envelope("feed-popular.json");
    let env: Envelope<serde_json::Value> = serde_json::from_value(data).expect("envelope");
    assert_eq!(env.code, 0);
    let list = env.data.expect("data")["list"].clone();
    let cards: Vec<ArchiveCard> = serde_json::from_value(list).expect("archive cards");
    assert!(!cards.is_empty(), "热门 fixture 不该为空");

    for card in cards {
        let item = VideoItem::from(card);
        assert!(
            item.bvid.starts_with("BV"),
            "bvid 应以 BV 开头：{}",
            item.bvid
        );
        assert!(!item.title.is_empty());
        assert!(item.is_playable());
        assert!(
            item.cover.starts_with("https://"),
            "封面应被归一化：{}",
            item.cover
        );
        assert!(item.duration_secs >= 0);
    }
}

#[test]
fn rcmd_fixture_only_keeps_av_cards() {
    let data = envelope("feed-rcmd.json");
    let env: Envelope<serde_json::Value> = serde_json::from_value(data).expect("envelope");
    let items = env.data.expect("data")["item"].clone();
    let cards: Vec<FeedCard> = serde_json::from_value(items).expect("feed cards");
    assert!(!cards.is_empty());

    let av_cards: Vec<_> = cards.iter().filter(|c| c.is_av()).collect();
    assert!(!av_cards.is_empty(), "推荐流里应有 vv 卡");

    for card in av_cards {
        let item = VideoItem::from(card.clone());
        assert!(!item.bvid.is_empty());
        assert!(item.cover.starts_with("https://"));
    }
}

#[test]
fn related_fixture_is_archive_shaped() {
    let data = envelope("feed-related.json");
    let env: Envelope<serde_json::Value> = serde_json::from_value(data).expect("envelope");
    let cards: Vec<ArchiveCard> =
        serde_json::from_value(env.data.expect("data")).expect("related cards");
    assert!(!cards.is_empty());
    let items: Vec<VideoItem> = cards.into_iter().map(VideoItem::from).collect();
    assert!(items.iter().all(|i| i.cover.starts_with("https://")));
}

#[test]
fn cover_normalisation_is_idempotent() {
    let once = normalize_cover("//i0.hdslb.com/bfs/archive/x.jpg");
    let twice = normalize_cover(&once);
    assert_eq!(once, twice);
    assert!(once.starts_with("https://i0.hdslb.com/"));
}
