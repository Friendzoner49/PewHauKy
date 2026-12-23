use std::path::PathBuf;
fn main() {
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap();
    let key = if os == "windows" { "PEW_FFMPEG_WIN" } else { "PEW_FFMPEG_LINUX" };
    let def = if os == "windows" { "out-win" } else { "out-linux" };
    let dir = std::env::var(key).map(PathBuf::from).unwrap_or_else(|_| {
        PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("src").join(def)
    });
    println!("cargo:rerun-if-env-changed={key}");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rustc-link-search=native={}/lib", dir.display());
    for l in ["avfilter", "avformat", "avcodec", "swresample", "swscale", "avutil", "dav1d", "x264", "z"] {
        println!("cargo:rustc-link-lib=static={l}");
    }
    if os == "windows" {
        for l in ["ole32", "user32", "bcrypt", "psapi", "shell32", "uuid"] {
            println!("cargo:rustc-link-lib=dylib={l}");
        }
        // libgcc/winpthread tĩnh để không cần DLL kèm theo
        println!("cargo:rustc-link-arg=-static");
        let mut r = winresource::WindowsResource::new();
        if std::path::Path::new("assets/icon.ico").exists() {
            r.set_icon("assets/icon.ico");
        }
        r.set("ProductName", "PewHauKy").set("FileDescription", "PewHauKy");
        r.set_toolkit_path("/usr/x86_64-w64-mingw32");
        r.set_windres_path("x86_64-w64-mingw32-windres").set_ar_path("x86_64-w64-mingw32-ar");
        if let Err(e) = r.compile() {
            println!("cargo:warning=khong gan duoc icon: {e}");
        }
    } else {
        println!("cargo:rustc-link-lib=dylib=m");
    }
}
