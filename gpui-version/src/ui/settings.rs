//! 设置页：外观 / 播放 / 首页 / 关于。
//!
//! 只读写 [`crate::state::settings::Settings`]，不直接碰文件；持久化与广播
//! 由状态层负责。

use ely_core::forms::{Choice, ChoiceChips, Switch};
use gpui::{
    AnyElement, Context, Entity, FontWeight, IntoElement, ParentElement, Render, SharedString,
    Styled, Window, div, px,
};
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::*;
use gpui_kit_assets::IconName as KitIcon;

use crate::brand;
use crate::prefs::{HomeTab, Palette, QualityCap};
use crate::state::settings::Settings;
use crate::theme;
use crate::ui::widgets;

/// 设置页。
pub struct SettingsPage {
    settings: Entity<Settings>,
    player_input: Entity<InputState>,
}

/// 按标签反查清晰度上限（ChoiceChips 的 value 存的是标签）。
fn quality_cap_from(value: &str) -> Option<QualityCap> {
    QualityCap::ALL.iter().copied().find(|c| c.label() == value)
}

/// 按标签反查首页默认分栏。
fn home_tab_from(value: &str) -> Option<HomeTab> {
    HomeTab::ALL.iter().copied().find(|t| t.label() == value)
}

impl SettingsPage {
    pub fn new(settings: Entity<Settings>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let current = settings.read(cx).prefs().player_cmd.clone();
        let player_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("mpv --referrer=https://www.bilibili.com {url}")
                .default_value(current)
        });
        Self {
            settings,
            player_input,
        }
    }

    fn row(&self, label: impl Into<SharedString>, control: AnyElement) -> AnyElement {
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(16.))
            .py(px(8.))
            .child(div().text_size(theme::BODY).child(label.into()))
            .child(control)
            .into_any_element()
    }

    fn appearance(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let current = self.settings.read(cx).palette();
        let settings = self.settings.clone();
        self.row(
            "配色",
            ChoiceChips::new(
                "theme-palette",
                [
                    Choice::new(Palette::Light.label(), Palette::Light.label()),
                    Choice::new(Palette::Dark.label(), Palette::Dark.label()),
                ],
            )
            .selected([current.label()])
            .on_change(move |values, _, cx| {
                // 单选 chips：点中谁 values 里就只剩谁。
                let Some(value) = values.first() else {
                    return;
                };
                let palette = if value == Palette::Dark.label() {
                    Palette::Dark
                } else {
                    Palette::Light
                };
                settings.update(cx, |s, cx| s.mutate(cx, |p| p.palette = palette));
            })
            .into_any_element(),
        )
    }

    fn playback(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let current = self.settings.read(cx).quality();
        let settings = self.settings.clone();
        let quality = ChoiceChips::new(
            "quality-cap",
            QualityCap::ALL
                .iter()
                .map(|cap| Choice::new(cap.label(), cap.label()))
                .collect::<Vec<_>>(),
        )
        .selected([current.label()])
        .on_change(move |values, _, cx| {
            if let Some(cap) = values.first().and_then(|v| quality_cap_from(&**v)) {
                settings.update(cx, |s, cx| s.mutate(cx, |p| p.quality = cap));
            }
        });

        let autoplay = self.settings.read(cx).prefs().autoplay;
        let settings = self.settings.clone();
        let autoplay_switch = Switch::new("autoplay", autoplay).on_change(move |on, _, cx| {
            settings.update(cx, |s, cx| s.mutate(cx, |p| p.autoplay = on));
        });

        div()
            .flex()
            .flex_col()
            .child(self.row("清晰度上限", quality.into_any_element()))
            .child(self.row("自动起播", autoplay_switch.into_any_element()))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .py(px(8.))
                    .child(
                        div()
                            .text_size(theme::BODY)
                            .child("播放器命令（{url} / {audio} / {title} 为占位符）"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(
                                div()
                                    .flex_1()
                                    .child(Input::new(&self.player_input).id("player-cmd")),
                            )
                            .child(
                                Button::new("save-player")
                                    .label("保存")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let value = this.player_input.read(cx).value().to_string();
                                        this.settings.update(cx, |s, cx| {
                                            s.mutate(cx, |p| p.player_cmd = value)
                                        });
                                        crate::ui::notify::notify(
                                            cx,
                                            "播放器命令已保存",
                                            ely_core::primitives::Severity::Success,
                                        );
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .text_size(theme::CAPTION)
                            .text_color(theme::muted(cx))
                            .child("默认调用 mpv：DASH 是分离音视频轨，--audio-file 负责音轨。"),
                    ),
            )
            .into_any_element()
    }

    fn home_section(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let current = self.settings.read(cx).default_tab();
        let settings = self.settings.clone();
        let chips = ChoiceChips::new(
            "default-tab",
            HomeTab::ALL
                .iter()
                .map(|tab| Choice::new(tab.label(), tab.label()))
                .collect::<Vec<_>>(),
        )
        .selected([current.label()])
        .on_change(move |values, _, cx| {
            if let Some(tab) = values.first().and_then(|v| home_tab_from(&**v)) {
                settings.update(cx, |s, cx| s.mutate(cx, |p| p.default_tab = tab));
            }
        });
        self.row("首页默认分栏", chips.into_any_element())
    }

    fn about(&self, cx: &Context<Self>) -> AnyElement {
        let muted = theme::muted(cx);
        let dir = crate::paths::data_dir();
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        gpui_kit::component::Icon::new(KitIcon::Tv)
                            .w(px(20.))
                            .h(px(20.))
                            .text_color(theme::pink()),
                    )
                    .child(
                        div()
                            .text_size(theme::TITLE)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("{} {} (GPUI)", brand::APP_NAME, brand::VERSION)),
                    ),
            )
            .child(
                div()
                    .text_size(theme::CAPTION)
                    .text_color(muted)
                    .child(format!("数据目录：{}", dir.display())),
            )
            .child(
                div()
                    .text_size(theme::CAPTION)
                    .text_color(muted)
                    .child("非官方客户端，与哔哩哔哩无隶属关系；接口口径来自本仓 api/openapi。"),
            )
            .into_any_element()
    }
}

