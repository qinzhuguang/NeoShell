//! 受信任主机密钥的数据模型已下沉到 `neoshell-domain`（见
//! [`neoshell_domain::trusted_host`]）：`TrustedHost`、`HostKeyInfo`、`TrustPolicy`
//! 都在那里。这里只做再导出，保持 `crate::trusted_host::TrustPolicy` 这样的旧路径
//! 不变 —— 落库归 [`crate::service::TrustedHostService`]，握手时的校验注入到
//! [`crate::ssh::SshHandler`]。

pub use neoshell_domain::trusted_host::*;
