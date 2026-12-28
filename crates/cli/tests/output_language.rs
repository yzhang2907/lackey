//! The language of the command-line tool's messages.

use std::process::Command;

#[test]
fn library_errors_are_in_english() {
    // No receiver has this serial number, so the command fails before it touches a device.
    let output = Command::new(env!("CARGO_BIN_EXE_lackey"))
        .args(["--serial", "no-such-receiver", "status"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Receiver not found. Plug it in, or try another USB port."),
        "{stderr}"
    );
}
