//! Paint the land drawing at a list of hours, for looking at outside the app.
//!
//!     cargo run -p sky --example sheet -- land.rgba 1800 592 out-dir [pale] 6 12 18
use std::{fs, path::Path};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [land, w, h, out, hours @ ..] = &args[..] else {
        return eprintln!("land.rgba width height out-dir [pale] hours...");
    };
    let data = fs::read(land).expect("land");
    let scene = sky::Scene::new(w.parse().unwrap(), h.parse().unwrap(), &data).expect("size");
    let pale = hours.iter().any(|a| a == "pale");
    for hour in hours.iter().filter_map(|a| a.parse::<f32>().ok()) {
        let start = std::time::Instant::now();
        let (w, h, px) = scene.paint(hour, pale, 1);
        println!("{hour} {w}x{h} in {:?}", start.elapsed());
        fs::write(Path::new(out).join(format!("sky-{hour}.rgba")), px).unwrap();
    }
}
