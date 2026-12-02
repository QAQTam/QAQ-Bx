//! 首页：推荐 / 热门 / 排行。
//!
//! 三栏共用一套「分页 + 加载态」骨架，差异只在取数函数：
//! - 推荐走 `FeedSession`（跨页游标 + 去重），支持「换一换」；
//! - 热门走 `pn/ps` 翻页；
//! - 排行一次全量，不再翻页。

use std::sync::Arc;

use ely_core::buttons::Button as ElyButton;
use ely_core::navigation::LoadMore;
use ely_core::primitives::IconName;
use gpui::{
    AnyElement, Context, Entity, IntoElement, ParentElement, Render, SharedString, Styled, Task,
    Window, div, px,
};
use gpui_kit::prelude::*;
use qaq_bx_core::feed::FeedKind;

use crate::async_rt::{bind, dispatch};
use crate::data::Services;
use crate::models::VideoItem;
use crate::prefs::HomeTab;
use crate::state::covers::Covers;
use crate::state::settings::Settings;
use crate::theme;
use crate::ui::widgets;
use crate::ui::{GridMetrics, LoadStatus, OpenVideo};

/// 排行榜范围（全站）。
const RANKING_RID: u32 = 0;

/// 首页。
pub struct HomePage {
    services: Arc<Services>,
    covers: Entity<Covers>,
    settings: Entity<Settings>,
    tab: HomeTab,
    items: Vec<VideoItem>,
    status: LoadStatus,
    /// 热门已加载页数（从 1 起）。
    page: u32,
    more_busy: bool,
    exhausted: bool,
    metrics: GridMetrics,
    task: Option<Task<()>>,
}

impl HomePage {
    pub fn new(
        services: Arc<Services>,
        covers: Entity<Covers>,
        settings: Entity<Settings>,
        cx: &mut Context<Self>,
    ) -> Self {
        let tab = settings.read(cx).default_tab();
        Self {
            services,
            covers,
            settings,
            tab,
            items: Vec::new(),
            status: LoadStatus::Idle,
            page: 1,
            more_busy: false,
            exhausted: false,
            metrics: GridMetrics::compute(1200.),
            task: None,
        }
    }

    /// 首屏加载（进入应用或切栏时调用）。
    pub fn load_first(&mut self, cx: &mut Context<Self>) {
        self.items.clear();
        self.page = 1;
        self.exhausted = false;
        self.status = LoadStatus::Loading;
        cx.notify();

        let services = Arc::clone(&self.services);
        let tab = self.tab;
        let ps = self.settings.read(cx).page_size();
        let job = dispatch(async move {
            match tab {
                HomeTab::Recommend => services.recommend(FeedKind::First, ps as usize).await,
                HomeTab::Popular => services.popular(1, ps).await,
                HomeTab::Ranking => services.ranking(RANKING_RID).await,
            }
        });
        self.task = Some(bind(cx, job, move |this, result, cx| {
            match result {
                Ok(items) => {
                    this.exhausted = this.tab == HomeTab::Ranking || items.is_empty();
                    this.items = items;
                    this.status = LoadStatus::Ready;
                }
                Err(e) => this.status = LoadStatus::Failed(format!("{e:#}")),
            }
            this.more_busy = false;
            this.sync_tab_from_prefs(cx);
        }));
    }

    /// 追加一页。
    pub fn load_more(&mut self, cx: &mut Context<Self>) {
        if self.more_busy || self.exhausted || self.status.is_loading() {
            return;
        }
        self.more_busy = true;
        cx.notify();

        let services = Arc::clone(&self.services);
        let tab = self.tab;
        let ps = self.settings.read(cx).page_size();
        let next_page = self.page + 1;
        let job = dispatch(async move {
            match tab {
                HomeTab::Recommend => services.recommend(FeedKind::Next, ps as usize).await,
                HomeTab::Popular => services.popular(next_page, ps).await,
                HomeTab::Ranking => Ok(Vec::new()),
            }
        });
        self.task = Some(bind(cx, job, move |this, result, cx| {
            match result {
                Ok(items) => {
                    if items.is_empty() {
                        this.exhausted = true;
                    } else {
                        this.page = next_page;
                        // 跨页去重：同一 bvid 不重复入列。
                        let seen: std::collections::HashSet<String> =
                            this.items.iter().map(|i| i.bvid.clone()).collect();
                        this.items
                            .extend(items.into_iter().filter(|i| !seen.contains(&i.bvid)));
                    }
                }
                Err(e) => this.status = LoadStatus::Failed(format!("{e:#}")),
            }
            this.more_busy = false;
            cx.notify();
        }));
    }

    /// 换一换（仅推荐栏有意义）。
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.tab != HomeTab::Recommend {
            self.load_first(cx);
            return;
        }
        self.status = LoadStatus::Loading;
        self.exhausted = false;
        cx.notify();

