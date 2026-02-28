//! Unit tests for daemon plist and systemd unit generation.

use burrow::daemon;

#[test]
fn generated_plist_contains_correct_label_binary_path_and_port_env() {
    let plist = daemon::generate_plist("/usr/local/bin/burrow", 3672);
    assert!(plist.contains("<string>sh.burrow</string>"), "plist should contain label sh.burrow");
    assert!(
        plist.contains("/usr/local/bin/burrow"),
        "plist should contain binary path"
    );
    assert!(
        plist.contains("BURROW_PORT") && plist.contains("3672"),
        "plist should contain BURROW_PORT env with port 3672"
    );
}

#[test]
fn generated_systemd_unit_contains_restart_always_and_correct_exec_start() {
    let unit = daemon::generate_systemd_unit("/usr/local/bin/burrow", 3672);
    assert!(
        unit.contains("Restart=always"),
        "systemd unit should contain Restart=always"
    );
    assert!(
        unit.contains("ExecStart=/usr/local/bin/burrow serve"),
        "systemd unit should contain ExecStart with binary and serve"
    );
}
