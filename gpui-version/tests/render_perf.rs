//! 动画动效的**理论渲染 p99 基准**。
//!
//! 原理：headless 测试平台没有 GPU 合成器，但 `render_frame` 会真实走完
//! layout + paint 全管线；动画由测试调度器的**虚拟时钟**逐帧推进
//! （每帧 `advance_clock(16ms)` ≈ 60fps 帧间隔），因此动画组件每一帧
//! 都在真实重排重绘，不是同一帧的重复测量。
//!
//! 「理论」的含义：本机数据是 CPU 软件光栅的上界代理——真机 GPU 合成只会
//! 更快，所以 p99 超标必然超标、p99 达标真机大概率达标。护栏默认宽松
//! （180ms，防病态回归），`QAQ_BX_PERF_BUDGET_MS=16.7` 可切换成 60fps
//! 严格预算做 release 基准。
//!
//! 输出：每例打印 n / mean / p50 / p95 / p99 / max，供 Update 文档留档。

use std::time::{Duration, Instant};

use gpui::Styled as _;
use gpui_kit::prelude::*;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{Context, Entity, Render, TestAppContext, Window, div, px};

use qaq_bx_gpui::models::VideoItem;
use qaq_bx_gpui::state::covers::{Cover, Covers};
use qaq_bx_gpui::ui::ely_showcase::ShowcasePage;

/// 每帧推进的虚拟时钟步长（≈60fps）。
const STEP: Duration = Duration::from_millis(16);
/// 预热帧数（不计入统计：首帧含字体/资产冷路径）。
const WARMUP: usize = 3;

fn isolated_dir() -> tempfile::TempDir {
    tempfile::tempdir().expect("tempdir")
}

/// 分位数（微秒整数域，排序取上分位）。
fn percentile(samples: &[Duration], p: f64) -> Duration {
    assert!(!samples.is_empty(), "no samples");
    let mut micros: Vec<u128> = samples.iter().map(|d| d.as_micros()).collect();
    micros.sort_unstable();
    let rank = ((p / 100.0) * samples.len() as f64).ceil() as usize;
    let idx = rank.clamp(1, samples.len()) - 1;
    Duration::from_micros(u64::try_from(micros[idx]).unwrap_or(u64::MAX))
}

/// 当前生效的 p99 预算（毫秒）。默认 180ms 宽松护栏。
fn budget_ms() -> f64 {
    std::env::var("QAQ_BX_PERF_BUDGET_MS")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(180.0)
}

/// 打印统计并对 p99 断言护栏。
fn report_and_guard(name: &str, samples: &[Duration]) {
    let mean = samples.iter().sum::<Duration>() / samples.len() as u32;
    let p50 = percentile(samples, 50.0);
    let p95 = percentile(samples, 95.0);
    let p99 = percentile(samples, 99.0);
    let max = samples.iter().max().copied().unwrap_or_default();
    println!(
        "[perf] {name}: n={} mean={:.1}ms p50={:.1}ms p95={:.1}ms p99={:.1}ms max={:.1}ms",
        samples.len(),
        mean.as_secs_f64() * 1e3,
        p50.as_secs_f64() * 1e3,
        p95.as_secs_f64() * 1e3,
        p99.as_secs_f64() * 1e3,
        max.as_secs_f64() * 1e3,
    );
    let budget = budget_ms();
    let p99_ms = p99.as_secs_f64() * 1e3;
    assert!(
        p99_ms <= budget,
        "[perf] {name} p99 {p99_ms:.1}ms 超过预算 {budget}ms（可用 QAQ_BX_PERF_BUDGET_MS 调整）",
    );
}

fn init_test_app(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        // 展厅组件读 Ely Theme 全局；这里只装主题不装字体（headless 无资产源，
        // ely_core::init 会因缺资产 bail，字体回落到测试平台默认）。
        ely_core::theme::Theme::init(cx);
    });
}

// ── 1. 展厅整页（全部动效同屏）─────────────────────────────────

#[gpui_kit::test]
fn perf_showcase_full_page_animations(cx: &mut TestAppContext) {
    init_test_app(cx);
    let (_view, visual) = cx.add_window_view(|_, _| ShowcasePage::new());

    let mut samples = Vec::with_capacity(200);
    for frame in 0..200 + WARMUP {
        // 虚拟时钟推进 → Ely 动画组件的 Animation 拿到新的 t，真正重画。
        visual.executor().advance_clock(STEP);
        let t0 = Instant::now();
        visual.update(|window, cx| window.render_frame(cx));
        if frame >= WARMUP {
            samples.push(t0.elapsed());
        }
    }
    report_and_guard("showcase_full_page", &samples);
}

// ── 2. 六种 Spinner 隔离基准 ───────────────────────────────────

struct ElySpinnerHost;

