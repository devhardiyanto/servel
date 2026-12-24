/// Stack main thread Windows bawaan hanya 1 MB, sedangkan Tauri menyusun future
/// tiap perintah di sana. Samakan dengan 8 MB di macOS dan Linux.
const WINDOWS_STACK: u32 = 8 * 1024 * 1024;

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let arg = match std::env::var("CARGO_CFG_TARGET_ENV").as_deref() {
            Ok("msvc") => format!("/STACK:{WINDOWS_STACK}"),
            _ => format!("-Wl,--stack,{WINDOWS_STACK}"),
        };
        println!("cargo:rustc-link-arg-bins={arg}");
    }
    tauri_build::build()
}
