// Decode the fixed landscape illustrations at build time. Opening the finder only
// touches the selected artwork and doesn't run a PNG decoder on the UI thread.
use rune_codecs::{DecodeLimits, png};
use std::{env, fs, path::PathBuf};
fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for kind in ["library", "fuji"] {
        for light in ["dusk", "dawn"] {
            let name = format!("{kind}-{light}");
            let src = format!("web/{name}.png");
            println!("cargo:rerun-if-changed={src}");
            let image = png::decode_rgba8(
                &fs::read(&src).unwrap(),
                DecodeLimits::new(1800, 600, 1080000, 16000000),
            )
            .expect("decode landscape");
            assert_eq!(image.info.width, 1800);
            fs::write(out.join(name), image.pixels).unwrap();
        }
    }
}