impl Render for ElySpinnerHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        use ely_core::motion::{Spinner, SpinnerStyle};
        div()
            .id("perf-ely-spinners")
            .flex()
            .flex_wrap()
            .gap(px(16.))
            .p(px(24.))
            .child(Spinner::new("perf-spin-ring"))
            .child(Spinner::new("perf-spin-dots").style(SpinnerStyle::Dots))
            .child(Spinner::new("perf-spin-bars").style(SpinnerStyle::Bars))
            .child(Spinner::new("perf-spin-pulse").style(SpinnerStyle::Pulse))
            .child(Spinner::new("perf-spin-orbit").style(SpinnerStyle::Orbit))
            .child(Spinner::new("perf-spin-wave").style(SpinnerStyle::Wave))
    }
}

#[gpui_kit::test]
fn perf_spinner_six_styles(cx: &mut TestAppContext) {
    init_test_app(cx);
    let (_view, visual) = cx.add_window_view(|_, _| ElySpinnerHost);

    let mut samples = Vec::with_capacity(200);
    for frame in 0..200 + WARMUP {
        visual.executor().advance_clock(STEP);
        let t0 = Instant::now();
        visual.update(|window, cx| window.render_frame(cx));
        if frame >= WARMUP {
            samples.push(t0.elapsed());
        }
    }
    report_and_guard("spinner_six_styles", &samples);
}

// ── 3. 彩带粒子（最重动效）────────────────────────────────────

struct ConfettiHost;

impl Render for ConfettiHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("perf-confetti-host")
            .size_full()
            .child(ely_core::motion::Confetti::new("perf-confetti", 3))
    }
}

#[gpui_kit::test]
fn perf_confetti_burst(cx: &mut TestAppContext) {
    init_test_app(cx);
    let (_view, visual) = cx.add_window_view(|_, _| ConfettiHost);

    let mut samples = Vec::with_capacity(200);
    for frame in 0..200 + WARMUP {
        visual.executor().advance_clock(STEP);
        let t0 = Instant::now();
        visual.update(|window, cx| window.render_frame(cx));
        if frame >= WARMUP {
            samples.push(t0.elapsed());
        }
    }
    report_and_guard("confetti_burst", &samples);
}

// ── 4. 首页 24 卡网格（静态回归护栏）──────────────────────────

struct GridHost {
    _services: std::sync::Arc<qaq_bx_gpui::data::Services>,
    covers: Entity<Covers>,
    items: Vec<VideoItem>,
}

impl Render for GridHost {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let grid = div().flex().flex_wrap().gap(px(16.));
        let mut grid = grid;
        for item in &self.items {
            let covers = self.covers.clone();
            let cover = covers.update(cx, |covers, _cx| covers.get(&item.cover, _cx));
            assert!(matches!(cover, Cover::Loading | Cover::Failed));
            grid = grid.child(qaq_bx_gpui::ui::widgets::VideoCard::new(
                item.clone(),
                Cover::Failed,
                px(280.),
            ));
        }
        div().id("perf-grid-host").p(px(16.)).child(grid)
    }
}

fn grid_items() -> Vec<VideoItem> {
    (0..24)
        .map(|i| VideoItem {
            bvid: format!("BV1perf{i:04}"),
            aid: i,
            cid: i * 10,
            title: format!("性能基准视频第 {i} 号：一个足够长需要两行截断的标题"),
            author: "基准 UP".into(),
            cover: String::new(),
            duration_secs: (600 + i * 37) as i64,
            play_count: 10_000 + i,
            danmaku_count: 100 + i,
            pubdate: 1_700_000_000 + i as i64 * 3600,
            badge: None,
        })
        .collect()
}

#[gpui_kit::test]
fn perf_home_grid_24_cards(cx: &mut TestAppContext) {
    init_test_app(cx);
    let dir = isolated_dir();
    let data = dir.path().to_path_buf();
    let (_view, visual) = cx.add_window_view(|_, cx| {
        let services = qaq_bx_gpui::data::Services::new(&data).expect("services");
        let covers = cx.new(|_| Covers::new(&services));
        GridHost {
            _services: services,
            covers,
            items: grid_items(),
        }
    });

    // 静态页不推进时钟：测的是纯布局+绘制的回归护栏。
    let mut samples = Vec::with_capacity(100);
    for frame in 0..100 + WARMUP {
        let t0 = Instant::now();
        visual.update(|window, cx| window.render_frame(cx));
        if frame >= WARMUP {
            samples.push(t0.elapsed());
        }
    }
    report_and_guard("home_grid_24_cards", &samples);
}

// ── 5. 展厅交互点击测试（宪法 #4：自动化点击）─────────────────

#[gpui_kit::test]
fn showcase_switch_click_toggles_state(cx: &mut TestAppContext) {
    init_test_app(cx);
    let (view, visual) = cx.add_window_view(|_, _| ShowcasePage::new());
    visual.update(|window, cx| window.render_frame(cx));

    let before = view.read_with(&*visual, |page, _| page.switch_on());
    visual.update(|window, cx| window.click("showcase-switch-zone", cx));
    visual.update(|window, cx| window.render_frame(cx));
    let after = view.read_with(&*visual, |page, _| page.switch_on());

    assert_ne!(before, after, "点击 Switch 后状态必须翻转");
}
