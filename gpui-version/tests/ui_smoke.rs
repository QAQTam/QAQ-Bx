//! 无头 UI 冒烟测试：用 gpui-kit 的测试平台真渲染一遍，确保每个页面**不会 panic**。
//!
//! 这是本仓「自动化点击测试」的对应物：不需要 X11/Wayland，`TestAppContext`
//! 自带 headless 平台；`render_frame` 会真实走一遍 layout + paint。
//!
//! 覆盖：Shell（四个一级导航逐个渲染）→ 视频卡（占位封面）→ 详情页（网络不可用态）。

use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    App, AppContext as _, Bounds, Context, Entity, Point, Render, Size, TestAppContext, Window,
    WindowBounds, WindowHandle, WindowOptions, div, prelude::*, px,
};

use qaq_bx_gpui::data::Services;
use qaq_bx_gpui::models::VideoItem;
use qaq_bx_gpui::prefs::PrefsStore;
use qaq_bx_gpui::state::covers::{Cover, Covers};
use qaq_bx_gpui::ui::shell::{NavTab, Shell};
use qaq_bx_gpui::ui::widgets;

/// 打开一个 1280×840 的测试窗口，内容和生产完全一致（`gpui_kit::open_window` + Root）。
fn open_window<V: Render>(
    cx: &mut TestAppContext,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
) -> (WindowHandle<Root>, Entity<V>) {
    cx.update(|cx| {
        let bounds = Bounds {
            origin: Point::default(),
            size: Size {
                width: px(1280.),
                height: px(840.),
            },
        };
        let (window, content) = gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            cx,
            build,
        )
        .expect("打开测试窗口");
        (window.downcast::<Root>().expect("Root"), content)
    })
}

fn isolated_dir() -> tempfile::TempDir {
    tempfile::tempdir().expect("tempdir")
}

#[gpui_kit::test]
fn shell_renders_every_tab(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        // 组件展厅页读 Ely Theme 全局；与生产 app.rs 的 ely_core::init 对齐
        // （测试无资产源，只装主题，字体回落测试平台默认）。
        ely_core::theme::Theme::init(cx);
    });
    let dir = isolated_dir();
    let data = dir.path().to_path_buf();
    let prefs_path = dir.path().join("prefs.json");

    let (handle, shell) = open_window(cx, |window, cx| {
        let services = Services::new(&data).expect("services");
        let prefs = PrefsStore::new(prefs_path);
        cx.new(|cx| Shell::new(services, prefs, window, cx))
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        for tab in NavTab::ALL {
            shell.update(cx, |shell, cx| shell.navigate(tab, cx));
            // 每个页面渲染两次：一次填充布局，一次走「已测量」路径。
            window.render_frame(cx);
            window.render_frame(cx);
        }
    })
    .expect("渲染 Shell 失败");
}

