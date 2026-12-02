//! 视频详情页：信息 + 播放（外部播放器）+ 评论 + 相关推荐。

use std::sync::Arc;

use ely_core::data_display::Avatar;
use ely_core::lists::{List, ListItem};
use ely_core::motion::Skeleton;
use ely_core::navigation::LoadMore;
use ely_core::primitives::IconName;
use gpui::{
    AnyElement, Context, Entity, FontWeight, IntoElement, ParentElement, Render, SharedString,
    Styled, Task, Window, div, px,
};
use gpui_kit::component::button::Button;
use gpui_kit::component::button::ButtonVariants;
use gpui_kit::prelude::*;
use qaq_bx_core::reply::{ReplyCursor, ReplyItem, ReplySort};

use crate::async_rt::{bind, dispatch};
use crate::data::Services;
use crate::models::{PlayTarget, VideoDetail, VideoItem};
use crate::player as external_player;
use crate::prefs::QualityCap;
use crate::state::covers::Covers;
use crate::state::settings::Settings;
use crate::theme;
use crate::ui::widgets;
use crate::ui::{GridMetrics, LoadStatus, OpenVideo};

/// 详情页。
pub struct DetailPage {
    services: Arc<Services>,
    covers: Entity<Covers>,
    settings: Entity<Settings>,
    bvid: String,
    /// 从卡片带进来的初值（首屏不必等网络就能显示标题/封面）。
    seed: VideoItem,
    detail: Option<VideoDetail>,
    related: Vec<VideoItem>,
    status: LoadStatus,
    comments: Vec<ReplyItem>,
    comment_status: LoadStatus,
    comment_sort: ReplySort,
    comment_cursor: Option<ReplyCursor>,
    comment_total: u64,
    /// 播放/解析的即时反馈。
    play_status: Option<String>,
    metrics: GridMetrics,
    task: Option<Task<()>>,
    comment_task: Option<Task<()>>,
    play_task: Option<Task<()>>,
}

impl DetailPage {
    pub fn new(
        services: Arc<Services>,
        covers: Entity<Covers>,
        settings: Entity<Settings>,
        seed: VideoItem,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let bvid = seed.bvid.clone();
        let mut this = Self {
            services,
            covers,
            settings,
            bvid,
            seed,
            detail: None,
            related: Vec::new(),
            status: LoadStatus::Idle,
            comments: Vec::new(),
            comment_status: LoadStatus::Idle,
            comment_sort: ReplySort::Hot,
            comment_cursor: None,
            comment_total: 0,
            play_status: None,
            metrics: GridMetrics::compute(f32::from(window.viewport_size().width) - 400.),
            task: None,
            comment_task: None,
            play_task: None,
        };
        this.load(cx);
        this
    }

    pub fn bvid(&self) -> &str {
        &self.bvid
    }

    /// 标题（顶栏面包屑用）。
    pub fn title(&self) -> String {
        self.detail
            .as_ref()
            .map(|d| d.item.title.clone())
            .unwrap_or_else(|| self.seed.title.clone())
    }

    /// 拉详情 + 相关推荐，成功后自动拉第一页评论。
    pub fn load(&mut self, cx: &mut Context<Self>) {
        self.status = LoadStatus::Loading;
        cx.notify();

        let services = Arc::clone(&self.services);
        let bvid = self.bvid.clone();
        let seed = self.seed.clone();
        let job = dispatch(async move {
            let (meta, related) = services.detail(&bvid).await?;
            Ok::<_, anyhow::Error>((VideoDetail::from_meta(&meta, &seed), related))
        });
        self.task = Some(bind(cx, job, move |this, result, cx| {
            match result {
                Ok((detail, related)) => {
                    this.detail = Some(detail);
                    this.related = related;
                    this.status = LoadStatus::Ready;
                    this.load_comments(cx, None);
                }
                Err(e) => this.status = LoadStatus::Failed(format!("{e:#}")),
            }
            cx.notify();
        }));
    }

