//! 可复用视觉件：视频卡、封面、区块标题、骨架屏、空态、错误条。
//!
//! 这里只有「画」的逻辑：不取数据、不持状态（拿到的都是已算好的模型）。

use std::sync::Arc;

use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, Entity, FontWeight, Hsla, Image, ImageSource,
    IntoElement, ObjectFit, ParentElement, Pixels, RenderOnce, SharedString, Styled, StyledImage,
    Window, div, hsla, img, px,
};
use gpui_kit::component::{Icon, IconName as ComponentIcon};
use gpui_kit::prelude::*;

use ely_core::data_display::{Badge, Tone};
use ely_core::feedback::{EmptyState, InlineMessage};
use ely_core::motion::Skeleton;
use ely_core::primitives::{IconName, Severity};
use ely_core::typography::{DurationStyle, DurationText};

use crate::assets;
use crate::brand;
use crate::models::VideoItem;
use crate::state::covers::{Cover, Covers};
use crate::theme;

/// 半透明黑罩（封面角标底）。
fn scrim() -> Hsla {
    hsla(0., 0., 0., 0.62)
}

/// 封面占位（加载中 / 无图）：品牌 logo 水印。
fn cover_placeholder(cx: &mut App) -> AnyElement {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme::cover_bg(cx))
        .child(
            gpui::svg()
                .path(assets::APP_LOGO)
                .w(px(36.))
                .h(px(36.))
                .opacity(0.45),
        )
        .into_any_element()
}

/// 一张封面：命中渲染图片，未命中渲染占位。
pub fn cover_view(cover: &Cover, cx: &mut App) -> AnyElement {
    match cover {
        Cover::Ready(image) => img(ImageSource::Image(Arc::clone(image)))
            .w_full()
            .h_full()
            .object_fit(ObjectFit::Cover)
            .into_any_element(),
        _ => cover_placeholder(cx),
    }
}

/// 视频卡：16:9 封面 + 两行标题 + 元信息，尺寸由调用方给死（保证网格对齐）。
#[derive(IntoElement)]
pub struct VideoCard {
    item: VideoItem,
    cover: Cover,
    width: Pixels,
    on_open: Option<Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>>,
}

impl VideoCard {
    pub fn new(item: VideoItem, cover: Cover, width: Pixels) -> Self {
        Self {
            item,
            cover,
            width,
            on_open: None,
        }
    }

    pub fn on_open(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open = Some(Box::new(handler));
        self
    }

    /// 卡片总高（骨架屏与真实卡一致，避免加载完成时跳动）。
    pub fn height_for(width: Pixels) -> Pixels {
        let cover = width * theme::COVER_ASPECT;
        cover + px(8.) + px(40.) + px(18.)
    }
}

