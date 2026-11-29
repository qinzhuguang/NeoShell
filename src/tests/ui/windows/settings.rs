use super::*;
use gpui_kit::component::WindowExt as _;

/// 挑过主题之后通用页也要画得通：主题那一行的触发行按当前主题取色、写名字，
/// 那条路只有真的画一遍才走得到。
///
/// 只动进程里那两份缓存（主题名与主题本身），不碰服务层 —— 界面测试不该去开
/// 用户那座真库。
#[gpui_kit::test]
fn the_general_page_draws_with_a_theme_picked(cx: &mut gpui_kit::TestAppContext) {
    let _guard = crate::service::ui_theme::exclusive_for_test();
    cx.update(gpui_kit::init);
    cx.update(|cx| {
        crate::ui::theme::selection::init(cx);
        crate::service::ui_theme::set_global(SharedString::from("Gruvbox Dark"));
        crate::ui::apply_theme_preference(cx);
    });

    let (shell, cx) = cx.add_window_view(SettingsWindow::new);
    shell.update(cx, |shell, cx| shell.set_tab(SettingsTab::General, cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    // 第二帧走的不是同一条路：元素状态、焦点都只有这一帧才读得到。
    cx.update(|window, cx| window.draw(cx).clear(cx));

    assert_eq!(
        crate::service::ui_theme::global().as_ref(),
        "Gruvbox Dark",
        "画一遍不该改掉它"
    );
    assert_eq!(
        cx.read(|cx| cx.theme().theme_name().clone()).as_ref(),
        "Gruvbox Dark",
        "主题本身也不该被画一遍改掉"
    );
}

#[gpui_kit::test]
fn fps_monitor_global_state_sync(cx: &mut gpui_kit::TestAppContext) {
    cx.update(gpui_kit::init);
    let (_shell, cx) = cx.add_window_view(|window, cx| SettingsWindow::new(window, cx));
    cx.update(|_window, cx| assert!(!show_fps_monitor(cx), "默认关闭"));
    cx.update(|window, cx| {
        set_show_fps_monitor(true, Some(window), cx);
        assert!(show_fps_monitor(cx));
    });
    cx.update(|window, cx| {
        set_show_fps_monitor(false, Some(window), cx);
        assert!(!show_fps_monitor(cx));
    });
}

/// 配好代理之后那一页也要画得通：开着的时候多出四格输入框，那几格只有
/// 这一档才走得到，深 builder 链上的错只有真的画一遍才掉得出来。
///
/// 只动进程里那份缓存，不碰服务层 —— 界面测试不该去开用户那座真库。
#[gpui_kit::test]
fn the_proxy_page_draws_with_a_proxy_configured(cx: &mut gpui_kit::TestAppContext) {
    let _guard = proxy::exclusive_for_test();
    proxy::set_global(GlobalProxy {
        enabled: true,
        config: ProxyConfig {
            host: "127.0.0.1".into(),
            port: 1080,
            username: "deploy".into(),
            password: "hunter2".into(),
        },
    });

    cx.update(gpui_kit::init);
    let (shell, cx) = cx.add_window_view(SettingsWindow::new);
    shell.update(cx, |shell, cx| shell.set_tab(SettingsTab::Proxy, cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    // 第二帧走的不是同一条路：元素状态、焦点都只有这一帧才读得到。
    cx.update(|window, cx| window.draw(cx).clear(cx));

    // 四格是照着缓存那一份预填的。
    shell.read_with(cx, |shell, cx| {
        assert_eq!(shell.proxy.host.read(cx).value(), "127.0.0.1");
        assert_eq!(shell.proxy.port.read(cx).value(), "1080");
        assert_eq!(shell.proxy.username.read(cx).value(), "deploy");
        assert_eq!(shell.proxy.password.read(cx).value(), "hunter2");
    });
}

/// 挑过字体之后那一页也要画得通。
///
/// 挑中的那个族名多半不在筛出来的清单里（测试用的文字系统一个字体都
/// 报不出来），[`SettingsWindow::terminal_page`] 得把它补进下拉 ——
/// 那条补齐的路只有真的画一遍才走得到。
///
/// 只动进程里那份缓存，不碰服务层。
#[gpui_kit::test]
fn the_terminal_page_draws_with_a_font_picked(cx: &mut gpui_kit::TestAppContext) {
    let _guard = font::exclusive_for_test();
    font::set_global(TerminalFont {
        family: "JetBrains Mono".into(),
        size: 18.,
    });

    cx.update(gpui_kit::init);
    let (shell, cx) = cx.add_window_view(SettingsWindow::new);
    shell.update(cx, |shell, cx| shell.set_tab(SettingsTab::Terminal, cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    // 第二帧走的不是同一条路：数字输入框的状态只有这一帧才读得到。
    cx.update(|window, cx| window.draw(cx).clear(cx));

    assert_eq!(font::global().family, "JetBrains Mono", "画一遍不该改掉它");
    assert_eq!(font::global().size, 18.);
}

/// 配色选择器画得通，而且画一遍不会动当前选中的方案。方案列表齐全性
/// （每一套都挑得上）由选择器自己的测试盯着（`src/tests/ui/pickers/`）。
#[gpui_kit::test]
fn the_scheme_picker_renders_without_touching_the_global_scheme(cx: &mut gpui_kit::TestAppContext) {
    let _guard = scheme::exclusive_for_test();
    scheme::set_global("gruvbox_dark");

    cx.update(gpui_kit::init);
    let (shell, cx) = cx.add_window_view(SettingsWindow::new);
    shell.update(cx, |shell, cx| shell.set_tab(SettingsTab::Terminal, cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));

    assert_eq!(scheme::global(), "gruvbox_dark", "画一遍不该改掉它");
}

/// 设置窗口得把弹层画出来。
///
/// `window.open_dialog` 只把弹窗记到 `Root` 上，真让它上屏的是窗口第一层
/// 那个 `Root` 自己（0.6.5 起弹层统一由 `Root` 挂，各扇窗的 render 里不再
/// 需要那三句 `Root::render_*_layer`）。漏掉 `Root` 这一层，弹窗照开，
/// 只是谁也看不见 —— 「从云端恢复」那颗按钮当初就这么看着像坏了。
/// 所以这里断的不是「开没开」，是「画没画出来」。
#[gpui_kit::test]
fn the_settings_window_draws_the_dialog_layer(cx: &mut gpui_kit::TestAppContext) {
    cx.update(gpui_kit::init);

    // 照着 [`SettingsWindow::open`] 搭：弹层归 `Root` 存，得有那一层才验得到。
    let window = cx.add_window(|window, cx| {
        let shell = cx.new(|cx| SettingsWindow::new(window, cx));
        Root::new(shell, window, cx)
    });

    // 开弹窗走 `VisualTestContext`，不走 `window.update`：后者进的是 `Root`
    // 自己那层实体更新，`open_dialog` 在里面再 `Root::update` 一次就炸。
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.update(|window, cx| {
        assert!(!window.has_active_dialog(cx), "起手不该有弹窗");
        window.open_dialog(cx, |dialog, _, _| dialog.title("测试对话框"));
        assert!(window.has_active_dialog(cx), "弹窗没记到 Root 上");
    });
    visual.update(|window, cx| window.draw(cx).clear(cx));
    assert!(
        visual.debug_bounds("dialog-layer").is_some(),
        "弹层没画出来：弹窗开着也上不了屏，点按钮和按钮坏了长得一样"
    );
}

#[gpui_kit::test]
fn settings_window_draws_all_tabs(cx: &mut gpui_kit::TestAppContext) {
    cx.update(gpui_kit::init);
    let (shell, cx) = cx.add_window_view(|window, cx| SettingsWindow::new(window, cx));

    // 四个 tab 都要画得出来，不崩。
    for tab in SettingsTab::ALL {
        shell.update(cx, |shell, cx| {
            shell.set_tab(tab, cx);
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}
