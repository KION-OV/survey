//! Adapter für cc-rs einschließlich dessen vorausgehender Compilererkennung.
//! Nur für die Windows-GNU-Builds im lokalen Projektverzeichnis.
use std::{
    env,
    process::{self, Command},
};
fn main() {
    let exe = env::current_exe().expect("Werkzeugpfad");
    let zig = exe.parent().unwrap().join("zig/ziglang/zig.exe");
    let mut cmd = Command::new(zig);
    if exe.file_stem().unwrap() == "kplan-ar" {
        cmd.arg("ar");
    } else {
        cmd.args(["cc", "-target", "x86_64-windows-gnu"]);
    }
    let status = cmd
        .args(
            env::args_os()
                .skip(1)
                .filter(|s| s != "--target=x86_64-pc-windows-gnu"),
        )
        .status()
        .expect("Zig starten");
    process::exit(status.code().unwrap_or(1));
}