    /// 拉一页评论（`cursor=None` 为首页）。
    fn load_comments(&mut self, cx: &mut Context<Self>, cursor: Option<ReplyCursor>) {
        let Some(aid) = self.aid() else {
            return;
        };
        if aid == 0 {
            self.comment_status = LoadStatus::Failed("该稿件缺少 aid，无法加载评论".into());
            return;
        }
        self.comment_status = LoadStatus::Loading;
        cx.notify();

        let services = Arc::clone(&self.services);
        let sort = self.comment_sort;
        let page_cursor = cursor.clone();
        let first_page = page_cursor.is_none();
        let job = dispatch(async move { services.comments(aid, sort, page_cursor.as_ref()).await });
        self.comment_task = Some(bind(cx, job, move |this, result, cx| {
            match result {
                Ok(page) => {
                    this.comment_total = page.cursor.all_count;
                    this.comment_cursor = Some(page.cursor.clone());
                    let mut all = page.replies;
                    if first_page {
                        // 首页把置顶评论放在最前。
                        let mut top = page.top_replies;
                        top.append(&mut all);
                        all = top;
                        this.comments.clear();
                    }
                    this.comments.extend(all);
                    this.comment_status = LoadStatus::Ready;
                }
                Err(e) => this.comment_status = LoadStatus::Failed(format!("{e:#}")),
            }
            cx.notify();
        }));
    }

    /// 切换评论排序（重拉首页）。
    pub fn set_comment_sort(&mut self, sort: ReplySort, cx: &mut Context<Self>) {
        if self.comment_sort == sort {
            return;
        }
        self.comment_sort = sort;
        self.comments.clear();
        self.comment_cursor = None;
        self.load_comments(cx, None);
    }

    fn load_more_comments(&mut self, cx: &mut Context<Self>) {
        if self.comment_status.is_loading() {
            return;
        }
        let cursor = self.comment_cursor.clone();
        self.load_comments(cx, cursor);
    }

    fn aid(&self) -> Option<u64> {
        match &self.detail {
            Some(detail) if detail.item.aid > 0 => Some(detail.item.aid),
            _ if self.seed.aid > 0 => Some(self.seed.aid),
            _ => None,
        }
    }

    /// 解析并调起外部播放器。
    pub fn play(&mut self, cx: &mut Context<Self>) {
        let Some(detail) = &self.detail else {
            self.play_status = Some("详情尚未加载完成".into());
            cx.notify();
            return;
        };
        let request = detail.item.play_request();
        if request.bvid.is_empty() {
            self.play_status = Some("该条目没有 bvid，无法播放".into());
            cx.notify();
            return;
        }
        self.play_status = Some("正在解析播放地址…".into());
        cx.notify();

        let services = Arc::clone(&self.services);
        let settings = self.settings.clone();
        let max_qn = settings.read(cx).quality().qn();
        let template = settings.read(cx).prefs().player_cmd.clone();
        let title = detail.item.title.clone();
        let duration = detail.item.duration_secs;
        let job = dispatch(async move {
            let media = services.resolve_play(&request, max_qn).await?;
            let mut target = PlayTarget::from_resolved(&media);
            target.duration_secs = duration.max(target.duration_secs);
            Ok::<_, anyhow::Error>((target, template, title))
        });
        self.play_task = Some(bind(cx, job, move |this, result, cx| match result {
            Ok((target, template, title)) => {
                let Some(plan) = external_player::plan(&template, &target, &title) else {
                    this.play_status = Some("播放器命令为空，去设置页填写".into());
                    cx.notify();
                    return;
                };
                if !external_player::program_exists(&plan.program) {
                    this.play_status = Some(format!(
                        "找不到播放器 `{}`，请安装 mpv 或在设置页改命令",
                        plan.program
                    ));
                    cx.notify();
                    return;
                }
                match external_player::launch(&plan) {
                    Ok(pid) => {
                        this.play_status = Some(format!(
                            "已用 {} 播放（{}，pid {pid}）",
                            target.quality, plan.program
                        ));
                        crate::ui::notify::notify(
                            cx,
                            format!("已用 {} 播放", target.quality),
                            ely_core::primitives::Severity::Success,
                        );
                    }
                    Err(e) => {
                        this.play_status = Some(format!("启动播放器失败：{e}"));
                        crate::ui::notify::notify(
                            cx,
                            format!("启动播放器失败：{e}"),
                            ely_core::primitives::Severity::Danger,
                        );
                    }
                }
                cx.notify();
            }
            Err(e) => {
                this.play_status = Some(format!("解析失败：{e:#}"));
                cx.notify();
            }
        }));
    }

