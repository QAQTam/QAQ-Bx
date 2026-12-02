//! 启动装配：数据目录 → 服务 → 主题 → 窗口。
//!
//! 这里不写业务逻辑，只做「按顺序把东西拼起来」，任何一步失败都给出可读错误。

use std::sync::Arc;

use gpui::{
    App, Bounds, TitlebarOptions, WindowBounds, WindowKind, WindowOptions, point, px, size,
};
use gpui_kit::prelude::*;

use crate::assets::AppAssets;
use crate::brand;
use crate::data::Services;
use crate::prefs::PrefsStore;
use crate::theme;
use crate::ui::shell::Shell;

/// 最小日志器：把 `log` 记录打到 stderr（不引 env_logger，少一个依赖）。
struct StderrLogger;

impl log::Log for StderrLogger {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        // zbus 在启动时会刷一屏 D-Bus 握手细节，对使用者没有价值。
        metadata.level() <= log::Level::Info && !metadata.target().starts_with("zbus")
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            eprintln!(
                "[{}] {}: {}",
                record.level(),
                record.target(),
                record.args()
            );
        }
    }

    fn flush(&self) {}
}

fn init_logging() {
    static LOGGER: StderrLogger = StderrLogger;
    let _ = log::set_logger(&LOGGER).map(|()| log::set_max_level(log::LevelFilter::Info));
}

/// 默认窗口尺寸。
const WINDOW_SIZE: (f32, f32) = (1280., 840.);
/// 最小窗口尺寸（再小网格会退化成一列）。
const WINDOW_MIN: (f32, f32) = (900., 600.);

/// 主窗口参数。
fn window_options(palette: crate::prefs::Palette, cx: &mut App) -> WindowOptions {
    let title = format!("{} {}", brand::APP_NAME, brand::VERSION);
    let _ = palette;
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(WINDOW_SIZE.0), px(WINDOW_SIZE.1)),
            cx,
        ))),
        titlebar: Some(TitlebarOptions {
            title: Some(title.into()),
            appears_transparent: false,
            traffic_light_position: Some(point(px(12.), px(12.))),
        }),
        kind: WindowKind::Normal,
        app_id: Some(brand::APP_ID.to_string()),
        is_resizable: true,
        window_min_size: Some(size(px(WINDOW_MIN.0), px(WINDOW_MIN.1))),
        ..Default::default()
    }
}

/// 应用入口（返回 `Err` 表示装配失败，由 main 打印）。
pub fn run() -> anyhow::Result<()> {
    init_logging();
    let data_dir = crate::paths::data_dir();
    crate::paths::ensure_dir(&data_dir);

    let prefs_store = PrefsStore::in_data_dir();
    let palette = prefs_store.load().palette;

    let services = Services::new(&data_dir)?;
    let services_for_window = Arc::clone(&services);

    gpui_kit::application()
        // Ely 组件库自带字体/图标资产，放在自家资产源之前：先查 Ely，回落 AppAssets。
        .with_assets(ely_core::Assets::before(AppAssets))
        .run(move |cx| {
            gpui_kit::init(cx);
            // Ely 组件库（展厅页 + 后续组件替换的地基）。资产缺失只降级记录，
            // 不让启动 panic——展厅页会缺主题，但主功能不受影响。
            if let Err(error) = ely_core::init(cx) {
                log::error!("Ely 组件库初始化失败（展厅页不可用）：{error:#}");
            }
            theme::apply(cx, palette);

            let prefs = prefs_store.clone();
            let services = Arc::clone(&services_for_window);
            gpui_kit::open_window(window_options(palette, cx), cx, |window, cx| {
                cx.new(|cx| Shell::new(services, prefs, window, cx))
            })
            .expect("打开主窗口失败");
        });

    Ok(())
}
