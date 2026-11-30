//! WebDAV 后端已下沉到 `neoshell-webdav`（见 [`neoshell_webdav`]）：PROPFIND、认证
//! 探测、流式收发都在那里，`WebdavSettings` 经领域层再导出。
//! 这里只做再导出，保持 `crate::webdav::fake_server` 等旧路径不变 ——
//! 业务入口是 [`crate::service::WebdavService`]。

pub use neoshell_webdav::*;
