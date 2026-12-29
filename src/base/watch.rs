//! Looks at every picture for things that are never right, whatever is being
//! played (docs/INTERACTIONS.md). Only with FFPR_WATCH set;
//! each finding is printed once: `odd KIND: WHAT`. `tools/interact.py` plays
//! the combinations and gathers them. The fights' part is in
//! `battle/watching.rs`, the maps' in `field/watching.rs`.
use crate::base::switches;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;

thread_local! {
    static NEW: Cell<bool> = const { Cell::new(false) };
    static SAID: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

pub fn on() -> bool {
    switches::get().watch.is_some()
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
    let dir = switches::get().watch.as_ref()?;
    let n = SAID.with(|s| s.borrow().len());
    dir.is_dir().then(|| dir.join(format!("{n:03}.png")))
}
/// The next thing tried says its findings anew.
pub fn anew() {
    SAID.with(|s| s.borrow_mut().clear());
}
