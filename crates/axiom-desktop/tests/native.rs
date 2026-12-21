//! Opt in only on a graphical workstation. The child owns a native main thread.
use std::process::Command;
use {accesskit as _, accesskit_winit as _, arboard as _, rfd as _};
use {
    axiom_core as _, axiom_workspace as _, cosmic_text as _, pollster as _, proptest as _,
    unicode_segmentation as _, wgpu as _, winit as _,
};

#[test]
#[ignore = "requires a native window, installed fonts and a graphics adapter"]
fn native_file_round_trip() -> std::io::Result<()> {
    let output = Command::new(env!("CARGO_BIN_EXE_axiom-desktop"))
        .arg("--probe")
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.ends_with("status\tpassed\n"));
    assert!(text.lines().filter(|l| l.starts_with("frame\t")).count() >= 12);
    let log = String::from_utf8_lossy(&output.stderr);
    assert_eq!(log.matches("graphics failure Device").count(), 1);
    assert_eq!(log.matches("gpu_init_us=").count(), 2);
    Ok(())
}
#[test]
fn synthetic_probes_never_take_a_user_path() -> std::io::Result<()> {
    for mode in [
        "--probe",
        "--busy",
        "--many",
        "--clipboard-probe",
        "--capture-probe",
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_axiom-desktop"))
            .args([mode, "forbidden.txt"])
            .output()?;
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("synthetic probes"));
    }
    Ok(())
}
