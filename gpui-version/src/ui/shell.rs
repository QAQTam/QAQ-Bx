//! 应用外壳：左侧导航 + 顶栏 + 页面宿主 + 详情页路由。
//!
//! 路由是手写的三态栈（`tab` + 可选 `detail`），足以支撑「列表 → 详情 → 返回」
//! 且没有任何框架耦合；页面之间通过事件通信，Shell 是唯一的编排者。

use std::sync::Arc;

use gpui::{
    AnyElement, Context, Entity, FontWeight, IntoElement, ParentElement, Render, Styled,
    Subscription, Window, div, px,
};
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::button::Button;
use gpui_kit::prelude::*;
use gpui_kit_assets::IconName as KitIcon;

use crate::assets;
use crate::brand;
use crate::data::Services;
use crate::prefs::PrefsStore;
use crate::state::covers::Covers;
use crate::state::session::{Session, SessionChanged};
use crate::state::settings::{PrefsChanged, Settings};
use crate::theme;
use crate::ui::OpenVideo;
use crate::ui::detail::DetailPage;
use crate::ui::ely_showcase::ShowcasePage;
use crate::ui::home::HomePage;
use crate::ui::login::LoginPage;
use crate::ui::login::LogoutRequested;
use crate::ui::notify;
use crate::ui::search::SearchPage;
use crate::ui::settings::SettingsPage;
use crate::ui::widgets;

/// 一级导航。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavTab {
    Home,
    Search,
    /// Ely 组件展厅（选型目录 + 渲染基准目标页）。
    Gallery,
    Login,
    Settings,
}

impl NavTab {
    pub const ALL: [Self; 5] = [
        Self::Home,
        Self::Search,
        Self::Gallery,
        Self::Login,
        Self::Settings,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Home => "首页",
            Self::Search => "搜索",
            Self::Gallery => "组件",
            Self::Login => "账号",
            Self::Settings => "设置",
        }
    }

    pub const fn icon(self) -> KitIcon {
        match self {
            Self::Home => KitIcon::House,
            Self::Search => KitIcon::Search,
            Self::Gallery => KitIcon::Sparkles,
            Self::Login => KitIcon::UserRound,
            Self::Settings => KitIcon::Settings,
        }
    }
}

/// 应用主视图。
pub struct Shell {
    services: Arc<Services>,
    settings: Entity<Settings>,
    session: Entity<Session>,
    covers: Entity<Covers>,
    home: Entity<HomePage>,
    search: Entity<SearchPage>,
    /// 组件展厅（无业务依赖，纯静态 + 演示交互）。
    showcase: Entity<ShowcasePage>,
    login: Entity<LoginPage>,
    settings_page: Entity<SettingsPage>,
    tab: NavTab,
    detail: Option<Entity<DetailPage>>,
    /// 详情页的订阅：换页时丢弃旧的，避免「详情里点详情」一路累积订阅。
    detail_sub: Option<Subscription>,
    /// 退出登录确认对话框（Ely ConfirmDialog，挂窗口顶层）。
    confirm_logout: bool,
    _subs: Vec<Subscription>,
}

impl Shell {
    pub fn new(
        services: Arc<Services>,
        prefs: PrefsStore,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // Toast 总线（全局）先装配，页面动作才能发操作反馈。
        notify::init(cx);
        let settings = cx.new(|_| Settings::new(prefs));
        let session = {
            let services = Arc::clone(&services);
            cx.new(|cx| Session::new(services, cx))
        };
        let covers = {
            let services = Arc::clone(&services);
            cx.new(|_| Covers::new(&services))
        };
        let home = {
            let services = Arc::clone(&services);
            let covers = covers.clone();
            let settings = settings.clone();
            cx.new(|cx| HomePage::new(services, covers, settings, cx))
        };
        let search = {
            let services = Arc::clone(&services);
            let covers = covers.clone();
            let settings = settings.clone();
            cx.new(|cx| SearchPage::new(services, covers, settings, window, cx))
        };
        let login = {
            let services = Arc::clone(&services);
            let session = session.clone();
            let covers = covers.clone();
            cx.new(|_| LoginPage::new(services, session, covers))
        };
        let showcase = cx.new(|_| ShowcasePage::new());
        let settings_page = {
            let settings = settings.clone();
            cx.new(|cx| SettingsPage::new(settings, window, cx))
        };

        let mut subs = Vec::new();
        subs.push(cx.subscribe_in(
            &home,
            window,
            |this: &mut Self, _page, event: &OpenVideo, window, cx| {
                this.open_detail(event.0.clone(), window, cx);
            },
        ));
        subs.push(cx.subscribe_in(
            &search,
            window,
            |this: &mut Self, _page, event: &OpenVideo, window, cx| {
                this.open_detail(event.0.clone(), window, cx);
            },
        ));
        subs.push(cx.subscribe_in(
            &settings,
            window,
            |this: &mut Self, _state, _event: &PrefsChanged, _window, cx| {
                let palette = this.settings.read(cx).palette();
                theme::apply(cx, palette);
                cx.notify();
            },
        ));
        subs.push(cx.subscribe_in(
            &session,
            window,
            |_this: &mut Self, _state, _event: &SessionChanged, _window, cx| {
                cx.notify();
            },
        ));
        subs.push(cx.subscribe_in(
            &login,
            window,
            |this: &mut Self, _page, _event: &LogoutRequested, _window, cx| {
                this.request_logout_confirm(cx);
            },
        ));

        let shell = Self {
            services,
            settings,
            session,
            covers,
            home,
            search,
            showcase,
            login,
            settings_page,
            tab: NavTab::Home,
            detail: None,
            detail_sub: None,
            confirm_logout: false,
            _subs: subs,
        };
        shell.home.update(cx, |page, cx| page.load_first(cx));
        shell
    }

