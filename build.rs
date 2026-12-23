//! Gives Hush.exe its icon, version and manifest. Other systems take these from their packages.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return;
    }
    use rune_update::win_install::resources::{Resources, embed};
    let about = Resources::new(
        "Scripts/icons/hush.ico".as_ref(),
        "Scripts/icons/hush.manifest".as_ref(),
        "hush.exe",
        env!("CARGO_PKG_VERSION"),
    )
    .names("Hush", "Hush", "Saral Gupta");
    if let Err(e) = embed(&about) {
        panic!("{e}")
    }
}
