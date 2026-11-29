//! 可信主机视图：把 `trusted_hosts` 那一整张表铺在左侧侧边栏里。
//!
//! 这一屏原先是独立窗口。用户会在这里翻列表、对着终端里刚连的机器核指纹、
//! 逐条删除；侧边栏正好容得下一列记录，也省掉一次"切窗口"的动作。
//! 入口在活动栏的导航条目以及 `OpenTrustedHosts` 动作上。
//!
//! 版式：
//!
//! | 段 | 内容 |
//! | --- | --- |
//! | 标题行 | 视图图标、名称、刷新、收起（与其它侧边栏视图共用骨架） |
//! | 主体 | 一列主机记录，每行两块：地址 + 算法徽章 / 指纹 + 时间；行尾删除按钮（二次确认） |
//!
//! 数据流：挂载时异步拉一次，标题行刷新按钮再拉一次；
//! 删除走服务层落库，成功后重新拉列表。

use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Render, SharedString,
    Styled as _, Window, div, px,
};

use crate::{
    service::TrustedHostService,
    trusted_host::TrustedHost,
    ui::{
        theme::{AppIcon, palette},
        views::{GUTTER, SidebarView, collapse_button, view_header},
    },
};
use rust_i18n::t;

/// 一行的最小高度，给两行字留呼吸。
const ROW_MIN_HEIGHT: Pixels = px(72.);

/// 侧边栏视图收起事件，和别的侧边栏视图同构。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrustedHostsEvent {
    Collapse,
}

pub struct TrustedHostsView {
    service: TrustedHostService,
    hosts: Vec<TrustedHost>,
    loading: bool,
    /// 正在等待二次确认的那条记录 id（`None` 表示没有）。
    confirming: Option<SharedString>,
    focus_handle: FocusHandle,
}

impl TrustedHostsView {
    pub fn new(service: TrustedHostService, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let this = Self {
            service,
            hosts: Vec::new(),
            loading: true,
            confirming: None,
            focus_handle: cx.focus_handle(),
        };
        // 挂载时就拉一次列表；`spawn_reload` 内部会 notify。
        let entity = cx.entity().clone();
        window.defer(cx, move |window, cx| {
            Self::spawn_reload(entity, window, cx);
        });
        this
    }

    /// 派一次异步加载。给挂载时与"点刷新按钮"两条路共用。
    fn spawn_reload(entity: Entity<Self>, window: &mut Window, cx: &mut App) {
        let service = entity.read(cx).service.clone();
        window
            .spawn(cx, async move |cx| {
                let result = service.load_all().await.unwrap_or_default();
                let _ = entity.update(cx, |this: &mut Self, cx| {
                    this.hosts = result;
                    this.loading = false;
                    this.confirming = None;
                    cx.notify();
                });
            })
            .detach();
    }

    fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.loading = true;
        self.confirming = None;
        cx.notify();
        let entity = cx.entity().clone();
        Self::spawn_reload(entity, window, cx);
    }

    /// 落库删除，然后重新拉一遍列表（不指望本地 splice —— 服务层是唯一真源）。
    fn delete_host(&mut self, id: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let service = self.service.clone();
        let id = id.to_string();
        let entity = cx.entity().clone();
        self.confirming = None;
        cx.notify();
        window
            .spawn(cx, async move |cx| {
                service.delete(&id).await.ok();
                let list = service.load_all().await.unwrap_or_default();
                let _ = entity.update(cx, |this: &mut Self, cx| {
                    this.hosts = list;
                    cx.notify();
                });
            })
            .detach();
    }

    /// 标题行：视图名 + 刷新 + 收起。
    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity().clone();
        let reload_tip = SharedString::from(t!("trusted_hosts.reload_tooltip"));

        view_header(SidebarView::Trusted, cx)
            .child(
                Button::new("trusted-hosts-reload")
                    .ghost()
                    .xsmall()
                    .icon(
                        Icon::new(AppIcon::RefreshCw)
                            .with_size(px(14.))
                            .text_color(palette::idle(cx)),
                    )
                    .tooltip(reload_tip.clone())
                    .accessibility_id(reload_tip)
                    .on_click(move |_, window, app| {
                        let entity = entity.clone();
                        entity.update(app, |this, cx| {
                            this.reload(window, cx);
                        });
                    }),
            )
            .child(
                collapse_button()
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(TrustedHostsEvent::Collapse))),
            )
    }

    /// 主体：可滚动的一列主机记录；空态另有画法。
    fn render_body(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if self.loading {
            let muted = cx.theme().muted_foreground;
            return v_flex()
                .flex_1()
                .min_h_0()
                .w_full()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child(SharedString::from(t!("trusted_hosts.loading"))),
                )
                .into_any_element();
        }

        if self.hosts.is_empty() {
            return self.render_empty(cx);
        }

        // 把主题值与实体句柄一次性搬到本地，让 render_row 只吃 owned 的东西 ——
        // 这样 map 闭包不会把 `&mut Context<Self>` 借给返回值，后续继续用 cx 就没冲突。
        let theme = RowTheme::capture(cx);
        let entity = cx.entity().clone();
        let confirming = self.confirming.clone();
        let rows: Vec<AnyElement> = self
            .hosts
            .iter()
            .cloned()
            .enumerate()
            .map(|(ix, host)| render_row(host, ix, confirming.clone(), &entity, &theme))
            .collect();

        let outer_border = cx.theme().border;
        let outer_bg = cx.theme().background;
        let outer_radius = cx.theme().radius;

        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .px(GUTTER)
            .py_2()
            .child(
                v_flex()
                    .w_full()
                    .h_full()
                    .overflow_y_scrollbar()
                    .rounded(outer_radius)
                    .border_1()
                    .border_color(outer_border)
                    .bg(outer_bg)
                    .children(rows),
            )
            .into_any_element()
    }

    /// 一条都没有时的空态：整块居中，图标 + 一句话 + 一句解释。
    fn render_empty(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let border = cx.theme().border;
        let radius = cx.theme().radius;
        let muted = cx.theme().muted_foreground;
        let foreground = cx.theme().foreground;
        let recessed = palette::recessed(cx);
        let idle = palette::idle(cx);
        v_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .items_center()
            .justify_center()
            .gap_2()
            .child(
                div()
                    .size(px(56.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(radius)
                    .bg(recessed)
                    .border_1()
                    .border_color(border)
                    .text_color(idle)
                    .child(Icon::new(AppIcon::ShieldCheck).with_size(px(26.))),
            )
            .child(
                div()
                    .text_sm()
                    .font_semibold()
                    .text_color(foreground)
                    .child(SharedString::from(t!("trusted_hosts.empty_title"))),
            )
            .child(
                div()
                    .text_xs()
                    .text_center()
                    .text_color(muted)
                    .child(SharedString::from(t!("trusted_hosts.empty"))),
            )
            .into_any_element()
    }
}

/// 一行渲染所需的一切"从 `cx` 里搬出来的"值。
///
/// 抽出来的目的是让 `render_row` 完全不吃 `&mut Context`：元素返回值因此
/// 与 `cx` 的借用无关，`.map(...).collect()` 之后还能继续 `cx.theme()`。
#[allow(dead_code)]
struct RowTheme {
    border: Hsla,
    background: Hsla,
    foreground: Hsla,
    muted: Hsla,
    muted_foreground: Hsla,
    mono_family: SharedString,
    radius: Pixels,
    green: Hsla,
    danger: Hsla,
    recessed: Hsla,
}

impl RowTheme {
    fn capture(cx: &App) -> Self {
        Self {
            border: cx.theme().border,
            background: cx.theme().background,
            foreground: cx.theme().foreground,
            muted: cx.theme().muted,
            muted_foreground: cx.theme().muted_foreground,
            mono_family: cx.theme().mono_font_family.clone(),
            radius: cx.theme().radius,
            green: palette::green(),
            danger: cx.theme().danger,
            recessed: palette::recessed(cx),
        }
    }
}

/// 画一条主机记录。`ix` 是给按钮元素 id 用的。
fn render_row(
    host: TrustedHost,
    ix: usize,
    confirming: Option<SharedString>,
    entity: &Entity<TrustedHostsView>,
    theme: &RowTheme,
) -> AnyElement {
    let is_confirming = confirming.as_ref() == Some(&host.id);
    let id_for_delete = host.id.clone();
    let id_for_cancel = host.id.clone();
    let id_for_confirm = host.id.clone();
    let entity_for_delete = entity.clone();
    let entity_for_cancel = entity.clone();
    let entity_for_confirm = entity.clone();

    v_flex()
        .id(("trusted-hosts-row", ix))
        .w_full()
        .min_h(ROW_MIN_HEIGHT)
        .px_3()
        .py_2()
        .gap(px(4.))
        .border_b_1()
        .border_color(theme.border)
        .bg(theme.background)
        // 上半：地址 + 算法徽章 + 右侧动作按钮
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .min_w_0()
                        .flex_1()
                        .overflow_hidden()
                        .child(
                            Icon::new(AppIcon::Server)
                                .with_size(px(14.))
                                .flex_shrink_0()
                                .text_color(theme.green),
                        )
                        .child(
                            div()
                                .font_family(theme.mono_family.clone())
                                .text_sm()
                                .text_color(theme.foreground)
                                .truncate()
                                .child(format!("{}:{}", host.hostname, host.port)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .px_1p5()
                                .py_0p5()
                                .flex_none()
                                .rounded(px(3.))
                                .bg(theme.recessed)
                                .border_1()
                                .border_color(theme.border)
                                .text_color(theme.muted_foreground)
                                .child(host.key_type.clone()),
                        ),
                )
                .child(render_row_actions(
                    is_confirming,
                    ix,
                    id_for_delete,
                    id_for_cancel,
                    id_for_confirm,
                    entity_for_delete,
                    entity_for_cancel,
                    entity_for_confirm,
                    theme,
                )),
        )
        // 下半：侧栏比原来的窗口窄，指纹单独占一行，时间另起一行，
        // 否则两串时间会把指纹挤到只剩几个字符。
        .child(
            div()
                .w_full()
                .pl(px(22.))
                .truncate()
                .text_xs()
                .font_family(theme.mono_family.clone())
                .text_color(theme.muted_foreground)
                .child(host.fingerprint.clone()),
        )
        .child(
            h_flex()
                .w_full()
                .pl(px(22.))
                .gap_3()
                .flex_none()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(render_time_pair(
                    t!("trusted_hosts.added_at"),
                    &host.created_at,
                ))
                .child(render_time_pair(
                    t!("trusted_hosts.last_seen"),
                    &host.last_seen,
                )),
        )
        .into_any_element()
}