        let services = Arc::clone(&self.services);
        let ps = self.settings.read(cx).page_size();
        let job = dispatch(async move { services.recommend(FeedKind::Refresh, ps as usize).await });
        self.task = Some(bind(cx, job, move |this, result, cx| {
            match result {
                Ok(items) => {
                    this.items = items;
                    this.status = LoadStatus::Ready;
                }
                Err(e) => this.status = LoadStatus::Failed(format!("{e:#}")),
            }
            cx.notify();
        }));
    }

    /// 切栏。
    pub fn set_tab(&mut self, tab: HomeTab, cx: &mut Context<Self>) {
        if self.tab == tab {
            return;
        }
        self.tab = tab;
        let tab_for_prefs = tab;
        self.settings.update(cx, |settings, cx| {
            settings.mutate(cx, |p| p.default_tab = tab_for_prefs)
        });
        self.load_first(cx);
    }

    /// 偏好里的默认栏变了时（设置页改过），回到该栏。
    fn sync_tab_from_prefs(&mut self, cx: &mut Context<Self>) {
        let want = self.settings.read(cx).default_tab();
        if want != self.tab {
            self.tab = want;
            self.load_first(cx);
        }
    }

    fn open_video(&mut self, item: VideoItem, cx: &mut Context<Self>) {
        cx.emit(OpenVideo(item));
    }

    fn metrics_for(&self, window: &Window) -> GridMetrics {
        let width = window.viewport_size().width;
        let available = f32::from(width) - f32::from(crate::brand::RAIL_WIDTH) - 48. - 12.;
        GridMetrics::compute(available.max(320.))
    }

    fn grid(&mut self, metrics: GridMetrics, cx: &mut Context<Self>) -> AnyElement {
        let covers = self.covers.clone();
        widgets::video_grid(&self.items, &covers, metrics, cx, |page, item, cx| {
            page.open_video(item, cx)
        })
    }

    fn skeleton_row(&self, metrics: GridMetrics) -> AnyElement {
        div()
            .flex()
            .gap(px(16.))
            .children(
                (0..metrics.columns)
                    .map(|ix| widgets::skeleton_card(ix, px(metrics.card_width)))
                    .collect::<Vec<_>>(),
            )
            .into_any_element()
    }

    fn tab_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let active = self.tab;
        let tabs = HomeTab::ALL
            .iter()
            .map(|tab| {
                let tab = *tab;
                let is_active = tab == active;
                let pink = theme::pink();
                div()
                    .id(SharedString::from(format!("home-tab-{}", tab.label())))
                    .px(px(14.))
                    .py(px(6.))
                    .rounded(px(999.))
                    .cursor_pointer()
                    .text_size(theme::BODY)
                    .when(is_active, |this| {
                        this.bg(pink).text_color(gpui::hsla(0., 0., 1., 1.))
                    })
                    .when(!is_active, |this| {
                        this.text_color(theme::muted(cx))
                            .hover(|this| this.bg(pink.opacity(0.12)))
                    })
                    .child(tab.label())
                    .on_click(cx.listener(move |this, _, _, cx| this.set_tab(tab, cx)))
                    .into_any_element()
            })
            .collect::<Vec<_>>();

        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(div().flex().items_center().gap(px(8.)).children(tabs))
            .into_any_element()
    }
}

impl Render for HomePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let metrics = self.metrics_for(window);
        self.metrics = metrics;

        let body: AnyElement = if let Some(error) = self.status.error() {
            widgets::error_note(cx, format!("加载失败：{error}"))
        } else if self.items.is_empty() && self.status.is_loading() {
            self.skeleton_row(metrics)
        } else if self.items.is_empty() {
            widgets::empty_state_in(
                cx,
                IconName::Monitor,
                "这里还没有内容",
                "试试「换一换」或其它分栏",
            )
        } else {
            self.grid(metrics, cx)
        };

        let footer: AnyElement = if self.items.is_empty() {
            div().into_any_element()
        } else if self.exhausted {
            div().into_any_element()
        } else {
            let page = cx.entity().downgrade();
            // Ely LoadMore 自带 loading 态，替代原来的「加载中…」文本。
            LoadMore::new("home-more", self.more_busy || self.status.is_loading())
                .on_load(move |_, cx| {
                    let _ = page.update(cx, |page, cx| page.load_more(cx));
                })
                .into_any_element()
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(widgets::section_title(self.tab.label()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(self.tab_bar(cx))
                            .child(self.refresh_button(cx)),
                    ),
            )
            .child(
                div()
                    .id("home-scroll")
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

impl gpui::EventEmitter<OpenVideo> for HomePage {}

impl HomePage {
    /// 「换一换」（Ely Button）：推荐栏换一批，其余分栏重新拉首屏。
    fn refresh_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let page = cx.entity().downgrade();
        ElyButton::new("home-refresh", "换一换")
            .icon(IconName::RefreshCw)
            .on_click(move |_, _, cx| {
                let _ = page.update(cx, |page, cx| page.refresh(cx));
            })
            .into_any_element()
    }
}
