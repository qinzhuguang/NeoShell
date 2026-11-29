//! 保险箱落库加密：四个秘密字段（`password` / `private_key` / `passphrase` /
//! `token`）写进 SQLite 前用 AES-256-GCM 封好，读出来再解。
//!
//! 主密钥是 32 字节随机数，存在操作系统的凭据库里（Windows 凭据管理器 /
//! macOS 钥匙串 / Linux Secret Service），由应用启动时经 [`unlock_vault`]
//! 载入进程内存。库文件自己被拷走时，没有当前用户的钥匙就读不出秘密。
//!
//! 密文格式：`enc:v1:<base64 12 字节 nonce>:<base64 密文+tag>`。
//! 库里只放密文；解不开的值（格式不对、版本不认识、tag 对不上）一律报错，
//! 不把可疑数据当明文交出去。

use std::sync::OnceLock;

use aes_gcm::{Aes256Gcm, KeyInit, Nonce, aead::Aead};
use anyhow::{Result, anyhow};
use base64::Engine as _;
use futures::executor::block_on;
use gpui_kit::App;

const KEY_URL: &str = "winssh-pro://vault";
const KEY_ACCOUNT: &str = "vault-master-key";
const CIPHER_PREFIX: &str = "enc:v1:";
const NONCE_LEN: usize = 12;
const KEY_LEN: usize = 32;

static MASTER_KEY: OnceLock<[u8; KEY_LEN]> = OnceLock::new();

/// 应用启动时调用：从系统凭据库读主密钥，第一次运行则生成并写进去。
///
/// 必须赶在任何 `CredentialService` 读写之前。拿不到密钥就直接失败 ——
/// 继续跑只会把解密不了的保险箱当成空库，那比开不了应用更危险。
pub fn unlock_vault(cx: &App) -> Result<()> {
    if MASTER_KEY.get().is_some() {
        return Ok(());
    }
    let stored = block_on(cx.read_credentials(KEY_URL))?;
    let key = match stored {
        Some((_, bytes)) => bytes.try_into().map_err(|_| {
            anyhow!("保险箱主密钥长度不对（期望 {KEY_LEN} 字节），请检查系统凭据库中的 {KEY_URL}")
        })?,
        None => {
            let key: [u8; KEY_LEN] = rand::random();
            block_on(cx.write_credentials(KEY_URL, KEY_ACCOUNT, &key))?;
            key
        }
    };
    let _ = MASTER_KEY.set(key);
    Ok(())
}

/// 加密一个秘密字段。空串留空，不浪费一次 nonce。
pub(crate) fn encrypt(plaintext: &str) -> Result<String> {
    if plaintext.is_empty() {
        return Ok(String::new());
    }
    let cipher = Aes256Gcm::new_from_slice(&key()?)?;
    let nonce: [u8; NONCE_LEN] = rand::random();
    let nonce = Nonce::try_from(&nonce[..])
        .map_err(|_| anyhow!("保险箱 nonce 长度不对（期望 {NONCE_LEN} 字节）"))?;
    let sealed = cipher
        .encrypt(&nonce, plaintext.as_bytes())
        .map_err(|error| anyhow!("加密保险箱数据失败：{error}"))?;
    Ok(format!(
        "{CIPHER_PREFIX}{}:{}",
        base64::engine::general_purpose::STANDARD.encode(nonce),
        base64::engine::general_purpose::STANDARD.encode(sealed)
    ))
}

/// 解密一个秘密字段。格式不对或 tag 校验失败一律报错。
pub(crate) fn decrypt(stored: &str) -> Result<String> {
    if stored.is_empty() {
        return Ok(String::new());
    }
    let body = stored
        .strip_prefix(CIPHER_PREFIX)
        .ok_or_else(|| anyhow!("保险箱数据不是 {CIPHER_PREFIX} 密文格式，无法解密"))?;
    let (nonce, sealed) = body
        .split_once(':')
        .ok_or_else(|| anyhow!("保险箱密文格式不对，无法拆出 nonce"))?;
    let nonce = base64::engine::general_purpose::STANDARD.decode(nonce)?;
    let sealed = base64::engine::general_purpose::STANDARD.decode(sealed)?;
    let cipher = Aes256Gcm::new_from_slice(&key()?)?;
    let nonce = Nonce::try_from(&nonce[..])
        .map_err(|_| anyhow!("保险箱 nonce 长度不对（期望 {NONCE_LEN} 字节）"))?;
    let plain = cipher
        .decrypt(&nonce, sealed.as_ref())
        .map_err(|error| anyhow!("解密保险箱数据失败（数据被改过或主密钥不对）：{error}"))?;
    Ok(String::from_utf8(plain)?)
}

#[cfg(any(test, feature = "test-support"))]
fn key() -> Result<[u8; KEY_LEN]> {
    // 测试与 UI 测试没有系统凭据库，也不该碰它：用一把固定密钥，
    // 只保证加解密往返正确，不把它编进正式构建。
    Ok(*MASTER_KEY.get_or_init(|| [0x5a; KEY_LEN]))
}

#[cfg(not(any(test, feature = "test-support")))]
fn key() -> Result<[u8; KEY_LEN]> {
    MASTER_KEY
        .get()
        .copied()
        .ok_or_else(|| anyhow!("保险箱主密钥尚未加载，先调用 unlock_vault"))
}

#[cfg(test)]
#[path = "tests/credential_crypto.rs"]
mod tests;
