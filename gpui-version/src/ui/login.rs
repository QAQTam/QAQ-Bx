//! 登录页：扫码登录（二维码轮询）+ 账号卡片。
//!
//! 登录流程完全复用 `qaq-bx-plugin-login`（与 Windows 版同源），这里只负责
//! 「展示二维码 / 轮询节奏 / 成功后刷新全局登录态」。

use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AnyElement, Context, Entity, FontWeight, Image, IntoElement, ParentElement, Render, Styled,
    Task, Window, div, px,
};
use gpui_kit::component::button::Button;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::prelude::*;
use gpui_kit_assets::IconName as KitIcon;
use qaq_bx_core::auth::{LoginEvent, LoginFlow};

use crate::async_rt::{bind, dispatch};
use crate::data::Services;
use crate::state::covers::Covers;
use crate::state::session::Session;
use crate::theme;
use crate::ui::widgets;

/// 轮询间隔（B 站二维码 180s 有效，2s 一次足够）。
const POLL_INTERVAL: Duration = Duration::from_secs(2);

/// 用户点了「退出登录」；确认对话框由 Shell 编排（窗口级焦点管理）。
#[derive(Debug)]
pub struct LogoutRequested;

/// 登录页。
pub struct LoginPage {
    services: Arc<Services>,
    session: Entity<Session>,
    covers: Entity<Covers>,
    /// 二维码内容（B 站扫码 URL；Ely QrCode 矢量渲染的数据源）。
    qr_url: Option<String>,
    /// PNG 兜底（Ely QrCode 构造失败时回退位图，平时不渲染）。
    qr_png: Option<Arc<Image>>,
    hint: String,
    busy: bool,
    /// 是否已经主动发起过一次扫码会话（避免应用启动就空转轮询）。
    started: bool,
    flow: Option<Box<dyn LoginFlow>>,
    task: Option<Task<()>>,
    logout_task: Option<Task<()>>,
}

impl LoginPage {
    /// 构造后不主动联网：首次进入账号页由 [`Self::ensure_started`] 拉起二维码。
    pub fn new(services: Arc<Services>, session: Entity<Session>, covers: Entity<Covers>) -> Self {
        Self {
            services,
            session,
            covers,
            qr_url: None,
            qr_png: None,
            hint: "点「获取二维码」用哔哩哔哩手机客户端扫码登录".into(),
            busy: false,
            started: false,
            flow: None,
            task: None,
            logout_task: None,
        }
    }

    /// 首次进入登录页时才拉二维码（闲置时不轮询，省流量也省电）。
    pub fn ensure_started(&mut self, cx: &mut Context<Self>) {
        if self.started || self.session.read(cx).is_logged_in() {
            return;
        }
        self.started = true;
        self.start_login(cx);
    }

    /// 发起一次扫码登录并开始轮询。
    pub fn start_login(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.started = true;
        self.busy = true;
        self.qr_url = None;
        self.qr_png = None;
        self.hint = "正在获取二维码…".into();
        cx.notify();

        let services = Arc::clone(&self.services);
        let job = dispatch(async move { services.start_login().await });
        self.task = Some(bind(cx, job, move |this, result, cx| {
            this.busy = false;
            match result {
                Ok(flow) => {
                    // 主路径：URL 喂 Ely QrCode 矢量渲染；PNG 只作兜底位图。
                    this.qr_url = Some(flow.qr_content().to_string());
                    this.qr_png = widgets::image_from_bytes(flow.qr_png().to_vec());
                    this.hint = "请用哔哩哔哩手机客户端扫码".into();
                    this.flow = Some(flow);
                    cx.notify();
                    this.poll_once(cx);
                }
                Err(e) => {
                    this.hint = format!("获取二维码失败：{e:#}");
                    cx.notify();
                }
            }
        }));
    }

    /// 轮询一次（内部自动续期下一次，直到终态）。
    fn poll_once(&mut self, cx: &mut Context<Self>) {
        let Some(mut flow) = self.flow.take() else {
            return;
        };
        let job = dispatch(async move {
            tokio::time::sleep(POLL_INTERVAL).await;
            let event = Services::poll_login(&mut flow).await;
            (flow, event)
        });
        self.task = Some(bind(cx, job, move |this, (flow, event), cx| {
            this.flow = Some(flow);
            match event {
                Ok(LoginEvent::WaitingScan) => {
                    cx.notify();
                    this.poll_once(cx);
                }
                Ok(LoginEvent::Scanned) => {
                    this.hint = "已扫码，请在手机上点「确认登录」".into();
                    cx.notify();
                    this.poll_once(cx);
                }
                Ok(LoginEvent::Expired) => {
                    this.flow = None;
                    this.qr_url = None;
                    this.qr_png = None;
                    this.hint = "二维码已失效，请重新获取".into();
                    cx.notify();
                }
                Ok(LoginEvent::Success(creds)) => {
                    this.flow = None;
                    this.hint = "登录成功".into();
                    cx.notify();
                    this.adopt(creds, cx);
                }
                Err(e) => {
                    this.hint = format!("登录状态查询失败：{e:#}");
                    cx.notify();
                    this.poll_once(cx);
                }
            }
        }));
    }

