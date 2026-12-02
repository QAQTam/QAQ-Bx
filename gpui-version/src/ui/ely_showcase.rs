//! Ely 组件展厅：把 `ely-core`（rev 钉死）已发货组件按章全量点亮。
//!
//! 定位：
//! - 「吃设计」的验收面——每个组件在真实窗口/headless 渲染下可见、可点击；
//! - 渲染性能基准的目标页（tests/render_perf.rs 逐帧驱动这里的动画）；
//! - 后续把组件替换进真实页面之前的选型目录。
//!
//! 约束：本页**只读不写**业务状态；所有交互仅翻动自身演示字段。
//! 组件 id 一律 `showcase-*` 前缀，供 headless 点击测试定位。

use std::time::{Duration, Instant};

use gpui::{AnyElement, App, Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
use gpui_kit::TestSupportExt as _;
use gpui_kit::prelude::*;

use ely_core::buttons::{
    Button, ButtonVariant, CopyButton, FloatingActionButton, IconButton, SegmentedControl,
};
use ely_core::data_display::{
    Avatar, Badge, CountBadge, QrCode, Sparkline, Stars, Statistic, Timeline, TimelineItem, Tone,
    TrendIndicator,
};
use ely_core::feedback::{Countdown, EmptyState, ErrorView, InlineMessage, Timer};
use ely_core::forms::{Choice, ChoiceChips, Rating, Switch};
use ely_core::layout::{AspectRatio, Card, CardHeader, Collapsible, Masonry, SimpleGrid, Well};
use ely_core::lists::{GroupedList, List, ListItem};
use ely_core::motion::{
    AnimatePresence, Confetti, Flip, Marquee, ProgressBar, Skeleton, Spinner, SpinnerStyle,
};
use ely_core::navigation::{Breadcrumb, Crumb, LoadMore, NavItem, Pagination, Steps, Tabs};
use ely_core::primitives::{IconName, Severity};
use ely_core::theme::ControlSize;
use ely_core::typography::{
    AnimatedNumber, Blockquote, Code, DurationStyle, DurationText, FileSizeText, GradientText,
    Heading, Highlight, Kbd, KbdCombo, Link, NumberText, Overline, PercentText, PluralText,
    ShimmerText, Typewriter,
};

/// 组件展厅页。
pub struct ShowcasePage {
    /// 自动连播演示开关。
    switch_on: bool,
    /// 评分演示值。
    rating: u8,
}

impl ShowcasePage {
    pub fn new() -> Self {
        Self {
            switch_on: true,
            rating: 4,
        }
    }
}

impl Default for ShowcasePage {
    fn default() -> Self {
        Self::new()
    }
}

impl ShowcasePage {
    /// 演示开关当前值（headless 点击测试断言用）。
    pub fn switch_on(&self) -> bool {
        self.switch_on
    }
}

/// 章节标题：Overline + Heading 两级。
fn section_header(kicker: &'static str, title: &'static str) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(Overline::new(kicker))
        .child(Heading::new(2, title))
}

/// 一行演示（横向排布的一组组件）。
fn row(children: Vec<AnyElement>) -> impl IntoElement {
    let base = div().flex().flex_wrap().items_center().gap(px(10.));
    let mut base = base;
    for child in children {
        base = base.child(child);
    }
    base
}