#[gpui_kit::test]
fn video_card_renders_with_placeholder_cover(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        // 卡片角标用 Ely DurationText（读 Ely Theme 全局）。
        ely_core::theme::Theme::init(cx);
    });
    let dir = isolated_dir();
    let data = dir.path().to_path_buf();

    struct CardHost {
        covers: Entity<Covers>,
        item: VideoItem,
    }

    impl Render for CardHost {
        fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let cover = self
                .covers
                .update(cx, |covers, cx| covers.get(&self.item.cover, cx));
            assert!(matches!(cover, Cover::Loading | Cover::Failed));
            div().p(px(16.)).child(widgets::VideoCard::new(
                self.item.clone(),
                Cover::Failed,
                px(320.),
            ))
        }
    }

    let (handle, _host) = open_window(cx, |_window, cx| {
        let services = Services::new(&data).expect("services");
        let covers = cx.new(|_| Covers::new(&services));
        cx.new(|_| CardHost {
            covers,
            item: VideoItem {
                bvid: "BV1xx411c7mD".into(),
                aid: 1,
                cid: 2,
                title: "一个足够长的标题用来验证两行截断不会崩".into(),
                author: "测试 UP".into(),
                cover: String::new(),
                duration_secs: 3_725,
                play_count: 123_456,
                danmaku_count: 789,
                pubdate: 1_700_000_000,
                badge: None,
            },
        })
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("渲染视频卡失败");
}

#[gpui_kit::test]
fn detail_page_renders_while_offline(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        // 详情页空态/错误条已换 Ely 组件（EmptyState/InlineMessage）。
        ely_core::theme::Theme::init(cx);
    });
    let dir = isolated_dir();
    let data = dir.path().to_path_buf();
    let prefs_path = dir.path().join("prefs.json");

    use qaq_bx_gpui::state::settings::Settings;
    use qaq_bx_gpui::ui::detail::DetailPage;

    let (handle, _page) = open_window(cx, |window, cx| {
        let services = Services::new(&data).expect("services");
        let covers = cx.new(|_| Covers::new(&services));
        let settings = cx.new(|_| Settings::new(PrefsStore::new(prefs_path)));
        let seed = VideoItem {
            bvid: "BV1GJ411x7h7".into(),
            aid: 11,
            cid: 22,
            title: "离线渲染".into(),
            author: "UP".into(),
            cover: String::new(),
            duration_secs: 60,
            play_count: 1,
            danmaku_count: 1,
            pubdate: 0,
            badge: None,
        };
        cx.new(|cx| DetailPage::new(services, covers, settings, seed, window, cx))
    });

    cx.update_window(handle.into(), |_, window, cx| {
        // 网络请求在后台进行；这里只要求「渲染不 panic」。
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("渲染详情页失败");
}

/// 换肤必须把品牌色注进 Ely 的 per-mode custom palette（Badge Accent 的色源）。
#[gpui_kit::test]
fn apply_projects_brand_palette_into_ely(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        ely_core::theme::Theme::init(cx);

        use qaq_bx_gpui::prefs::Palette;
        use qaq_bx_gpui::theme;

        theme::apply(cx, Palette::Dark);
        let ely = ely_core::theme::ActiveTheme::theme(cx);
        assert!(ely.is_dark());
        // palette() 读的是注入的 custom 目标态，不依赖异步 fade 走没走完。
        assert_eq!(ely.palette().accent, theme::pink());

        theme::apply(cx, Palette::Light);
        let ely = ely_core::theme::ActiveTheme::theme(cx);
        assert!(!ely.is_dark());
        assert_eq!(ely.palette().accent, theme::pink());
    });
}

/// overlays 宿主：退出确认对话框（窗口级）与 Toast 都从 Shell 顶层渲染。
#[gpui_kit::test]
fn shell_renders_confirm_logout_and_toasts(cx: &mut TestAppContext) {
    use ely_core::primitives::Severity;
    use gpui_kit::test::TestWindowExt as _;

    cx.update(|cx| {
        gpui_kit::init(cx);
        // Shell 渲染 Ely ConfirmDialog/Toast（读 Ely Theme 全局）。
        ely_core::theme::Theme::init(cx);
    });

    let dir = isolated_dir();
    let data = dir.path().to_path_buf();
    let prefs_path = dir.path().join("prefs.json");

    let (handle, shell) = open_window(cx, |window, cx| {
        let services = Services::new(&data).expect("services");
        let prefs = PrefsStore::new(prefs_path);
        cx.new(|cx| Shell::new(services, prefs, window, cx))
    });

    // Toast 总线由 Shell::new 装配；发一条后 viewport 必须渲染出卡片。
    cx.update(|cx| {
        qaq_bx_gpui::ui::notify::notify(cx, "冒烟 Toast", Severity::Info);
    });

    // 退出登录是破坏性操作：确认对话框状态翻转后应出现在窗口层。
    shell.update(cx, |shell, cx| shell.request_logout_confirm(cx));

    cx.update_window(handle.into(), |_, window, cx| {
        // Ely overlay 组件没有 test_support 热区可断言（坑：observation 只认
        // 显式注册的元素）；对话框/Toast 的 anchored + 焦点接管 + 动作行构建
        // 路径真实执行以「渲染两帧不 panic」为准，观感交真机验收。
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("渲染 Shell overlays 失败");
}