    fn open_video(&mut self, item: VideoItem, cx: &mut Context<Self>) {
        cx.emit(OpenVideo(item));
    }

    fn hero(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let item = self
            .detail
            .as_ref()
            .map(|d| d.item.clone())
            .unwrap_or_else(|| self.seed.clone());
        let covers = self.covers.clone();
        let cover = covers.update(cx, |covers, cx| covers.get(&item.cover, cx));
        let muted = theme::muted(cx);
        let width = 520.;
        let height = width * theme::COVER_ASPECT;

        let play_button = Button::new("detail-play")
            .label("▶ 播放")
            .primary()
            .on_click(cx.listener(|this, _, _, cx| this.play(cx)));

        div()
            .flex()
            .gap(px(18.))
            .child(
                div()
                    .w(px(width))
                    .h(px(height))
                    .flex_shrink_0()
                    .rounded(px(12.))
                    .overflow_hidden()
                    .child(widgets::cover_view(&cover, cx)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .flex_1()
                    .min_w(px(0.))
                    .child(
                        div()
                            .text_size(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(item.title.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .text_size(theme::BODY)
                            .text_color(muted)
                            .child(format!("UP：{}", item.author))
                            .when(!item.date_text().is_empty(), |this| {
                                this.child(item.date_text())
                            })
                            .child(format!("{} 播放", item.play_text()))
                            .child(format!("{} 弹幕", item.danmaku_text())),
                    )
                    .when(
                        !self
                            .detail
                            .as_ref()
                            .map(|d| d.extra.clone())
                            .unwrap_or_default()
                            .is_empty(),
                        |this| {
                            this.child(
                                div().text_size(theme::CAPTION).text_color(muted).child(
                                    self.detail
                                        .as_ref()
                                        .map(|d| d.extra.clone())
                                        .unwrap_or_default(),
                                ),
                            )
                        },
                    )
                    .child(div().flex().items_center().gap(px(10.)).child(play_button))
                    .when_some(self.play_status.clone(), |this, status| {
                        this.child(
                            div()
                                .text_size(theme::CAPTION)
                                .text_color(theme::pink())
                                .child(status),
                        )
                    }),
            )
            .into_any_element()
    }

    fn description(&self, cx: &Context<Self>) -> AnyElement {
        let desc = self
            .detail
            .as_ref()
            .map(|d| d.desc.clone())
            .unwrap_or_default();
        if desc.trim().is_empty() {
            return div().into_any_element();
        }
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(widgets::section_title("简介"))
            .child(
                div()
                    .text_size(theme::BODY)
                    .text_color(theme::muted(cx))
                    .child(desc),
            )
            .into_any_element()
    }

    fn parts(&self) -> AnyElement {
        let Some(detail) = &self.detail else {
            return div().into_any_element();
        };
        if detail.pages.len() <= 1 {
            return div().into_any_element();
        }
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(widgets::section_title(format!(
                "分 P（{}）",
                detail.pages.len()
            )))
            .child(
                div().flex().flex_wrap().gap(px(8.)).children(
                    detail
                        .pages
                        .iter()
                        .map(|part| widgets::chip(part.label()).into_any_element()),
                ),
            )
            .into_any_element()
    }

    fn comment_block(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let active = self.comment_sort;
        let sort_chip = |sort: ReplySort, label: &str, cx: &mut Context<Self>| -> AnyElement {
            let is_active = sort == active;
            div()
                .id(SharedString::from(format!("sort-{label}")))
                .px(px(10.))
                .py(px(3.))
                .rounded(px(999.))
                .cursor_pointer()
                .text_size(theme::CAPTION)
                .when(is_active, |this| {
                    this.bg(theme::pink().opacity(0.16))
                        .text_color(theme::pink())
                })
                .when(!is_active, |this| this.text_color(theme::muted(cx)))
                .child(label.to_string())
                .on_click(cx.listener(move |this, _, _, cx| this.set_comment_sort(sort, cx)))
                .into_any_element()
        };

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .child(widgets::section_title(format!(
                "评论（{}）",
                crate::brand::count_text(self.comment_total)
            )))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(sort_chip(ReplySort::Hot, "按热度", cx))
                    .child(sort_chip(ReplySort::Latest, "按时间", cx)),
            );

        let body: AnyElement = if let Some(error) = self.comment_status.error() {
            widgets::error_note(cx, format!("评论加载失败：{error}"))
        } else if self.comments.is_empty() && self.comment_status.is_loading() {
            div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .children((0..3).map(|ix| {
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            Skeleton::new(("comment-skeleton", ix as usize))
                                .w(px(120.))
                                .h(px(12.)),
                        )
                        .child(
                            Skeleton::new(("comment-skeleton-text", ix as usize))
                                .w_full()
                                .h(px(14.)),
                        )
                        .into_any_element()
                }))
                .into_any_element()
        } else if self.comments.is_empty() {
            widgets::empty_state_in(
                cx,
                IconName::MessageSquare,
                "还没有评论",
                "来做第一个评论的人",
            )
        } else {
            comment_list(&self.comments, &*cx)
        };

        let more: AnyElement = if self.comments.is_empty() {
            div().into_any_element()
        } else if self
            .comment_cursor
            .as_ref()
            .map(|c| !c.is_end)
            .unwrap_or(false)
        {
            let page = cx.entity().downgrade();
            // Ely LoadMore 自带 loading 态：翻页中转圈，点一下拉下一页。
            LoadMore::new("more-comments", self.comment_status.is_loading())
                .on_load(move |_, cx| {
                    let _ = page.update(cx, |this, cx| this.load_more_comments(cx));
                })
                .into_any_element()
        } else {
            div().into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(header)
            .child(body)
            .child(more)
            .into_any_element()
    }

    fn related_block(&mut self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        if self.related.is_empty() {
            return div().into_any_element();
        }
        let metrics = self.metrics_for(window);
        self.metrics = metrics;
        let covers = self.covers.clone();
        let grid = widgets::video_grid(&self.related, &covers, metrics, cx, |page, item, cx| {
            page.open_video(item, cx)
        });
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(widgets::section_title("相关推荐"))
            .child(grid)
            .into_any_element()
    }

    fn metrics_for(&self, window: &Window) -> GridMetrics {
        let available =
            f32::from(window.viewport_size().width) - f32::from(crate::brand::RAIL_WIDTH) - 60.;
        GridMetrics::compute(available.max(320.))
    }
}

/// 评论列表：Ely `List`（行间分隔线）+ 每行一个 `ListItem`。
/// `pub(crate)` 供无头渲染测试复用同一出口。
pub(crate) fn comment_list(items: &[ReplyItem], cx: &gpui::App) -> AnyElement {
    List::new()
        .divided()
        .children(items.iter().map(|item| comment_row(item, cx)))
        .into_any_element()
}

fn comment_row(item: &ReplyItem, cx: &gpui::App) -> AnyElement {
    let muted = theme::muted(cx);
    let time = if item.time_desc.is_empty() {
        crate::brand::date_text(item.ctime)
    } else {
        item.time_desc.clone()
    };
    // 赞/回复/归属地一行淡色 meta（ListItem 的 detail 槽，超出省略）。
    let mut meta = format!("{} 赞", crate::brand::count_text(item.like));
    if item.rcount > 0 {
        meta.push_str(&format!(
            " · {} 回复",
            crate::brand::count_text(item.rcount)
        ));
    }
    if !item.location.is_empty() {
        meta.push_str(&format!(" · {}", item.location));
    }

    let row_id = SharedString::from(format!("comment-row-{}", item.rpid));
    let avatar_id = SharedString::from(format!("comment-avatar-{}", item.rpid));

    // 正文可能多行，走 editor 槽（title/description 都是单行省略）；title 传
    // 用户名只为 aria_label，编辑器里自己排「名字 + 时间」与正文。
    let mut row = ListItem::new(row_id, item.uname.clone())
        .leading(Avatar::new(avatar_id, item.uname.clone()))
        .editor(
            div()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(theme::BODY)
                                .font_weight(FontWeight::MEDIUM)
                                .child(item.uname.clone()),
                        )
                        .child(
                            div()
                                .text_size(theme::CAPTION)
                                .text_color(muted)
                                .child(time),
                        ),
                )
                .child(div().text_size(theme::BODY).child(item.message.clone())),
        )
        .detail(meta);
    if item.is_up_top || item.up_liked {
        row = row.trailing(
            div()
                .flex()
                .flex_col()
                .items_end()
                .gap(px(4.))
                .when(item.is_up_top, |this| this.child(widgets::chip("置顶")))
                .when(item.up_liked, |this| {
                    this.child(widgets::chip("UP 主觉得很赞"))
                }),
        );
    }
    row.into_any_element()
}