    /// 凭据写穿 + 刷新全局登录态。
    fn adopt(&mut self, creds: Box<qaq_bx_core::credentials::Credentials>, cx: &mut Context<Self>) {
        let services = Arc::clone(&self.services);
        let session = self.session.clone();
        let job = dispatch(async move {
            services.adopt_credentials(&creds).await?;
            services.profile().await
        });
        self.task = Some(bind(cx, job, move |this, result, cx| match result {
            Ok(_) => {
                this.qr_url = None;
                this.qr_png = None;
                this.hint = "登录成功，已切换为你的账号".into();
                cx.notify();
                session.update(cx, |session, cx| session.refresh(cx));
            }
            Err(e) => {
                this.hint = format!("凭据保存失败：{e:#}");
                cx.notify();
            }
        }));
    }

    /// 退出登录。
    pub fn logout(&mut self, cx: &mut Context<Self>) {
        self.busy = true;
        cx.notify();
        let services = Arc::clone(&self.services);
        let session = self.session.clone();
        let job = dispatch(async move { services.logout().await });
        self.logout_task = Some(bind(cx, job, move |this, result, cx| {
            this.busy = false;
            match result {
                Ok(()) => {
                    this.hint = "已退出登录".into();
                    this.qr_url = None;
                    this.qr_png = None;
                    this.flow = None;
                    cx.notify();
                    crate::ui::notify::notify(
                        cx,
                        "已退出登录",
                        ely_core::primitives::Severity::Success,
                    );
                    session.update(cx, |session, cx| session.refresh(cx));
                }
                Err(e) => {
                    this.hint = format!("退出登录失败：{e:#}");
                    cx.notify();
                    crate::ui::notify::notify(
                        cx,
                        format!("退出登录失败：{e:#}"),
                        ely_core::primitives::Severity::Danger,
                    );
                }
            }
        }));
    }

    fn qr_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let muted = theme::muted(cx);
        let qr_body: AnyElement = match &self.qr_url {
            Some(url) => match ely_core::data_display::QrCode::new(url) {
                // Ely 矢量二维码（paper/ink 固定白底黑码，两种主题都可扫）。
                Ok(code) => code.w(px(220.)).h(px(220.)).into_any_element(),
                // 保守回退：位图 PNG（构造失败几乎只可能发生在超长内容上）。
                Err(_) => match self.qr_png.clone() {
                    Some(image) => div()
                        .w(px(220.))
                        .h(px(220.))
                        .rounded(px(10.))
                        .overflow_hidden()
                        .bg(gpui::hsla(0., 0., 1., 1.))
                        .child(
                            gpui::img(gpui::ImageSource::Image(image))
                                .w_full()
                                .h_full()
                                .object_fit(gpui::ObjectFit::Contain),
                        )
                        .into_any_element(),
                    None => div()
                        .text_size(theme::CAPTION)
                        .text_color(muted)
                        .child("二维码生成失败，请点「获取二维码」重试")
                        .into_any_element(),
                },
            },
            None if self.busy => div()
                .w(px(220.))
                .h(px(220.))
                .flex()
                .items_center()
                .justify_center()
                .child(Spinner::new())
                .into_any_element(),
            None => ely_core::motion::Skeleton::new("login-qr-skeleton")
                .w(px(220.))
                .h(px(220.))
                .rounded(px(10.))
                .into_any_element(),
        };

        div()
            .flex()
            .gap(px(28.))
            .items_center()
            .child(qr_body)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .flex_1()
                    .child(
                        div()
                            .text_size(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("扫码登录"),
                    )
                    .child(
                        div()
                            .text_size(theme::BODY)
                            .text_color(muted)
                            .child(self.hint.clone()),
                    )
                    .child(
                        div()
                            .text_size(theme::CAPTION)
                            .text_color(muted)
                            .child("登录后可看高清画质、发评论、同步历史（凭据仅存本机）。"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                Button::new("login-refresh")
                                    .label(if self.busy {
                                        "获取中…"
                                    } else {
                                        "获取二维码"
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| this.start_login(cx))),
                            )
                            .when(self.flow.is_some(), |this| {
                                this.child(
                                    div()
                                        .text_size(theme::CAPTION)
                                        .text_color(theme::pink())
                                        .child("等待扫码…"),
                                )
                            }),
                    ),
            )
            .into_any_element()
    }

    fn account_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let muted = theme::muted(cx);
        // 先把需要的字段取成自有值，结束对 `cx` 的不可变借用（后面要 `update`）。
        let (name, badge, avatar, coins, signed_in, status) = {
            let session = self.session.read(cx);
            (
                session.display_name(),
                session.badge(),
                session.avatar(),
                session
                    .profile()
                    .map(|p| format!("{} 硬币", p.coins))
                    .unwrap_or_default(),
                session.is_logged_in(),
                session.status().clone(),
            )
        };

        let avatar_element: AnyElement = if avatar.is_empty() {
            div()
                .w(px(56.))
                .h(px(56.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(999.))
                .bg(theme::pink().opacity(0.16))
                .child(
                    gpui_kit::component::Icon::new(KitIcon::UserRound)
                        .w(px(26.))
                        .h(px(26.)),
                )
                .into_any_element()
        } else {
            let cover = self
                .covers
                .clone()
                .update(cx, |covers, cx| covers.get(&avatar, cx));
            div()
                .w(px(56.))
                .h(px(56.))
                .rounded(px(999.))
                .overflow_hidden()
                .child(widgets::cover_view(&cover, cx))
                .into_any_element()
        };

        div()
            .flex()
            .items_center()
            .gap(px(14.))
            .child(avatar_element)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(17.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(name),
                            )
                            .when(!badge.is_empty(), |this| this.child(widgets::chip(badge))),
                    )
                    .child(
                        div()
                            .text_size(theme::CAPTION)
                            .text_color(muted)
                            .child(if signed_in {
                                coins
                            } else if let Some(error) = status.error() {
                                format!("账号信息获取失败：{error}")
                            } else {
                                "未登录：部分功能（评论、高清、历史同步）不可用".to_string()
                            }),
                    ),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .when(signed_in, |this| {
                        this.child(
                            Button::new("logout")
                                .label("退出登录")
                                .on_click(cx.listener(|_this, _, _, cx| {
                                    // 退出是破坏性操作：只发请求，确认对话框由 Shell 弹。
                                    cx.emit(LogoutRequested);
                                })),
                        )
                    })
                    .child(
                        Button::new("refresh-account")
                            .label("刷新")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.session.update(cx, |session, cx| session.refresh(cx))
                            })),
                    ),
            )
            .into_any_element()
    }
}

