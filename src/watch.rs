//! Looks at every picture for things that are never right, whatever is being
//! played (docs/GUIDE.md, "System interactions"). Only with FFPR_WATCH set;
//! each finding is printed once: `odd KIND: WHAT`. `tools/interact.py` plays
//! the combinations and gathers them. The fights' part is in
//! `battle/watching.rs`, the maps' in `field/watching.rs`.
use std::cell::{Cell, RefCell};
use std::collections::HashSet;

thread_local! {
    static NEW: Cell<bool> = const { Cell::new(false) };
    static ON: Cell<Option<bool>> = const { Cell::new(None) };
    static SAID: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

pub fn on() -> bool {
    ON.get().unwrap_or_else(|| {
        let is = std::env::var_os("FFPR_WATCH").is_some();
        ON.set(Some(is));
        is
    })
}
pub fn odd(kind: &str, what: String) {
    let line = format!("odd {kind}: {what}");
    if SAID.with(|s| s.borrow_mut().insert(line.clone())) {
        eprintln!("{line}");
        NEW.set(true);
    }
}
/// Where to keep a picture of what was just found: FFPR_WATCH names a folder.
pub fn picture() -> Option<std::path::PathBuf> {
    if !NEW.replace(false) {
        return None;
    }
    let dir = std::path::PathBuf::from(std::env::var_os("FFPR_WATCH")?);
    let n = SAID.with(|s| s.borrow().len());
    dir.is_dir().then(|| dir.join(format!("{n:03}.png")))
}
/// The next thing tried says its findings anew.
pub fn anew() {
    SAID.with(|s| s.borrow_mut().clear());
}