fn render_row_actions(
    is_confirming: bool,
    ix: usize,
    delete_id: SharedString,
    cancel_id: SharedString,
    confirm_id: SharedString,
    delete_entity: Entity<TrustedHostsView>,
    cancel_entity: Entity<TrustedHostsView>,
    confirm_entity: Entity<TrustedHostsView>,
    theme: &RowTheme,
) -> AnyElement {
    if is_confirming {
        h_flex()
            .gap_1()
            .flex_none()
            .items_center()
            .child(
                Button::new(("th-cancel", ix))
                    .xsmall()
                    .ghost()
                    .label(t!("trusted_hosts.cancel"))
                    .on_click(move |_, _, app| {
                        let id = cancel_id.clone();
                        cancel_entity.update(app, move |this, cx| {
                            if this.confirming.as_ref() == Some(&id) {
                                this.confirming = None;
                            }
                            cx.notify();
                        });
                    }),
            )
            .child(
                Button::new(("th-confirm", ix))
                    .xsmall()
                    .danger()
                    .label(t!("trusted_hosts.confirm_delete"))
                    .on_click(move |_, window, app| {
                        let id = confirm_id.clone();
                        confirm_entity.update(app, move |this, cx| {
                            this.delete_host(&id, window, cx);
                        });
                    }),
            )
            .into_any_element()
    } else {
        h_flex()
            .gap_1()
            .flex_none()
            .items_center()
            .child(
                Button::new(("th-delete", ix))
                    .xsmall()
                    .ghost()
                    .icon(
                        Icon::new(AppIcon::Trash)
                            .with_size(px(13.))
                            .text_color(theme.muted_foreground),
                    )
                    .tooltip(t!("trusted_hosts.delete_tooltip"))
                    .on_click(move |_, _, app| {
                        let id = delete_id.clone();
                        delete_entity.update(app, move |this, cx| {
                            this.confirming = Some(id.clone());
                            cx.notify();
                        });
                    }),
            )
            .into_any_element()
    }
}

/// `建档：2025-…` 那一小对（标签 + 值）。
fn render_time_pair(
    label: std::borrow::Cow<'static, str>,
    value: &SharedString,
) -> impl IntoElement {
    h_flex()
        .gap_1()
        .items_baseline()
        .child(div().child(SharedString::from(label)))
        .child(div().child(value.clone()))
}

impl EventEmitter<TrustedHostsEvent> for TrustedHostsView {}

impl Focusable for TrustedHostsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for TrustedHostsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("trusted-hosts-view")
            .track_focus(&self.focus_handle)
            .relative()
            .size_full()
            .v_flex()
            .bg(cx.theme().sidebar)
            .text_color(cx.theme().sidebar_foreground)
            .child(self.render_header(cx))
            .child(self.render_body(cx))
    }
}