    /// 切到一级导航（顶栏 / 侧栏 / 测试都走这一条路径）。
    pub fn navigate(&mut self, tab: NavTab, cx: &mut Context<Self>) {
        self.tab = tab;
        self.detail = None;
        self.detail_sub = None;
        if tab == NavTab::Login {
            // 懒启动：只在真正进入账号页时才要二维码，避免启动即轮询。
            self.login.update(cx, |page, cx| page.ensure_started(cx));
        }
        cx.notify();
    }

    /// 打开退出登录确认对话框（[`LogoutRequested`] 的编排入口；
    /// 窗口级焦点管理归 Shell，测试也从这里驱动确认框）。
    pub fn request_logout_confirm(&mut self, cx: &mut Context<Self>) {
        self.confirm_logout = true;
        cx.notify();
    }

    fn open_detail(
        &mut self,
        item: crate::models::VideoItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !item.is_playable() {
            return;
        }
        let page = cx.new(|cx| {
            DetailPage::new(
                Arc::clone(&self.services),
                self.covers.clone(),
                self.settings.clone(),
                item,
                window,
                cx,
            )
        });
        self.detail_sub = Some(cx.subscribe_in(
            &page,
            window,
            |this: &mut Self, _page, event: &OpenVideo, window, cx| {
                this.open_detail(event.0.clone(), window, cx);
            },
        ));
        self.detail = Some(page);
        cx.notify();
    }

    fn back(&mut self, cx: &mut Context<Self>) {
        self.detail = None;
        self.detail_sub = None;
        cx.notify();
    }

