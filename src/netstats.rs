//! 远程会话流量计数已下沉到 `neoshell-netstats`（见 [`neoshell_netstats`]）：上下行
//! 字节计数（`TrafficCounters`）、链路时延采样（`LinkSampler` / `LinkStats`）与事件
//! 泵（`spawn_pump`）都在那里，VNC / RDP 共用。这里只做再导出，保持
//! `crate::netstats::*` 这些旧路径不变。

pub use neoshell_netstats::*;
