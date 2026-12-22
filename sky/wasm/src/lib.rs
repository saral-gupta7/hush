//! The sky painter for the website.
//!
//!     cd sky/wasm && cargo build --release --target wasm32-unknown-unknown
//!     cp target/wasm32-unknown-unknown/release/sky_wasm.wasm ../../web/sky.wasm
use std::cell::RefCell;

#[derive(Default)]
struct Easel {
    scenes: Vec<sky::Scene>,
    land: Vec<u8>,
    picture: Vec<u8>,
    size: (usize, usize),
}
thread_local! {
    static EASEL: RefCell<Easel> = RefCell::default();
}
/// Room for the land's RGBA pixels, to be filled before `scene`.
#[unsafe(no_mangle)]
pub extern "C" fn land(len: usize) -> *mut u8 {
    EASEL.with_borrow_mut(|e| {
        e.land = vec![0; len];
        e.land.as_mut_ptr()
    })
}
/// Keep the land as a scene and return its number, or -1.
#[unsafe(no_mangle)]
pub extern "C" fn scene(w: usize, h: usize) -> i32 {
    EASEL.with_borrow_mut(|e| {
        let Some(s) = sky::Scene::new(w, h, &std::mem::take(&mut e.land)) else {
            return -1;
        };
        e.scenes.push(s);
        e.scenes.len() as i32 - 1
    })
}
/// Paint a scene at an hour, `ratio` times as wide as it is high.
#[unsafe(no_mangle)]
pub extern "C" fn paint(scene: usize, hour: f32, ratio: f32, land: f32) -> *const u8 {
    EASEL.with_borrow_mut(|e| {
        let Some(s) = e.scenes.get(scene) else {
            return std::ptr::null();
        };
        let (w, h, px) = s.hang(hour, false, ratio, land);
        e.size = (w, h);
        e.picture = px;
        e.picture.as_ptr()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn width() -> usize {
    EASEL.with_borrow(|e| e.size.0)
}
#[unsafe(no_mangle)]
pub extern "C" fn height() -> usize {
    EASEL.with_borrow(|e| e.size.1)
}
/// The colour of the page under the picture, as 0xRRGGBB.
#[unsafe(no_mangle)]
pub extern "C" fn paper(hour: f32) -> u32 {
    sky::tone(hour, false)[0]
        .iter()
        .fold(0, |all, v| all << 8 | (v * 255.).round() as u32)
}
