//! 数据基建已下沉到 `neoshell-db`（见 [`neoshell_db`]）：SeaORM 连接、应用级 tokio
//! runtime（[`neoshell_db::run`] / [`neoshell_db::app`]）、数据目录（[`neoshell_db::db_dir`]）、
//! 实体定义（`entities`）与建表迁移都在那里。这里只做再导出，保持
//! `crate::db::run`、`crate::db::entities::host` 这些旧路径不变。
//!
//! 库只有一座（[`neoshell_db::app`]），各服务共用同一条连接 —— 各开一条的话，
//! 退回内存库时每条连接都是独立的一座空库。

pub use neoshell_db::*;
