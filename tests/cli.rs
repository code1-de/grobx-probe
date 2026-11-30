use std::process::Command;

#[test]
fn arguments() {
    let title = concat!("grobx-probe ", env!("CARGO_PKG_VERSION"));
    // The arguments, the exit status, how standard output starts, and whether standard error is empty.
    let cases: [(&[&str], i32, String, bool); 7] = [
        (&["-h"], 0, format!("{title} – "), true),
        (&["--help"], 0, format!("{title} – "), true),
        (&["-V"], 0, format!("{title}\n"), true),
        (&["--version"], 0, format!("{title}\n"), true),
        (&["--nonsense"], 1, String::new(), false),
        (&[""], 1, String::new(), false),
        (&["--help", "--version"], 1, String::new(), false),
    ];
    let mut failures = Vec::new();
    for (args, status, starts, quiet) in cases {
        let run = Command::new(env!("CARGO_BIN_EXE_grobx-probe"))
            .args(args)
            .output()
            .expect("cargo built the program");
        let out = String::from_utf8_lossy(&run.stdout);
        let as_expected = run.status.code() == Some(status)
            && out.starts_with(&starts)
            && out.is_empty() == starts.is_empty()
            && run.stderr.is_empty() == quiet;
        if !as_expected {
            failures.push(format!("{args:?}: {run:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
