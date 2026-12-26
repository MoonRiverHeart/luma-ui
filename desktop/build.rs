// A window icon alone does not supply Explorer's icon for the .exe.
use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=../icons");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc")
    {
        return;
    }
    let kits = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap_or_default())
        .join("Windows Kits/10/bin");
    let rc = fs::read_dir(kits)
        .into_iter()
        .flatten()
        .flatten()
        .map(|dir| dir.path().join("x64/rc.exe"))
        .filter(|path| path.exists())
        .max()
        .unwrap_or_else(|| "rc.exe".into());
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for (bin, name) in [
        ("luma", "demo"),
        ("video_app", "video"),
        ("moments_app", "moments"),
        ("desktop_app", "desktop"),
    ] {
        let script = dir.join(format!("{name}.rc"));
        let output = dir.join(format!("{name}.res"));
        let icon = env::current_dir()
            .unwrap()
            .parent()
            .unwrap()
            .join(format!("icons/{name}.ico"));
        fs::write(
            &script,
            format!(
                "1 ICON \"{}\"\n",
                icon.display().to_string().replace('\\', "/")
            ),
        )
        .unwrap();
        let status = Command::new(&rc)
            .args(["/nologo", "/fo"])
            .arg(&output)
            .arg(script)
            .status()
            .expect("Windows SDK resource compiler");
        assert!(status.success());
        println!("cargo:rustc-link-arg-bin={bin}={}", output.display());
    }
}
