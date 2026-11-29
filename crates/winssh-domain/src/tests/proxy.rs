use super::*;

#[test]
fn legacy_clash_proxy_mode_is_not_decoded_as_direct() {
    let proxy = decode(r#"{"mode":"clash","config":{"host":"","port":1080}}"#);

    assert_eq!(proxy.mode, ProxyMode::Custom);
    assert_eq!(
        proxy,
        HostProxy {
            mode: ProxyMode::Custom,
            config: ProxyConfig {
                host: "".into(),
                port: 1080,
                ..Default::default()
            },
            ..Default::default()
        }
    );
    assert!(proxy.check().is_err());
}
