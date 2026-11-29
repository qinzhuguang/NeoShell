use super::*;

/// 活动栏上四个导航条目的顺序就是用户要的：主机、命令片段之下才是
/// 保险箱与可信主机。顺序写在 `ALL` 里，命令面板也按它列条目。
#[test]
fn vault_and_trusted_hosts_follow_hosts_and_snippets() {
    assert_eq!(
        SidebarView::ALL,
        [
            SidebarView::Hosts,
            SidebarView::Snippets,
            SidebarView::Keys,
            SidebarView::Trusted,
        ]
    );
}