impl Render for SettingsPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let card_bg = theme::card_bg(cx);
        let card = |inner: AnyElement| -> AnyElement {
            div()
                .flex()
                .flex_col()
                .p(px(16.))
                .rounded(px(12.))
                .bg(card_bg)
                .child(inner)
                .into_any_element()
        };

        let appearance = self.appearance(cx);
        let playback = self.playback(cx);
        let home = self.home_section(cx);
        let about = self.about(cx);

        div()
            .id("settings-scroll")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(widgets::section_title("设置"))
            .child(card(
                div()
                    .flex()
                    .flex_col()
                    .child(widgets::section_title("外观"))
                    .child(appearance)
                    .into_any_element(),
            ))
            .child(card(
                div()
                    .flex()
                    .flex_col()
                    .child(widgets::section_title("播放"))
                    .child(playback)
                    .into_any_element(),
            ))
            .child(card(
                div()
                    .flex()
                    .flex_col()
                    .child(widgets::section_title("首页"))
                    .child(home)
                    .into_any_element(),
            ))
            .child(card(about))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prefs::PrefsStore;
    use gpui_kit::TestSupportExt as _;
    use gpui_kit::base::Root;
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{Bounds, Point, Size, TestAppContext, WindowBounds, WindowOptions};

    #[test]
    fn quality_cap_lookup_by_label() {
        for cap in QualityCap::ALL {
            assert_eq!(quality_cap_from(cap.label()), Some(cap));
        }
        assert_eq!(quality_cap_from("8K 不存在"), None);
    }

    #[test]
    fn home_tab_lookup_by_label() {
        for tab in HomeTab::ALL {
            assert_eq!(home_tab_from(tab.label()), Some(tab));
        }
        assert_eq!(home_tab_from("不存在"), None);
    }

    /// 自动起播的 Ely Switch：无头点击热区，偏好必须翻转。
    #[gpui_kit::test]
    fn settings_switch_toggles_autoplay(cx: &mut TestAppContext) {
        struct SwitchHost(Entity<Settings>);
        impl Render for SwitchHost {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let on = self.0.read(cx).prefs().autoplay;
                let settings = self.0.clone();
                div()
                    .id("autoplay-zone")
                    .test_support()
                    .w(px(64.))
                    .h(px(28.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        Switch::new("autoplay-switch", on).on_change(move |on, _, cx| {
                            settings.update(cx, |s, cx| s.mutate(cx, |p| p.autoplay = on));
                        }),
                    )
            }
        }

        let dir = tempfile::tempdir().expect("tempdir");
        let prefs_path = dir.path().join("prefs.json");
        let (handle, settings) = cx.update(|cx| {
            gpui_kit::init(cx);
            ely_core::theme::Theme::init(cx);
            let settings = cx.new(|_| Settings::new(PrefsStore::new(prefs_path)));
            let host_settings = settings.clone();
            let bounds = Bounds {
                origin: Point::default(),
                size: Size {
                    width: px(320.),
                    height: px(240.),
                },
            };
            let (window, _content) = gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                cx,
                |_, cx| cx.new(|_| SwitchHost(host_settings)),
            )
            .expect("打开测试窗口");
            (window.downcast::<Root>().expect("Root"), settings)
        });

        let initial = cx.update(|cx| settings.read(cx).prefs().autoplay);
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            window.click("autoplay-zone", cx);
        })
        .expect("点击 Switch 失败");
        let after = cx.update(|cx| settings.read(cx).prefs().autoplay);
        assert_eq!(after, !initial, "点击后 autoplay 必须翻转");
    }
}