impl Render for ShowcasePage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // ── 交互演示需要把状态翻回自身 ─────────────────────────────
        let switch_view = cx.entity();
        let rating_view = cx.entity();
        let compact_view = cx.entity();

        div()
            .id("showcase-page")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(28.))
            .pb(px(48.))
            // ── 1. 按钮 ───────────────────────────────────────────
            .child(section_header("buttons", "按钮"))
            .child(row(vec![
                Button::new("showcase-btn-secondary", "默认").into_any_element(),
                Button::new("showcase-btn-primary", "一键三连")
                    .primary()
                    .into_any_element(),
                Button::new("showcase-btn-outline", "追番")
                    .variant(ButtonVariant::Outline)
                    .into_any_element(),
                Button::new("showcase-btn-ghost", "稍后再看")
                    .variant(ButtonVariant::Ghost)
                    .into_any_element(),
                Button::new("showcase-btn-subtle", "分享")
                    .variant(ButtonVariant::Subtle)
                    .into_any_element(),
                Button::new("showcase-btn-success", "已投币")
                    .variant(ButtonVariant::Success)
                    .into_any_element(),
                Button::new("showcase-btn-danger", "删除稿件")
                    .variant(ButtonVariant::Danger)
                    .into_any_element(),
                Button::new("showcase-btn-sm", "小号")
                    .size(ControlSize::Sm)
                    .into_any_element(),
                IconButton::new("showcase-icon-heart", IconName::Heart).into_any_element(),
                CopyButton::new("showcase-copy", "BV1xx411c7mD").into_any_element(),
                FloatingActionButton::new("showcase-fab", IconName::Plus)
                    .label("投稿")
                    .into_any_element(),
            ]))
            .child(
                SegmentedControl::new("showcase-segmented", "list")
                    .segment("list", "列表", None)
                    .segment("grid", "网格", None)
                    .segment("compact", "紧凑", None)
                    .size(ControlSize::Md),
            )
            // ── 2. 表单 ───────────────────────────────────────────
            .child(section_header("forms", "表单控件"))
            .child(
                Well::new()
                    .p(px(16.))
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(
                        Switch::new("showcase-switch", self.switch_on)
                            .label("自动连播")
                            .on_change(move |on: bool, _, app: &mut App| {
                                switch_view.update(app, |page, cx| {
                                    page.switch_on = on;
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Rating::new("showcase-rating", self.rating)
                            .max(5)
                            .label("给这个视频打分")
                            .on_change(move |value: u8, _, app: &mut App| {
                                rating_view.update(app, |page, cx| {
                                    page.rating = value;
                                    cx.notify();
                                });
                            }),
                    )
                    // 紧凑开关 + 可观察热区：headless 点击测试以热区中心为落点，
                    // 精确命中开关本体。`test_support()` 在非测试构建里是恒等包装。
                    .child(
                        div()
                            .id("showcase-switch-zone")
                            .test_support()
                            .w(px(44.))
                            .h(px(24.))
                            .child(
                                Switch::new("showcase-switch-compact", self.switch_on).on_change(
                                    move |on: bool, _, app: &mut App| {
                                        compact_view.update(app, |page, cx| {
                                            page.switch_on = on;
                                            cx.notify();
                                        });
                                    },
                                ),
                            ),
                    )
                    .child("紧凑开关（点击测试热区）")
                    .child(ChoiceChips::new(
                        "showcase-chips",
                        [
                            Choice::new("1080", "1080P 高清"),
                            Choice::new("720", "720P 准高清"),
                            Choice::new("480", "480P 流畅"),
                        ],
                    )),
            )
            // ── 3. 反馈 ───────────────────────────────────────────
            .child(section_header("feedback", "反馈与状态"))
            .child(div().flex().flex_col().gap(px(10.)).child(row(vec![
                        InlineMessage::new(Severity::Info, "播放器命令未配置，正在使用默认 mpv")
                            .into_any_element(),
                        InlineMessage::new(Severity::Success, "已同步 3 条收藏夹")
                            .into_any_element(),
                        InlineMessage::new(Severity::Warning, "登录态即将过期")
                            .into_any_element(),
                        InlineMessage::new(Severity::Danger, "拉流地址获取失败")
                            .into_any_element(),
                    ])))
            .child(
                SimpleGrid::new("showcase-feedback-grid", px(300.), px(12.))
                    .child(EmptyState::new(
                        "showcase-empty",
                        IconName::Star,
                        "还没有收藏任何视频",
                    ))
                    .child(
                        ErrorView::new("showcase-error", IconName::RefreshCw, "加载失败")
                            .detail("网络超时，检查代理或稍后重试"),
                    ),
            )
            .child(row(vec![
                div()
                    .w(px(160.))
                    .child(Countdown::new(
                        "showcase-countdown",
                        Instant::now() + Duration::from_secs(5 * 3600),
                    ))
                    .into_any_element(),
                div()
                    .w(px(120.))
                    .child(Timer::new("showcase-timer", Instant::now()))
                    .into_any_element(),
            ]))
            // ── 4. 数据展示 ───────────────────────────────────────
            .child(section_header("data", "数据展示"))
            .child(row(vec![
                Avatar::new("showcase-avatar", "哔哩哔哩").into_any_element(),
                Badge::new("大会员").tone(Tone::Accent).into_any_element(),
                Badge::new("独家").tone(Tone::Info).into_any_element(),
                Badge::new("4K").tone(Tone::Success).into_any_element(),
                Badge::new("已下架").tone(Tone::Danger).into_any_element(),
                CountBadge::new("showcase-count", 999)
                    .max(99)
                    .over(IconButton::new("showcase-bell", IconName::Bell))
                    .into_any_element(),
                Stars::new(4.5).into_any_element(),
            ]))
            .child(
                SimpleGrid::new("showcase-stat-grid", px(220.), px(12.))
                    .child(
                        Statistic::new("showcase-stat-play", "累计播放", 123_456_789.)
                            .suffix("次")
                            .trend(TrendIndicator::new(12.5)),
                    )
                    .child(
                        Statistic::new("showcase-stat-fans", "粉丝", 987_654.)
                            .suffix("人")
                            .trend(TrendIndicator::new(-3.2)),
                    )
                    .child(
                        div().child(
                            Sparkline::new([3., 5., 4., 8., 7., 9., 6., 10., 12., 9.]).area(),
                        ),
                    ),
            )
            .child(
                div().w(px(420.)).child(
                    Timeline::new()
                        .item(TimelineItem::new("投稿成功").child("每天一投，风雨无阻"))
                        .item(TimelineItem::new("审核通过"))
                        .item(TimelineItem::new("开始推流")),
                ),
            )
            .child(
                div()
                    .w(px(160.))
                    .child(match QrCode::new("https://b23.tv/qaq-bx") {
                        Ok(qr) => qr.into_any_element(),
                        Err(_) => div().child("二维码生成失败").into_any_element(),
                    }),
            )
            // ── 5. 排版 ───────────────────────────────────────────
            .child(section_header("typography", "文字排版"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(row(vec![
                        Heading::new(1, "一级标题：黄金风暴").into_any_element(),
                        Heading::new(3, "三级标题：分区索引").into_any_element(),
                    ]))
                    .child(row(vec![
                        Overline::new("本周必看").into_any_element(),
                        Code::new("let bv = \"BV1xx411c7mD\";").into_any_element(),
                        Kbd::new("ctrl+k").into_any_element(),
                        KbdCombo::new("ctrl+shift+p").into_any_element(),
                    ]))
                    .child(Blockquote::new().child("弹幕礼仪：空境不刷屏，高潮不剧透。"))
                    .child(row(vec![
                        GradientText::new("渐变文字：热榜第一").into_any_element(),
                        ShimmerText::new("showcase-shimmer", "骨架加载中的标题占位")
                            .into_any_element(),
                        Typewriter::new("showcase-typewriter", "打字机效果的公告文案")
                            .into_any_element(),
                    ]))
                    .child(row(vec![
                        AnimatedNumber::new("showcase-anum", 12_345.).into_any_element(),
                        NumberText::new(987_654.321).into_any_element(),
                        PercentText::new(0.856).into_any_element(),
                        FileSizeText::new(1536).into_any_element(),
                        DurationText::new(3725, DurationStyle::Clock).into_any_element(),
                        PluralText::new(3, "file", "files").into_any_element(),
                        // 字节区间必须落在字符边界上（汉字 3 字节/字）：6..12 = "越多"
                        Highlight::new("弹幕越多越热闹", vec![6..12]).into_any_element(),
                    ]))
                    .child(Link::new("showcase-link", "打开 B 站原视频", |_, _, _| {})),
            )
            // ── 6. 列表 ───────────────────────────────────────────
            .child(section_header("lists", "列表"))
            .child(
                div().w(px(480.)).flex().flex_col().gap(px(12.)).child(
                    List::new()
                        .divided()
                        .child(
                            ListItem::new("showcase-li-1", "【4K】逆向工程一个弹幕系统")
                                .description("音量 128% · 弹幕 4.2 万")
                                .trailing(Badge::new("已看").tone(Tone::Neutral)),
                        )
                        .child(
                            ListItem::new("showcase-li-2", "从零实现 DASH 拉流")
                                .description("时长 1:02:33")
                                .trailing(Stars::new(5.0)),
                        ),
                ),
            )
            .child(
                div().w(px(480.)).child(
                    GroupedList::new("showcase-grouped")
                        .group(
                            "今日",
                            [ListItem::new("showcase-gl-1", "早间新闻速览").into_any_element()],
                        )
                        .group(
                            "本周",
                            [
                                ListItem::new("showcase-gl-2", "周更番剧第 8 话")
                                    .into_any_element(),
                                ListItem::new("showcase-gl-3", "科技区年度盘点").into_any_element(),
                            ],
                        ),
                ),
            )
            // ── 7. 布局 ───────────────────────────────────────────
            .child(section_header("layout", "布局容器"))
            .child(
                SimpleGrid::new("showcase-layout-grid", px(280.), px(12.))
                    .child(
                        Card::new()
                            .child(CardHeader::new("播放队列"))
                            .child("当前：逆向工程一个弹幕系统 · 剩余 3 个"),
                    )
                    .child(
                        Collapsible::new("showcase-collapse", true)
                            .child("折叠面板的正文：分 P 列表、字幕轨、播放设置都收在这里。"),
                    ),
            )
            .child(
                Masonry::new("showcase-masonry", 2, px(12.))
                    .child(
                        Card::new().child(CardHeader::new("16:9 封面")).child(
                            AspectRatio::new(16.0 / 9.0)
                                .w_full()
                                .bg(crate::theme::pink().opacity(0.12))
                                .rounded(px(8.)),
                        ),
                    )
                    .child(
                        Card::new()
                            .child(CardHeader::new("竖排简介"))
                            .child("瀑布流演示卡片，高度不等也能对齐。"),
                    ),
            )
            // ── 8. 动效 ───────────────────────────────────────────
            .child(section_header("motion", "动画动效"))
            .child(row(vec![
                div()
                    .w(px(120.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .h(px(40.))
                            .child(Spinner::new("showcase-spin-ring")),
                    )
                    .into_any_element(),
                div()
                    .w(px(120.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .h(px(40.))
                            .child(Spinner::new("showcase-spin-dots").style(SpinnerStyle::Dots)),
                    )
                    .into_any_element(),
                div()
                    .w(px(120.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .h(px(40.))
                            .child(Spinner::new("showcase-spin-bars").style(SpinnerStyle::Bars)),
                    )
                    .into_any_element(),
                div()
                    .w(px(120.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .h(px(40.))
                            .child(Spinner::new("showcase-spin-pulse").style(SpinnerStyle::Pulse)),
                    )
                    .into_any_element(),
                div()
                    .w(px(120.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .h(px(40.))
                            .child(Spinner::new("showcase-spin-orbit").style(SpinnerStyle::Orbit)),
                    )
                    .into_any_element(),
                div()
                    .w(px(120.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .h(px(40.))
                            .child(Spinner::new("showcase-spin-wave").style(SpinnerStyle::Wave)),
                    )
                    .into_any_element(),
            ]))
            .child(
                div()
                    .w(px(320.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(ProgressBar::new("showcase-progress", 0.42).buffer(0.7)),
            )
            .child(
                div()
                    .w(px(320.))
                    .child(ProgressBar::indeterminate("showcase-progress-indet")),
            )
            .child(row(vec![
                Skeleton::new("showcase-skeleton-1")
                    .w(px(180.))
                    .h(px(12.))
                    .into_any_element(),
                Skeleton::new("showcase-skeleton-2")
                    .w(px(120.))
                    .h(px(12.))
                    .into_any_element(),
            ]))
            .child(
                Marquee::new("showcase-marquee", || {
                    div().child("公告：今晚 20:00 直播间有抽奖 · 记得点关注 · ")
                })
                .w(px(360.)),
            )
            .child(
                Flip::new("showcase-flip")
                    .row("a", div().child("倒序前 · 第 1 行"))
                    .row("b", div().child("倒序前 · 第 2 行"))
                    .row("c", div().child("倒序前 · 第 3 行")),
            )
            .child(
                AnimatePresence::new("showcase-presence")
                    .row("keep", true, div().child("我一直在"))
                    .row("gone", false, div().child("我退场了")),
            )
            .child(
                div()
                    .h(px(120.))
                    .child(Confetti::new("showcase-confetti", 3)),
            )
            // ── 9. 导航 ───────────────────────────────────────────
            .child(section_header("navigation", "导航"))
            .child(
                Tabs::new(
                    "showcase-tabs",
                    [
                        Choice::new("intro", "简介"),
                        Choice::new("comments", "评论"),
                        Choice::new("related", "相关推荐"),
                    ],
                    "intro",
                )
                .panel(div().child("当前 Tab 的面板内容。")),
            )
            .child(Breadcrumb::new(
                "showcase-breadcrumb",
                [
                    Crumb::new("home", "首页"),
                    Crumb::new("tech", "科技区"),
                    Crumb::new("video", "逆向工程一个弹幕系统"),
                ],
            ))
            .child(Pagination::new("showcase-pagination", 3, 12))
            .child(LoadMore::new("showcase-loadmore", false))
            .child(row(vec![
                NavItem::new("showcase-nav-1", IconName::Heart, "我的收藏").into_any_element(),
                NavItem::new("showcase-nav-2", IconName::Bell, "消息通知").into_any_element(),
            ]))
            .child(Steps::new(
                "showcase-steps",
                [
                    Choice::new("scan", "扫码"),
                    Choice::new("confirm", "确认"),
                    Choice::new("done", "完成"),
                ],
                1,
            ))
            // ── 10. 落地示例：B 站语感的组合 ─────────────────────
            .child(section_header("composed", "组合示例"))
            .child(
                div().w(px(420.)).child(
                    Card::new()
                        .child(CardHeader::new("直播卡片 · 组合示例"))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(8.))
                                .child(row(vec![
                                    Avatar::new("showcase-live-avatar", "QAQ 酱")
                                        .into_any_element(),
                                    Badge::new("直播中").tone(Tone::Danger).into_any_element(),
                                    Stars::new(4.8).into_any_element(),
                                ]))
                                .child(InlineMessage::new(
                                    Severity::Success,
                                    "推流正常 · 1080P60 · 码率 8 Mbps",
                                ))
                                .child(ProgressBar::new("showcase-live-progress", 0.86)),
                        ),
                ),
            )
            .child(
                Button::new("showcase-btn-link", "组件目录见 docs/Update-0.9.0.md")
                    .variant(ButtonVariant::Link)
                    .into_any_element(),
            )
    }
}
