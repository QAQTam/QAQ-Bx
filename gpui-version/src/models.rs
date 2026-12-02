//! 视图模型：契约层（`qaq-bx-core`）与 UI 之间的唯一翻译层。
//!
//! 只做纯函数映射与格式化，不含 I/O、不含 gpui 类型——因此可被单元测试直接
//! 覆盖，也让「上游字段变了」的爆炸半径止步于此。

use qaq_bx_core::feed::{ArchiveCard, FeedCard};
use qaq_bx_core::player::{ResolvedMedia, VideoMeta};
use qaq_bx_core::search::SearchVideo;

use crate::brand;

/// 卡片封面请求的缩略规格（B 站图片服务支持 `@宽w_高h` 后缀，省流量）。
const COVER_SPEC: &str = "@672w_378h_1c.webp";
/// 头像缩略规格。
const FACE_SPEC: &str = "@96w_96h_1c.webp";

/// 卡片/详情页统一的视频模型。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VideoItem {
    pub bvid: String,
    pub aid: u64,
    pub cid: u64,
    pub title: String,
    pub author: String,
    /// 已归一化的封面 URL（空串表示无封面）。
    pub cover: String,
    pub duration_secs: i64,
    pub play_count: u64,
    pub danmaku_count: u64,
    pub pubdate: i64,
    /// 推荐理由等角标（可选）。
    pub badge: Option<String>,
}

impl VideoItem {
    pub fn duration_text(&self) -> String {
        brand::duration_text(self.duration_secs)
    }

    pub fn play_text(&self) -> String {
        brand::count_text(self.play_count)
    }

    pub fn danmaku_text(&self) -> String {
        brand::count_text(self.danmaku_count)
    }

    pub fn date_text(&self) -> String {
        brand::date_text(self.pubdate)
    }

    /// 是否可解析播放（缺 bvid 的广告/直播卡由上游过滤）。
    pub fn is_playable(&self) -> bool {
        !self.bvid.is_empty()
    }

    /// 转成播放请求（避免 UI 层再拼装字段）。
    pub fn play_request(&self) -> PlayRequest {
        PlayRequest {
            bvid: self.bvid.clone(),
            aid: self.aid,
            cid: self.cid,
            title: self.title.clone(),
            duration_secs: self.duration_secs,
        }
    }
}

impl From<ArchiveCard> for VideoItem {
    fn from(card: ArchiveCard) -> Self {
        Self {
            bvid: card.bvid,
            aid: card.aid,
            cid: card.cid,
            title: card.title,
            author: card.owner.name,
            cover: normalize_cover(&card.pic),
            duration_secs: card.duration,
            play_count: card.stat.view.max(0) as u64,
            danmaku_count: card.stat.danmaku.max(0) as u64,
            pubdate: card.pubdate,
            badge: card.tname.filter(|t| !t.is_empty()),
        }
    }
}

impl From<FeedCard> for VideoItem {
    fn from(card: FeedCard) -> Self {
        let badge = rcmd_badge(&card);
        let stat = card.stat.unwrap_or_default();
        Self {
            bvid: card.bvid.unwrap_or_default(),
            aid: card.id,
            cid: card.cid.unwrap_or(0),
            title: card.title.unwrap_or_default(),
            author: card.owner.map(|o| o.name).unwrap_or_default(),
            cover: normalize_cover(card.pic.as_deref().unwrap_or_default()),
            duration_secs: card.duration.unwrap_or(0),
            play_count: stat.view.max(0) as u64,
            danmaku_count: stat.danmaku.max(0) as u64,
            pubdate: card.pubdate.unwrap_or(0),
            badge,
        }
    }
}

impl From<SearchVideo> for VideoItem {
    fn from(v: SearchVideo) -> Self {
        Self {
            bvid: v.bvid,
            aid: v.aid,
            cid: v.cid,
            title: v.title,
            author: v.author,
            cover: normalize_cover(v.pic_url.as_deref().unwrap_or_default()),
            duration_secs: v.duration_secs as i64,
            play_count: v.play_count,
            danmaku_count: v.danmaku_count,
            pubdate: v.pubdate,
            badge: None,
        }
    }
}

