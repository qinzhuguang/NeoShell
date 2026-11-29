//! 欢迎面板：窗口首次打开时中心区的内容，说明从哪里开始工作。

use gpui_kit::component::{
    ActiveTheme as _, IconName, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    dock::{BasePanel, Panel, PanelEvent},
    h_flex,
    v_flex,
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Window, div, img, px,
};
use rust_i18n::t;

pub struct WelcomePanel {
    focus_handle: FocusHandle,
}

/// 欢迎页标题栏上的动作。
pub enum WelcomeEvent {
    Close,
}

impl WelcomePanel {
    pub fn new(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self {
            focus_handle: cx.focus_handle(),
        })
    }
}

impl EventEmitter<PanelEvent> for WelcomePanel {}
impl EventEmitter<WelcomeEvent> for WelcomePanel {}

impl Focusable for WelcomePanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl BasePanel for WelcomePanel {
    fn panel_name(&self) -> &'static str {
        "WelcomePanel"
    }
}

impl Panel for WelcomePanel {
    fn title(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .items_center()
            .gap_1()
            .child(SharedString::from(t!("welcome.title")))
            .child(
                Button::new("welcome-panel-close")
                    .ghost()
                    .xsmall()
                    .icon(IconName::Close)
                    .tooltip(t!("welcome.close"))
                    .accessibility_id(t!("welcome.close"))
                    .on_click(cx.listener(|_, _, _, cx| {
                        // 关闭按钮位于标签标题中，不能让这一下再触发标签选中。
                        cx.stop_propagation();
                        cx.emit(WelcomeEvent::Close);
                    })),
            )
    }
}

impl Render for WelcomePanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .gap_8()
            .bg(cx.theme().background)
            .child(
                v_flex()
                    .items_center()
                    .gap_3()
                    .child(img("app-icon.png").size(px(144.)))
                    .child(div().text_2xl().font_bold().child("WinSSH Pro"))
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(SharedString::from(t!("welcome.tagline"))),
                    ),
            )
    }
}
