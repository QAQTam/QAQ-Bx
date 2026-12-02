//! 搜索页：关键词 → 结果网格（分页），空关键词时给热词建议。

use std::sync::Arc;

use ely_core::primitives::IconName;
use gpui::{
    AnyElement, Context, Entity, IntoElement, ParentElement, Render, Styled, Subscription, Task,
    Window, div, px,
};
use gpui_kit::component::button::Button;
use gpui_kit::component::button::ButtonVariants;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;

use crate::async_rt::{bind, dispatch};
use crate::data::Services;
use crate::models::VideoItem;
use crate::state::covers::Covers;
use crate::state::settings::Settings;
use crate::theme;
use crate::ui::widgets;
use crate::ui::{GridMetrics, LoadStatus, OpenVideo};

/// 搜索页。
pub struct SearchPage {
    services: Arc<Services>,
    covers: Entity<Covers>,
    settings: Entity<Settings>,
    input: Entity<InputState>,
    items: Vec<VideoItem>,
    status: LoadStatus,
    page: u32,
    more_busy: bool,
    exhausted: bool,
    total: Option<u64>,
    query: String,
    /// 服务端下发的默认热词（作为输入框下方的提示）。
    hint_word: String,
    metrics: GridMetrics,
    task: Option<Task<()>>,
    background_task: Option<Task<()>>,
    _input_sub: Subscription,
}

impl SearchPage {
    pub fn new(
        services: Arc<Services>,
        covers: Entity<Covers>,
        settings: Entity<Settings>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("搜索视频、UP 主、番剧…"));
        let sub = cx.subscribe_in(
            &input,
            window,
            |this: &mut Self, _input, event: &InputEvent, _window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.submit(cx);
                }
            },
        );

        let mut this = Self {
            services,
            covers,
            settings,
            input,
            items: Vec::new(),
            status: LoadStatus::Idle,
            page: 1,
            more_busy: false,
            exhausted: false,
            total: None,
            query: String::new(),
            hint_word: String::new(),
            metrics: GridMetrics::compute(1200.),
            task: None,
            background_task: None,
            _input_sub: sub,
        };
        this.load_default_word(cx);
        this
    }

    /// 拉热词做提示（失败静默）。
    fn load_default_word(&mut self, cx: &mut Context<Self>) {
        let services = Arc::clone(&self.services);
        let job = dispatch(async move { services.search_default_word().await });
        self.background_task = Some(bind(cx, job, move |this, result, cx| {
            if let Ok(word) = result
                && !word.is_empty()
            {
                this.hint_word = word;
                cx.notify();
            }
        }));
    }

    /// 提交搜索（Enter 或点击搜索按钮）。
    pub fn submit(&mut self, cx: &mut Context<Self>) {
        let keyword = self.input.read(cx).value().trim().to_string();
        if keyword.is_empty() {
            return;
        }
        self.query = keyword;
        self.page = 1;
        self.items.clear();
        self.total = None;
        self.exhausted = false;
        self.status = LoadStatus::Loading;
        cx.notify();
        self.fetch(cx, 1);
    }

    fn fetch(&mut self, cx: &mut Context<Self>, page: u32) {
        let services = Arc::clone(&self.services);
        let keyword = self.query.clone();
        let ps = self.settings.read(cx).page_size();
        let job = dispatch(async move { services.search(&keyword, page, ps).await });
        self.task = Some(bind(cx, job, move |this, result, cx| {
            match result {
                Ok((items, total)) => {
                    this.total = total;
                    if items.is_empty() {
                        this.exhausted = true;
                    } else {
                        this.page = page;
                        let seen: std::collections::HashSet<String> =
                            this.items.iter().map(|i| i.bvid.clone()).collect();
                        this.items
                            .extend(items.into_iter().filter(|i| !seen.contains(&i.bvid)));
                    }
                    this.status = LoadStatus::Ready;
                }
                Err(e) => this.status = LoadStatus::Failed(format!("{e:#}")),
            }
            this.more_busy = false;
            cx.notify();
        }));
    }

    fn load_more(&mut self, cx: &mut Context<Self>) {
        if self.more_busy || self.exhausted || self.status.is_loading() || self.query.is_empty() {
            return;
        }
        self.more_busy = true;
        cx.notify();
        self.fetch(cx, self.page + 1);
    }

    fn open_video(&mut self, item: VideoItem, cx: &mut Context<Self>) {
        cx.emit(OpenVideo(item));
    }

    fn metrics_for(&self, window: &Window) -> GridMetrics {
        let available =
            f32::from(window.viewport_size().width) - f32::from(crate::brand::RAIL_WIDTH) - 60.;
        GridMetrics::compute(available.max(320.))
    }

    fn header(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = theme::muted(cx);
        let summary = match (&self.status, self.total) {
            (LoadStatus::Ready, Some(total)) => {
                format!("共 {} 条结果", crate::brand::count_text(total))
            }
            (LoadStatus::Ready, None) if !self.query.is_empty() => {
                format!("「{}」的相关结果", self.query)
            }
            _ if !self.hint_word.is_empty() => format!("大家都在搜：{}", self.hint_word),
            _ => String::new(),
        };

        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex_1()
                            .child(Input::new(&self.input).id("search-input")),
                    )
                    .child(
                        Button::new("search-go")
                            .label("搜索")
                            .primary()
                            .on_click(cx.listener(|this, _, _, cx| this.submit(cx))),
                    ),
            )
            .when(!summary.is_empty(), |this| {
                this.child(
                    div()
                        .text_size(theme::CAPTION)
                        .text_color(muted)
                        .child(summary),
                )
            })
            .into_any_element()
    }
}

impl Render for SearchPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let metrics = self.metrics_for(window);
        self.metrics = metrics;

        let body: AnyElement =
            if !self.query.is_empty() && self.status.is_loading() && self.items.is_empty() {
                div()
                    .flex()
                    .gap(px(16.))
                    .children(
                        (0..metrics.columns)
                            .map(|ix| widgets::skeleton_card(ix, px(metrics.card_width)))
                            .collect::<Vec<_>>(),
                    )
                    .into_any_element()
            } else if let Some(error) = self.status.error() {
                widgets::error_note(cx, format!("搜索失败：{error}"))
            } else if self.items.is_empty() && self.query.is_empty() {
                widgets::empty_state_in(
                    cx,
                    IconName::Search,
                    "搜点什么吧",
                    "支持视频、UP 主与番剧关键词",
                )
            } else if self.items.is_empty() {
                widgets::empty_state_in(cx, IconName::SearchX, "没有结果", "换个关键词试试")
            } else {
                let covers = self.covers.clone();
                widgets::video_grid(&self.items, &covers, metrics, cx, |page, item, cx| {
                    page.open_video(item, cx)
                })
            };

        let footer: AnyElement = if self.items.is_empty() || self.exhausted {
            div().into_any_element()
        } else if self.more_busy {
            div()
                .py(px(18.))
                .flex()
                .justify_center()
                .child(
                    div()
                        .text_size(theme::BODY)
                        .text_color(theme::muted(cx))
                        .child("加载中…"),
                )
                .into_any_element()
        } else {
            div()
                .py(px(18.))
                .flex()
                .justify_center()
                .child(
                    Button::new("search-more")
                        .label("加载更多")
                        .on_click(cx.listener(|this, _, _, cx| this.load_more(cx))),
                )
                .into_any_element()
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(self.header(cx))
            .child(
                div()
                    .id("search-scroll")
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(16.))
                    .child(body)
                    .child(footer),
            )
    }
}

impl gpui::EventEmitter<OpenVideo> for SearchPage {}