/// `FeedCard` 的推荐角标（上游只给 `reason_type`，取有意义的档位做文案）。
pub fn rcmd_badge(card: &FeedCard) -> Option<String> {
    let kind = card.rcmd_reason.as_ref()?.reason_type;
    let text = match kind {
        1 => "热门推荐",
        2 => "关注",
        3 => "稍后再看",
        4 => "已关注",
        5 => "近期投币",
        _ => return None,
    };
    Some(text.to_string())
}

/// 封面 URL 归一化：补协议、换 https、追加缩略规格。
///
/// 上游三种形态都出现过：`//i0.hdslb.com/...`、`http://i0.hdslb.com/...`、
/// 偶尔带 `@` 规格后缀（此时不重复追加）。
pub fn normalize_cover(raw: &str) -> String {
    let raw = raw.trim();
    if raw.is_empty() {
        return String::new();
    }
    let with_scheme = if let Some(rest) = raw.strip_prefix("//") {
        format!("https://{rest}")
    } else if let Some(rest) = raw.strip_prefix("http://") {
        format!("https://{rest}")
    } else {
        raw.to_string()
    };
    if with_scheme.contains('@') {
        with_scheme
    } else {
        format!("{with_scheme}{COVER_SPEC}")
    }
}

/// 头像 URL 归一化（同上，但用小尺寸规格）。
pub fn normalize_face(raw: &str) -> String {
    let raw = raw.trim();
    if raw.is_empty() {
        return String::new();
    }
    let with_scheme = if let Some(rest) = raw.strip_prefix("//") {
        format!("https://{rest}")
    } else if let Some(rest) = raw.strip_prefix("http://") {
        format!("https://{rest}")
    } else {
        raw.to_string()
    };
    if with_scheme.contains('@') {
        with_scheme
    } else {
        format!("{with_scheme}{FACE_SPEC}")
    }
}

/// 一次播放解析请求。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayRequest {
    pub bvid: String,
    pub aid: u64,
    pub cid: u64,
    pub title: String,
    pub duration_secs: i64,
}

/// 解析完成的可播放目标（DASH 视频/音频分轨）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlayTarget {
    pub video_url: String,
    pub audio_url: String,
    pub quality: String,
    pub codec: String,
    pub duration_secs: i64,
}

impl PlayTarget {
    /// 从契约层的解析结果取当前档位的直链。
    pub fn from_resolved(media: &ResolvedMedia) -> Self {
        Self {
            video_url: media.choice.video.base_url.clone(),
            audio_url: media.choice.audio.base_url.clone(),
            quality: qaq_bx_core::player::quality_label(media.choice.video.id),
            codec: media.choice.video.codecs.clone(),
            duration_secs: media.meta.duration.max(0),
        }
    }
}

/// 详情页模型。
#[derive(Clone, Debug, Default)]
pub struct VideoDetail {
    pub item: VideoItem,
    pub desc: String,
    pub pages: Vec<PartEntry>,
    pub extra: String,
}

impl VideoDetail {
    pub fn from_meta(meta: &VideoMeta, fallback: &VideoItem) -> Self {
        let mut item = fallback.clone();
        if !meta.title.is_empty() {
            item.title = meta.title.clone();
        }
        if let Some(owner) = &meta.owner {
            item.author = owner.name.clone();
        }
        if meta.aid > 0 {
            item.aid = meta.aid;
        }
        if meta.cid > 0 {
            item.cid = meta.cid;
        }
        if meta.duration > 0 {
            item.duration_secs = meta.duration;
        }
        if meta.pubdate > 0 {
            item.pubdate = meta.pubdate;
        }
        if let Some(stat) = &meta.stat {
            item.play_count = stat.view.max(0) as u64;
            item.danmaku_count = stat.danmaku.max(0) as u64;
        }
        Self {
            pages: meta
                .pages
                .iter()
                .map(|p| PartEntry {
                    cid: p.cid,
                    index: p.page,
                    title: p.part.clone(),
                })
                .collect(),
            extra: build_extra(meta),
            desc: meta.desc.clone().unwrap_or_default(),
            item,
        }
    }
}

