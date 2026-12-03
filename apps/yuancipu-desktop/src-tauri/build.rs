fn main() {
    println!("cargo:rerun-if-changed=../dist");
    if std::env::var("PROFILE").as_deref() == Ok("release") && tauri_build::is_dev() {
        panic!("Release builds must embed frontend assets: use npm run tauri -- build --no-bundle or cargo build --release --features custom-protocol. Plain cargo build --release would load localhost instead.");
    }
    tauri_build::build()
}
