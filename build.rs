use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=src/assets/janggi-maru.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc")
    {
        return;
    }
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let rc = output.join("app.rc");
    let res = output.join("app.res");
    fs::write(&rc, "1 ICON \"src/assets/janggi-maru.ico\"\n").unwrap();

    // 개발자 명령 프롬프트 밖에서는 설치된 Windows SDK의 최신 리소스 컴파일러를 찾는다.
    let compile = |program: &str| {
        Command::new(program)
            .args(["/nologo", "/fo"])
            .arg(&res)
            .arg(&rc)
            .status()
    };
    let status = compile("rc.exe").or_else(|error| {
        let Some(root) = env::var_os("ProgramFiles(x86)") else {
            return Err(error);
        };
        let bin = PathBuf::from(root).join("Windows Kits/10/bin");
        let compiler = fs::read_dir(bin)?
            .flatten()
            .map(|entry| entry.path().join("x64/rc.exe"))
            .filter(|path| path.is_file())
            .max()
            .ok_or(error)?;
        compile(&compiler.to_string_lossy())
    });
    assert!(
        status
            .expect("Windows SDK의 rc.exe가 필요합니다.")
            .success(),
        "장기마루 아이콘을 컴파일하지 못했습니다."
    );
    println!("cargo:rustc-link-arg-bin=fresh-jangi={}", res.display());
}