fn build_extra(meta: &VideoMeta) -> String {
    let mut parts = Vec::new();
    if let Some(stat) = &meta.stat {
        if stat.like.unwrap_or(0) > 0 {
            parts.push(format!(
                "点赞 {}",
                brand::count_text(stat.like.unwrap_or(0) as u64)
            ));
        }
        if let Some(coin) = stat.coin.filter(|c| *c > 0) {
            parts.push(format!("投币 {}", brand::count_text(coin as u64)));
        }
        if let Some(fav) = stat.favorite.filter(|f| *f > 0) {
            parts.push(format!("收藏 {}", brand::count_text(fav as u64)));
        }
    }
    parts.join(" · ")
}

/// 分 P 条目。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartEntry {
    pub cid: u64,
    pub index: i64,
    pub title: String,
}

impl PartEntry {
    pub fn label(&self) -> String {
        if self.title.is_empty() {
            format!("P{}", self.index.max(1))
        } else {
            format!("P{} · {}", self.index.max(1), self.title)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qaq_bx_core::feed::{CardStat, Owner};

    fn archive() -> ArchiveCard {
        ArchiveCard {
            aid: 1,
            bvid: "BV1xx411c7mD".into(),
            cid: 2,
            title: "标题".into(),
            pic: "//i0.hdslb.com/bfs/archive/a.jpg".into(),
            duration: 65,
            pubdate: 1_700_000_000,
            owner: Owner {
                mid: 7,
                name: "UP".into(),
                face: None,
            },
            stat: CardStat {
                view: 12_345,
                danmaku: 678,
                ..Default::default()
            },
            desc: None,
            tname: Some("科技".into()),
            tid: None,
            score: None,
            videos: None,
        }
    }

    #[test]
    fn archive_card_maps_through() {
        let item = VideoItem::from(archive());
        assert_eq!(item.bvid, "BV1xx411c7mD");
        assert_eq!(item.cid, 2);
        assert_eq!(item.author, "UP");
        assert_eq!(item.play_text(), "1.2万");
        assert_eq!(item.duration_text(), "01:05");
        assert_eq!(item.date_text(), "2023-11-14");
        assert_eq!(item.badge.as_deref(), Some("科技"));
        assert!(item.is_playable());
    }

    #[test]
    fn feed_card_without_optional_fields_is_safe() {
        let card = FeedCard::default();
        let item = VideoItem::from(card);
        assert!(!item.is_playable());
        assert_eq!(item.play_text(), "0");
        assert_eq!(item.duration_text(), "00:00");
    }

    #[test]
    fn covers_are_normalized_once() {
        assert_eq!(
            normalize_cover("//i0.hdslb.com/a.jpg"),
            "https://i0.hdslb.com/a.jpg@672w_378h_1c.webp"
        );
        assert_eq!(
            normalize_cover("http://i0.hdslb.com/a.jpg"),
            "https://i0.hdslb.com/a.jpg@672w_378h_1c.webp"
        );
        // 已有规格后缀不重复追加
        let with_spec = "https://i0.hdslb.com/a.jpg@320w_180h_1c.webp";
        assert_eq!(normalize_cover(with_spec), with_spec);
        assert_eq!(normalize_cover(""), "");
    }

    #[test]
    fn part_label_falls_back_to_index() {
        let p = PartEntry {
            cid: 1,
            index: 3,
            title: String::new(),
        };
        assert_eq!(p.label(), "P3");
        let p = PartEntry {
            cid: 1,
            index: 1,
            title: "正片".into(),
        };
        assert_eq!(p.label(), "P1 · 正片");
    }
}
