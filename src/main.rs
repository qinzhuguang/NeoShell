//! WinSSH Pro：跨平台原生 SSH 客户端。

// Windows 上 release 版走 GUI 子系统：双击 exe 不再带出一个控制台黑框。
// debug 版留着控制台，`RUST_LOG` 的日志照旧打在那里。子进程那边各处已
// 自带 `CREATE_NO_WINDOW`（`terminal::wsl`、
// `local_file_service`），不靠继承父进程的控制台。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod command_history;
mod credential;
mod db;
mod desktop;
mod docker;
mod easytier;
mod forward;
mod ftp;
mod host;
mod i18n;
mod monitor;
mod netstats;
mod proxy;
mod rdp;
mod serial;
mod service;
mod session;
mod s3;
mod sftp;
mod single_instance;
mod snippet;
mod ssh;
mod telnet;
mod terminal;
mod tls;
mod tray;
mod trusted_host;
mod ui;
mod vnc;
mod webdav;
mod zmodem;

use gpui_kit::component::{Root, TitleBar};
use gpui_kit::{
    AppContext as _, Bounds, Entity, Focusable as _, WindowBounds, WindowKind, WindowOptions, px,
    size,
};

use std::borrow::Cow;

use assets::{Assets, FLAG_EMOJI_FONT};
use ui::Workspace;

// 界面文案的语言表，编译期从 `locales/` 读进来。放在 crate 根上是 `t!` 的要求：
// 它展开成 `crate::_rust_i18n_t!`，而这个宏由下面这一行生成。
rust_i18n::i18n!("locales", fallback = "en");