impl gpui::EventEmitter<LogoutRequested> for LoginPage {}

impl Render for LoginPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let signed_in = self.session.read(cx).is_logged_in();
        let body: AnyElement = if signed_in {
            self.account_panel(cx)
        } else {
            self.qr_panel(cx)
        };

        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(widgets::section_title("账号"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(16.))
                    .p(px(18.))
                    .rounded(px(12.))
                    .bg(theme::card_bg(cx))
                    .child(body),
            )
            .child(
                div()
                    .text_size(theme::CAPTION)
                    .text_color(theme::muted(cx))
                    .child(
                        "说明：本应用是非官方第三方客户端，登录凭据保存在本机数据目录，\
                         不会上传到任何第三方服务器。",
                    ),
            )
    }
}

/// 便于调试/测试：把提示文案暴露成纯函数（不依赖 UI 状态）。
pub fn hint_for(event: &LoginEvent) -> String {
    match event {
        LoginEvent::WaitingScan => "等待扫码".into(),
        LoginEvent::Scanned => "已扫码，等待确认".into(),
        LoginEvent::Expired => "二维码已失效".into(),
        LoginEvent::Success(_) => "登录成功".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qaq_bx_core::credentials::Credentials;

    fn creds() -> Credentials {
        Credentials {
            sessdata: "s".into(),
            bili_jct: "b".into(),
            dede_user_id: 1,
            dede_user_id_ck_md5: None,
            buvid3: None,
            buvid4: None,
            refresh_token: None,
            created_at: 0,
            expires_at: None,
            cookies: Default::default(),
        }
    }

    #[test]
    fn hints_cover_every_state() {
        assert_eq!(hint_for(&LoginEvent::WaitingScan), "等待扫码");
        assert_eq!(hint_for(&LoginEvent::Scanned), "已扫码，等待确认");
        assert_eq!(hint_for(&LoginEvent::Expired), "二维码已失效");
        assert_eq!(
            hint_for(&LoginEvent::Success(Box::new(creds()))),
            "登录成功"
        );
    }

    /// 二维码主路径：插件给的扫码 URL 必须能构造 Ely QrCode 并真实渲染。
    /// 扫码识别本身由真机人工验收（宪法 #7），这里保证矢量渲染路径不 panic。
    #[gpui_kit::test]
    fn qr_panel_renders_ely_qrcode(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt as _;
        use std::sync::Arc as StdArc;

        // URL 形态与 B 站插件生成的一致（短 URL 必然可编码）。
        let url =
            "https://passport.bilibili.com/h5-app/passport/login/scan?navhide=1&qrcode_key=abc";
        assert!(ely_core::data_display::QrCode::new(url).is_ok());

        let dir = tempfile::tempdir().expect("tempdir");
        let data = dir.path().to_path_buf();

        let (handle, page) = crate::ui::testing::test_window(cx, |_, cx| {
            let services = crate::data::Services::new(&data).expect("services");
            let session =
                cx.new(|cx| crate::state::session::Session::new(StdArc::clone(&services), cx));
            let covers = cx.new(|_| crate::state::covers::Covers::new(&services));
            cx.new(|_| LoginPage::new(services, session, covers))
        });

        // 模拟插件回调把 URL 装进状态（不走网络），再渲染 qr_panel 主分支。
        cx.update(|cx| {
            page.update(cx, |page, cx| {
                page.qr_url = Some(url.to_string());
                cx.notify();
            });
        });
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("渲染 Ely 二维码失败");
    }
}