impl RenderOnce for VideoCard {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            item,
            cover,
            width,
            on_open,
        } = self;
        let cover_h = width * theme::COVER_ASPECT;
        let muted = theme::muted(cx);
        let id = ElementId::Name(SharedString::from(format!("card-{}", item.bvid)));
        let open_item = item.clone();

        div()
            .id(id)
            .w(width)
            .flex()
            .flex_col()
            .gap(px(8.))
            .cursor_pointer()
            .on_click(move |ev: &ClickEvent, window: &mut Window, cx: &mut App| {
                if let Some(handler) = &on_open {
                    handler(ev, window, cx);
                }
            })
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(cover_h)
                    .rounded(px(10.))
                    .overflow_hidden()
                    .child(cover_view(&cover, cx))
                    .child(
                        div()
                            .absolute()
                            .right(px(6.))
                            .bottom(px(6.))
                            .px(px(6.))
                            .py(px(1.))
                            .rounded(px(4.))
                            .bg(scrim())
                            .text_size(theme::CAPTION)
                            .text_color(hsla(0., 0., 1., 1.))
                            // Ely 排版件：Clock 语义与 B 站角标一致（1:02:33 / 23:45），
                            // tabular 数字 + 容器继承白色。
                            .child(DurationText::new(
                                item.duration_secs.max(0) as u64,
                                DurationStyle::Clock,
                            )),
                    ),
            )
            .child(
                div()
                    .h(px(40.))
                    .overflow_hidden()
                    .text_size(theme::TITLE)
                    .line_height(px(20.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(item.title.clone()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(theme::CAPTION)
                    .text_color(muted)
                    .when(!open_item.author.is_empty(), |this| {
                        this.child(open_item.author.clone())
                    })
                    .when(!open_item.author.is_empty(), |this| this.child("·"))
                    .child(format!("{} 播放", item.play_text())),
            )
    }
}

/// 响应式卡片网格：按 [`GridMetrics`] 切成定宽卡片行。
///
/// 泛型化是为了让首页与搜索页共用同一套「取封面 → 拼行 → 点击回调」逻辑，
/// 页面只需要提供「点开卡片后做什么」。
pub fn video_grid<T, F>(
    items: &[VideoItem],
    covers: &Entity<Covers>,
    metrics: crate::ui::GridMetrics,
    cx: &mut gpui::Context<T>,
    on_open: F,
) -> AnyElement
where
    T: 'static,
    F: Fn(&mut T, VideoItem, &mut gpui::Context<T>) + 'static,
{
    let states: Vec<Cover> = items
        .iter()
        .map(|item| covers.update(cx, |covers, cx| covers.get(&item.cover, cx)))
        .collect();
    let weak = cx.entity().downgrade();
    let handler = std::rc::Rc::new(on_open);
    let card_width = px(metrics.card_width);
    let columns = metrics.columns.max(1);

    let mut rows: Vec<AnyElement> = Vec::new();
    for (row_ix, chunk) in items.chunks(columns).enumerate() {
        let mut row: Vec<AnyElement> = Vec::with_capacity(chunk.len());
        for (col_ix, item) in chunk.iter().enumerate() {
            let cover = states[row_ix * columns + col_ix].clone();
            let item_for_click = item.clone();
            let weak = weak.clone();
            let handler = handler.clone();
            row.push(
                VideoCard::new(item.clone(), cover, card_width)
                    .on_open(move |_, _, app| {
                        if let Some(page) = weak.upgrade() {
                            let item = item_for_click.clone();
                            page.update(app, |page, cx| handler(page, item.clone(), cx));
                        }
                    })
                    .into_any_element(),
            );
        }
        rows.push(div().flex().gap(px(16.)).children(row).into_any_element());
    }
    div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .children(rows)
        .into_any_element()
}

/// 骨架卡（与真实卡同高，结构与 [`VideoCard::height_for`] 的三段一致；
/// 不用 Ely SkeletonCard——它的高度不可控，会破坏同高契约）。
pub fn skeleton_card(ix: usize, width: Pixels) -> AnyElement {
    let cover_h = width * theme::COVER_ASPECT;
    let id = |part: &str| SharedString::from(format!("skeleton-card-{ix}-{part}"));
    div()
        .w(width)
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            Skeleton::new(id("cover"))
                .w_full()
                .h(cover_h)
                .rounded(px(10.)),
        )
        .child(Skeleton::new(id("title")).w_full().h(px(16.)))
        .child(Skeleton::new(id("meta")).w(px(140.)).h(px(12.)))
        .into_any_element()
}

/// 区块标题（左侧品牌竖条 + 标题 + 可选尾部动作）。
pub fn section_title(title: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(div().w(px(3.)).h(px(16.)).rounded(px(2.)).bg(theme::pink()))
        .child(
            div()
                .text_size(theme::HERO)
                .font_weight(FontWeight::SEMIBOLD)
                .child(title.into()),
        )
}

/// 小标签：Ely Badge，Accent 咬到品牌粉（ely Palette 投影的色源）。
pub fn chip(label: impl Into<SharedString>) -> AnyElement {
    Badge::new(label).tone(Tone::Accent).into_any_element()
}

/// 空态（图标 + 标题 + 说明）。
///
/// 内部已换成 Ely [`EmptyState`]：图标盘、字号、间距走 Ely 主题令牌，
/// 光暗自适应。`cx` 保留以稳定调用面（Ely 件自取主题，不再需要本仓色值）。
pub fn empty_state_in(
    _cx: &App,
    icon: IconName,
    title: impl Into<SharedString>,
    hint: impl Into<SharedString>,
) -> AnyElement {
    EmptyState::new("empty-state", icon, title)
        .body(hint)
        .into_any_element()
}

/// 错误条。
///
/// 换成 Ely [`InlineMessage`]（Danger 档）：语义色、图标、内边距由
/// Ely 主题统一给出。
pub fn error_note(_cx: &App, message: impl Into<SharedString>) -> AnyElement {
    InlineMessage::new(Severity::Danger, message).into_any_element()
}

/// 导航栏按钮的图标（顶栏 / 侧栏共用）。
pub fn nav_icon(icon: ComponentIcon, active: bool, cx: &App) -> AnyElement {
    let color = if active {
        theme::pink()
    } else {
        theme::muted(cx)
    };
    Icon::new(icon)
        .w(px(22.))
        .h(px(22.))
        .text_color(color)
        .into_any_element()
}

/// 泛用 `Image` 便捷构造（登录二维码等内存字节）。
pub fn image_from_bytes(bytes: Vec<u8>) -> Option<Arc<Image>> {
    let format = crate::imaging::sniff_format(&bytes)?;
    Some(Arc::new(Image::from_bytes(format, bytes)))
}

/// 数字 + 单位的统计文本。
pub fn stat_text(n: u64) -> String {
    brand::count_text(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_height_is_cover_plus_text() {
        let h = VideoCard::height_for(px(320.));
        assert_eq!(h, px(320.) * theme::COVER_ASPECT + px(66.));
    }

    #[test]
    fn stat_text_uses_units() {
        assert_eq!(stat_text(1_200), "1200");
        assert_eq!(stat_text(88_000), "8.8万");
    }
}
