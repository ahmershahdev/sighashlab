use std::process::Command;

#[test]
fn command_line_decodes_transaction_and_reports_bad_arguments() {
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_sighashlab"))
            .args(args)
            .output()
            .unwrap()
    };
    let sample = "01000000011111111111111111111111111111111111111111111111111111111111111111020000000151ffffffff0150c3000000000000015100000000";
    let version = run(&["--version"]);
    assert!(version.status.success());
    assert_eq!(
        String::from_utf8_lossy(&version.stdout).trim(),
        concat!("sighashlab ", env!("CARGO_PKG_VERSION"))
    );
    for input in [sample.to_string(), sample.to_uppercase()] {
        let decoded = run(&[&input]);
        assert!(decoded.status.success());
        assert!(String::from_utf8_lossy(&decoded.stdout).contains("value: 50000"));
    }
    for (args, error) in [
        (vec![], "usage:"),
        (vec![sample, "extra"], "usage:"),
        (vec!["0"], "even-length ASCII"),
        (vec!["gg"], "invalid hex digit"),
        (vec!["0100"], "unexpected end"),
    ] {
        let output = run(&args);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains(error));
    }
}

#[test]
fn serve_reports_when_frontend_assets_are_missing() {
    let output = Command::new(env!("CARGO_BIN_EXE_sighashlab"))
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/tests"))
        .arg("--serve")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("build the visualiser first"));
}