fn main() {
    // 装上日志后端。`log::warn!` / `log::info!` 在代码里到处都是，而
    // `log` 没有后端时它们**一条都不出来** —— 排"中文剪贴板乱码"这类
    // "对端到底是什么货色"的问题，看的就是这些行（`RUST_LOG=winssh_pro=info`
    // 能看到 VNC 剪贴板走的是扩展还是经典、按哪种字符集编解）。出厂只放
    // warn 以上，日常跑起来和以前一样安静。
    // `try_init` 而不是 `init`：谁（将来的某个库）先装过一个，这里就让位，
    // 而不是在启动的第一行 panic 掉整个应用。
    let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn"))
        .try_init();
    // 在任何一条 TLS 连接之前：rustls 的两个后端都在图上，不先定一个默认的，
    // 不指名后端的 `ClientConfig::builder()` 会 panic（见 `src/tls.rs`）。
    tls::install_default_provider();

    // 同一座数据目录只允许跑一份。已经在跑的那份会被唤到前面，这一份就地退出。
    // 此时库和托盘都还没人碰。
    // 互斥这套东西自己坏了（数据目录不存在、上不了锁）不拦启动 —— 宁可少一层
    // 保护，也不能让用户谁都开不了。
    let mut instance = match db::db_dir() {
        Ok(dir) => match single_instance::acquire(&dir) {
            Ok(single_instance::Startup::Primary(instance)) => Some(instance),
            Ok(single_instance::Startup::AlreadyRunning { woke }) => {
                if woke {
                    log::info!("已经有一份 WinSSH Pro 在跑，已把它唤到前面");
                } else {
                    log::warn!("已经有一份 WinSSH Pro 在跑，但没能把它唤到前面");
                }
                return;
            }
            Err(error) => {
                log::warn!("单实例互斥没做成，这次启动不做限制：{error:#}");
                None
            }
        },
        Err(error) => {
            log::warn!("拿不到数据目录，这次启动不做互斥：{error:#}");
            None
        }
    };
    // 锁得拿到进程结束，所以 `instance` 绑在 `run` 外面。收端也是在这一层取出来
    // 交给开窗那段去等的（见下面的 `single_instance::wake_back`）。
    let wakes = instance.as_mut().and_then(single_instance::Instance::take_wakes);

    gpui_kit::application().with_assets(Assets).run(move |cx| {
        // 语言要在组件库之前定下来：组件库初始化的时候已经在读自己的文案了。
        i18n::init();
        // 必须先初始化组件库，再注册应用自己的动作与快捷键。
        gpui_kit::init(cx);
        // 保险箱主密钥放在系统凭据库里，开窗之前就位：之后所有凭据读写都要用它。
        // 拿不到就别带一把解不开的保险箱继续跑（那样看起来是空的，实际是坏的）。
        if let Err(error) = service::unlock_vault(cx) {
            panic!("无法初始化保险箱主密钥（系统凭据库不可用）：{error:#}");
        }
        // 国旗字体要在开窗前注册：`add_fonts` 得赶在第一帧文本排版之前，
        // 晚了那一帧就会按缺字形画。注册失败不拦启动 —— 代价只是国旗
        // 那几个字形回退成系统画法（字体见 `assets::FLAG_EMOJI_FONT`，
        // 渲染端配套补丁见 `vendor/gpui-pre-windows/PATCHES.md` 补丁二）。
        if let Err(error) = cx
            .text_system()
            .add_fonts(vec![Cow::Borrowed(FLAG_EMOJI_FONT)])
        {
            log::warn!("注册国旗字体失败：{error:#}");
        }
        ui::init(cx);
        // 全局代理要在第一条会话建起来之前就位：开窗之后主机面板上点一下就
        // 可能开始拨号，那时候再去读库已经晚了（见 `SettingService::prime`）。
        service::SettingService::open().prime();
        // 挑过的界面主题这会儿才灌进缓存：赶在第一扇窗之前写进主题，
        // 没挑过就留着 ui::init 按系统深浅摆好的出厂档（见 ui::theme::selection）。
        // 先主题后字体 —— 主题文件若带了字体字段，用户的字体偏好该压过它。
        ui::apply_theme_preference(cx);
        // 界面字体的用户偏好这会儿才灌进缓存：赶在第一扇窗之前经主题写下去，
        // 没挑过就留着 ui::init 挑的平台默认（见 ui::theme::font）。
        ui::apply_font_preference(cx);
        cx.activate(true);

        let mut window_size = size(px(1440.), px(900.));
        if let Some(display) = cx.primary_display() {
            let display_size = display.bounds().size;
            window_size.width = window_size.width.min(display_size.width * 0.9);
            window_size.height = window_size.height.min(display_size.height * 0.9);
        }

        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                window_size,
                cx,
            ))),
            // 低于这个尺寸，活动栏 + 侧边栏 + 终端的三栏结构就不再成立。
            window_min_size: Some(size(px(880.), px(560.))),
            kind: WindowKind::Normal,
            #[cfg(target_os = "linux")]
            window_background: gpui_kit::WindowBackgroundAppearance::Transparent,
            #[cfg(target_os = "linux")]
            window_decorations: Some(gpui_kit::WindowDecorations::Client),
            ..TitleBar::window_options()
        };

        let mut workspace_handle: Option<Entity<Workspace>> = None;
        let window = cx
            .open_window(options, |window, cx| {
                let workspace = cx.new(|cx| Workspace::new(window, cx));
                workspace_handle = Some(workspace.clone());
                // 每个窗口的第一层必须是 Root，它承载对话框、通知与侧板。
                cx.new(|cx| Root::new(workspace, window, cx))
            })
            .expect("打开主窗口失败");

        let workspace_handle = workspace_handle.expect("窗口已打开但 Workspace 句柄未捕获");

        window
            .update(cx, |_, window, cx| {
                window.activate_window();
                window.set_window_title("WinSSH Pro");
                // 系统深浅设置在 Linux 上是开窗之后才送达的，订阅之后补上。
                ui::observe_appearance(window, cx).detach();
                // 点关闭时先问一句：缩到托盘还是真退出。这条判断与标题栏那个
                // × 共用（见 `tray::handle_close_request`），两条路各写一遍迟早
                // 会走岔。
                window.on_window_should_close(cx, tray::handle_close_request);
                cx.on_release(|_, cx| {
                    cx.quit()
                })
                .detach();
            })
            .expect("初始化主窗口失败");

        // 托盘图标。窗口已经开好之后才建是 `tray-icon` 的要求：macOS 上
        // 图标必须在事件循环已经在跑的时候建（此刻 GPUI 的 run 回调已进入
        // `applicationDidFinishLaunching`）。平台不支持隐藏窗口时它自己会
        // 什么都不做，理由见 `src/tray/mod.rs` 的模块文档。
        tray::install(cx, window);

        // 又有人启动了一份：把这一扇窗口唤到前面来。走的是托盘那条"显示主窗口"
        // 的同一条路（`tray::show_main_window`），缩在托盘里也能叫出来。
        if let Some(wakes) = wakes {
            cx.spawn(async move |cx| {
                single_instance::wake_back(wakes, window, cx, tray::show_main_window).await;
            })
            .detach();
        }

        // 把键盘焦点落到 Workspace 上。这一步在 macOS 上尤其关键：
        // `activate_window` 是 `makeKeyAndOrderFront:`，它让窗口成为键窗口，
        // 但 GPUI 的焦点树是另一回事 —— 没有哪个 `FocusHandle` 被选中，
        // `on_action` 注册的快捷键就收不到按键。tty7 在 `Tty7App` 构造的
        // 最后调 `focus_active` 做的也是同一件事。
        //
        // `defer` 是必须的：此刻整棵树还没画过，焦点句柄还没进这一帧的焦点树。
        let focus_handle = workspace_handle.read(cx).focus_handle(cx).clone();
        window
            .update(cx, |_, window, cx| {
                window.defer(cx, move |window, cx| {
                    window.focus(&focus_handle, cx);
                });
            })
            .expect("设置初始焦点失败");
    });
}
