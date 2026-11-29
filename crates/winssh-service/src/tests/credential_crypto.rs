use super::*;

#[test]
fn round_trip_keeps_the_secret_and_changes_the_stored_form() {
    let secret = "K9#mX$7vL\n第二行";
    let stored = encrypt(secret).unwrap();
    assert!(stored.starts_with(CIPHER_PREFIX));
    assert!(!stored.contains(secret));
    assert_eq!(decrypt(&stored).unwrap(), secret);
}

#[test]
fn empty_secret_stays_empty() {
    assert_eq!(encrypt("").unwrap(), "");
    assert_eq!(decrypt("").unwrap(), "");
}

#[test]
fn plaintext_without_cipher_prefix_is_rejected() {
    // 从没发布过明文版本：库里出现没有版本前缀的值就是坏的，不能当密码用。
    assert!(decrypt("old-plain-secret").is_err());
}

#[test]
fn unknown_cipher_version_is_rejected() {
    assert!(decrypt("enc:v9:AAAA:BBBB").is_err());
}

#[test]
fn tampered_ciphertext_is_rejected() {
    let stored = encrypt("root-password").unwrap();
    let body = stored.strip_prefix(CIPHER_PREFIX).unwrap();
    let (nonce, sealed) = body.split_once(':').unwrap();
    let mut bytes = base64::engine::general_purpose::STANDARD
        .decode(sealed)
        .unwrap();
    bytes[0] ^= 0xff;
    let tampered = format!(
        "{CIPHER_PREFIX}{nonce}:{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    );
    // GCM 的 tag 对不上就报错，绝不能悄悄把改过的密文当明文交出去。
    assert!(decrypt(&tampered).is_err());
}