impl Render for DetailPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content: AnyElement = match &self.status {
            LoadStatus::Failed(error) => widgets::error_note(cx, format!("详情加载失败：{error}")),
            _ => div()
                .flex()
                .flex_col()
                .gap(px(20.))
                .child(self.hero(cx))
                .child(self.parts())
                .child(self.description(cx))
                .child(self.comment_block(cx))
                .child(self.related_block(window, cx))
                .into_any_element(),
        };

        div()
            .id("detail-scroll")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(content)
    }
}

impl gpui::EventEmitter<OpenVideo> for DetailPage {}

/// 供 `detail` 之外最小化使用：把清晰度上限转成人类可读文本。
pub fn quality_cap_label(cap: QualityCap) -> &'static str {
    cap.label()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::App as KitApp;

    #[test]
    fn quality_label_is_stable() {
        assert_eq!(quality_cap_label(QualityCap::Q1080), "1080P");
    }

    /// 测试用评论数据（ReplyItem 无 Default，手填全字段）。
    fn sample(rpid: u64, uname: &str, message: &str) -> ReplyItem {
        ReplyItem {
            rpid,
            oid: 0,
            root: 0,
            parent: 0,
            mid: 0,
            uname: uname.into(),
            avatar: String::new(),
            level: 4,
            message: message.into(),
            ctime: 0,
            like: 42,
            rcount: 3,
            time_desc: "2天前".into(),
            location: "上海".into(),
            is_up_top: false,
            up_liked: false,
            up_replied: false,
            replies: Vec::new(),
        }
    }

    /// 开一个 1280×840 的 headless 测试窗口（共享 helper，见 ui/testing.rs）。
    fn test_window<V: Render>(
        cx: &mut gpui_kit::TestAppContext,
        build: impl FnOnce(&mut Window, &mut KitApp) -> Entity<V>,
    ) -> gpui_kit::WindowHandle<gpui_kit::base::Root> {
        crate::ui::testing::test_window(cx, build).0
    }

    /// 评论行换 Ely List/ListItem/Avatar/Badge 后：真实渲染两帧不 panic。
    #[gpui_kit::test]
    fn comment_rows_render_in_ely_list(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt as _;

        let mut pinned = sample(2, "UP 主", "置顶一条");
        pinned.is_up_top = true;
        pinned.up_liked = true;
        let rows = vec![
            sample(
                1,
                "路人甲",
                "一条比较长的评论正文，验证多行不会被 ListItem 的单行省略吞掉。",
            ),
            pinned,
        ];

        struct CommentHost(Vec<ReplyItem>);
        impl Render for CommentHost {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .p(px(24.))
                    .child(comment_list(&self.0, &*cx))
            }
        }

        let handle = test_window(cx, |_, cx| cx.new(|_| CommentHost(rows)));

        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("渲染评论列表失败");
    }

    /// LoadMore 的 on_load 闭包必须能被无头点击触发（翻页路径的接线测试）。
    #[gpui_kit::test]
    fn load_more_click_fires_on_load(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::TestSupportExt as _;
        use gpui_kit::test::TestWindowExt as _;
        use std::cell::Cell;
        use std::rc::Rc;

        // headless 点击只认 test_support 注册的元素：外包热区，LoadMore
        // 居中摆放，热区中心正落在它的按钮上。
        struct MoreHost(Rc<Cell<bool>>);
        impl Render for MoreHost {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let fired = self.0.clone();
                div()
                    .id("load-more-zone")
                    .test_support()
                    .w(px(240.))
                    .h(px(64.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        LoadMore::new("more-comments", false).on_load(move |_, _| fired.set(true)),
                    )
            }
        }

        let fired = Rc::new(Cell::new(false));
        let flag = fired.clone();
        let handle = test_window(cx, |_, cx| cx.new(|_| MoreHost(flag)));

        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            window.click("load-more-zone", cx);
        })
        .expect("点击 LoadMore 失败");

        assert!(fired.get(), "LoadMore 的 on_load 未被点击触发");
    }
}
