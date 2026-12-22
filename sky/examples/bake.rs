//! Paints the skies the app ships with. `Scripts/art/sky.py` runs it.
//!
//! Reads the land drawing as RGBA from standard input, and writes RGBA: `bake W H day PALE RRGGBB` is
//! a whole day on a page of that colour, and `bake W H hour PALE N` is one hour at half the size.
use std::io::{Read, Write};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (w, h) = (a[0].parse().unwrap(), a[1].parse().unwrap());
    let mut land = vec![];
    std::io::stdin().read_to_end(&mut land).unwrap();
    let scene = sky::Scene::new(w, h, &land).expect("the land's size");
    let pale = a[3] == "1";
    let (_, _, out) = if a[2] == "day" {
        let part = |i| u8::from_str_radix(&a[4][i..i + 2], 16).unwrap() as f32 / 255.;
        scene.whole_day(pale, [part(0), part(2), part(4)], 1.)
    } else {
        scene.paint(a[4].parse().unwrap(), pale, 2)
    };
    std::io::stdout().write_all(&out).unwrap();
}
