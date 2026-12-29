//! The installed game's files, wherever they are: in a folder, or (on
//! Android) in one the player picked, whose files Android hands out one by one.
use std::fs::File;
use std::io;
use std::path::Path;
use std::sync::OnceLock;

/// Whoever hands out files that lie in no folder of ours; `None` for a file that isn't theirs.
pub struct Keeper {
    pub names: fn(&Path) -> Option<Vec<String>>,
    pub open: fn(&Path) -> Option<io::Result<File>>,
}
/// Named once, as the app starts (`device/android.rs`); elsewhere there is none.
pub static KEEPER: OnceLock<Keeper> = OnceLock::new();

/// The names of the files in one of its folders.
pub fn names(dir: &Path) -> io::Result<Vec<String>> {
    if let Some(n) = KEEPER.get().and_then(|k| (k.names)(dir)) {
        return Ok(n);
    }
    Ok(std::fs::read_dir(dir)?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
}

pub fn open(file: &Path) -> io::Result<File> {
    KEEPER.get().and_then(|k| (k.open)(file)).unwrap_or_else(|| File::open(file))
}
