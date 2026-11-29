//! 代理路由已下沉到 `winssh-proxy`（见 [`winssh_proxy`]）：数据模型来自
//! `winssh-domain`，"拨号前到底经过谁"（直连/全局/自定义/经组网）、
//! 进程里那份全局代理缓存与 SOCKS5 握手都在那里。这里只做再导出，保持
//! `crate::proxy::route`、`crate::proxy::HostProxy` 这些旧路径不变。

pub use winssh_proxy::*;