    fn rail(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let pink = theme::pink();
        let active_tab = self.tab;
        let has_detail = self.detail.is_some();

        let buttons = NavTab::ALL
            .iter()
            .map(|tab| {
                let tab = *tab;
                let active = tab == active_tab && !has_detail;
                let muted = theme::muted(cx);
                div()
                    .id(gpui::SharedString::from(format!("nav-{}", tab.label())))
                    .w(px(58.))
                    .py(px(8.))
                    .rounded(px(12.))
                    .cursor_pointer()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(4.))
                    .when(active, |this| this.bg(pink.opacity(0.14)))
                    .when(!active, |this| {
                        this.hover(|this| this.bg(muted.opacity(0.08)))
                    })
                    .child(
                        gpui_kit::component::Icon::new(tab.icon())
                            .w(px(21.))
                            .h(px(21.))
                            .text_color(if active { pink } else { muted }),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(if active { pink } else { muted })
                            .child(tab.label()),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.navigate(tab, cx)))
                    .into_any_element()
            })
            .collect::<Vec<_>>();

        div()
            .w(brand::RAIL_WIDTH)
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(6.))
            .py(px(14.))
            .bg(cx.theme().sidebar)
            .border_r_1()
            .border_color(cx.theme().sidebar_border)
            .child(
                div()
                    .w(px(40.))
                    .h(px(40.))
                    .mb(px(10.))
                    .child(gpui::svg().path(assets::APP_LOGO).w(px(40.)).h(px(40.))),
            )
            .children(buttons)
            .child(div().flex_1())
            .child(
                div()
                    .id("nav-theme")
                    .w(px(40.))
                    .h(px(40.))
                    .rounded(px(10.))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .hover(|this| this.bg(theme::muted(cx).opacity(0.1)))
                    .child(
                        gpui_kit::component::Icon::new(match self.settings.read(cx).palette() {
                            crate::prefs::Palette::Light => KitIcon::Moon,
                            crate::prefs::Palette::Dark => KitIcon::Sun,
                        })
                        .w(px(18.))
                        .h(px(20.))
                        .text_color(theme::muted(cx)),
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.settings.update(cx, |s, cx| s.toggle_palette(cx))
                    })),
            )
            .into_any_element()
    }

    fn session_chip(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let (name, avatar, signed_in) = {
            let session = self.session.read(cx);
            (
                session.display_name(),
                session.avatar(),
                session.is_logged_in(),
            )
        };

        let avatar_element: AnyElement = if avatar.is_empty() {
            div()
                .w(px(26.))
                .h(px(26.))
                .rounded(px(999.))
                .flex()
                .items_center()
                .justify_center()
                .bg(theme::pink().opacity(0.16))
                .child(
                    gpui_kit::component::Icon::new(KitIcon::UserRound)
                        .w(px(15.))
                        .h(px(15.))
                        .text_color(theme::pink()),
                )
                .into_any_element()
        } else {
            let covers = self.covers.clone();
            let cover = covers.update(cx, |covers, cx| covers.get(&avatar, cx));
            div()
                .w(px(26.))
                .h(px(26.))
                .rounded(px(999.))
                .overflow_hidden()
                .child(widgets::cover_view(&cover, cx))
                .into_any_element()
        };

        div()
            .id("session-chip")
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(10.))
            .py(px(5.))
            .rounded(px(999.))
            .cursor_pointer()
            .hover(|this| this.bg(theme::pink().opacity(0.1)))
            .child(avatar_element)
            .child(
                div()
                    .text_size(theme::BODY)
                    .when(!signed_in, |this| this.text_color(theme::muted(cx)))
                    .child(name),
            )
            .on_click(cx.listener(|this, _, _, cx| this.navigate(NavTab::Login, cx)))
            .into_any_element()
    }

    fn topbar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let title = match (&self.detail, self.tab) {
            (Some(detail), _) => detail.read(cx).title(),
            (None, tab) => tab.label().to_string(),
        };
        let back: AnyElement = if self.detail.is_some() {
            Button::new("back")
                .label("← 返回")
                .on_click(cx.listener(|this, _, _, cx| this.back(cx)))
                .into_any_element()
        } else {
            div().into_any_element()
        };

        div()
            .h(px(54.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(12.))
            .px(px(22.))
            .bg(cx.theme().title_bar)
            .border_b_1()
            .border_color(cx.theme().title_bar_border)
            .child(back)
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .truncate()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(self.session_chip(cx))
            .into_any_element()
    }

    fn content(&mut self, _cx: &mut Context<Self>) -> AnyElement {
        let page: AnyElement = if let Some(detail) = &self.detail {
            detail.clone().into_any_element()
        } else {
            match self.tab {
                NavTab::Home => self.home.clone().into_any_element(),
                NavTab::Search => self.search.clone().into_any_element(),
                NavTab::Gallery => self.showcase.clone().into_any_element(),
                NavTab::Login => self.login.clone().into_any_element(),
                NavTab::Settings => self.settings_page.clone().into_any_element(),
            }
        };

        div()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .p(px(22.))
            .child(page)
            .into_any_element()
    }
}

impl Render for Shell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rail = self.rail(cx);
        let topbar = self.topbar(cx);
        let content = self.content(cx);
        // 窗口级 overlay：确认对话框与 Toast 挂在滚动容器之外，避免被裁剪。
        let confirm_logout: Option<ely_core::overlays::ConfirmDialog> = if self.confirm_logout {
            let shell = cx.entity().downgrade();
            let login = self.login.clone();
            let shell_for_close = shell.clone();
            Some(
                ely_core::overlays::ConfirmDialog::new(
                    "confirm-logout",
                    "退出登录",
                    "退出后将清除本机的登录凭据，收藏与历史同步也会停止。确定退出吗？",
                    move |_, cx| {
                        // 任何出口（Esc/遮罩/取消/确认）都收起对话框。
                        if let Some(shell) = shell_for_close.upgrade() {
                            shell.update(cx, |shell, cx| {
                                shell.confirm_logout = false;
                                cx.notify();
                            });
                        }
                    },
                )
                .confirm("退出登录")
                .destructive()
                .on_confirm(move |_, cx| {
                    login.update(cx, |page, cx| page.logout(cx));
                    if let Some(shell) = shell.upgrade() {
                        shell.update(cx, |shell, cx| {
                            shell.confirm_logout = false;
                            cx.notify();
                        });
                    }
                }),
            )
        } else {
            None
        };
        let toasts = notify::viewport(cx);

        div()
            .size_full()
            .relative()
            .flex()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(rail)
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(topbar)
                    .child(content),
            )
            .children(confirm_logout)
            .children(toasts)
    }
}
