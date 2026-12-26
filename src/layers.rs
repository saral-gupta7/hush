//! Takes away the pictures a window leaves behind.
//!
//! When the framework has to draw a window into a new Metal layer, after the graphics card was busy or the
//! Mac slept, the old layer stays under it with the last frame it showed. A solid window hides that; glass
//! lets it through, as a dim and still copy of another note.
use std::{
    cell::RefCell,
    collections::HashMap,
    ffi::{CStr, c_char, c_void},
};

type Id = *mut c_void;
/// The class of the layers windows are drawn into.
const DRAWN: &CStr = c"RuneMetalObserverLayer";

#[link(name = "objc")]
unsafe extern "C" {
    fn objc_getClass(name: *const c_char) -> Id;
    fn object_getClass(it: Id) -> Id;
    fn class_getName(class: Id) -> *const c_char;
    fn sel_registerName(name: *const c_char) -> Id;
    fn objc_msgSend();
}
/// Send a message that takes nothing and answers with an object, a count or nothing.
fn ask(it: Id, what: &CStr) -> Id {
    // SAFETY: only used on the main thread, on live objects or nil, with methods of this very shape.
    unsafe {
        let send: unsafe extern "C" fn(Id, Id) -> Id =
            std::mem::transmute(objc_msgSend as *const ());
        send(it, sel_registerName(what.as_ptr()))
    }
}
/// What is in an array.
fn all(array: Id) -> Vec<Id> {
    let n = ask(array, c"count") as usize;
    // SAFETY: as above, and every index is under the count.
    unsafe {
        let send: unsafe extern "C" fn(Id, Id, usize) -> Id =
            std::mem::transmute(objc_msgSend as *const ());
        let at = sel_registerName(c"objectAtIndex:".as_ptr());
        (0..n).map(|i| send(array, at, i)).collect()
    }
}
fn drawn(layer: Id) -> bool {
    // SAFETY: a live layer has a class, and a class a name. Key-value observing may put a prefix to it.
    let name = unsafe { CStr::from_ptr(class_getName(object_getClass(layer))) };
    name.to_bytes().ends_with(DRAWN.to_bytes())
}
/// Which of a window's layers it draws into now: the newest, which is the one not met before.
pub fn current<T: PartialEq + Copy>(layers: &[T], met: Option<T>) -> Option<T> {
    let new = layers.iter().rev().find(|l| Some(**l) != met);
    match met {
        Some(m) if layers.contains(&m) && layers.len() == 1 => Some(m),
        _ => new.copied(),
    }
}
/// Leave every window only the layer it draws into. Called on the main thread after each frame.
pub fn sweep() {
    thread_local! {
        static MET: RefCell<HashMap<usize, usize>> = RefCell::default();
    }
    // SAFETY: the class is part of AppKit, which every window needs.
    let app = ask(
        unsafe { objc_getClass(c"NSApplication".as_ptr()) },
        c"sharedApplication",
    );
    MET.with_borrow_mut(|met| {
        let mut now = HashMap::new();
        for window in all(ask(app, c"windows")) {
            let view = ask(ask(window, c"contentView"), c"layer");
            let layers: Vec<_> = all(ask(view, c"sublayers"))
                .into_iter()
                .filter(|l| drawn(*l))
                .collect();
            let old = met.get(&(window as usize)).map(|l| *l as Id);
            let Some(keep) = current(&layers, old) else {
                continue;
            };
            for layer in layers.iter().filter(|l| **l != keep) {
                ask(*layer, c"removeFromSuperlayer");
            }
            now.insert(window as usize, keep as usize);
        }
        *met = now
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_window_keeps_only_its_newest_layer() {
        use super::current;
        assert_eq!(current::<u8>(&[], None), None);
        assert_eq!(current(&[1], None), Some(1));
        assert_eq!(current(&[1], Some(1)), Some(1));
        // A second one comes, wherever it is put among the others.
        assert_eq!(current(&[1, 2], Some(1)), Some(2));
        assert_eq!(current(&[2, 1], Some(1)), Some(2));
        assert_eq!(current(&[2], Some(1)), Some(2));
    }
}
