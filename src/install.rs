//! The installed game's files, wherever they are: in a folder, or (on
//! Android) in one the player picked, whose files Android hands out one by one.
use std::fs::File;
use std::io;
use std::path::Path;

/// The names of the files in one of its folders.
pub fn names(dir: &Path) -> io::Result<Vec<String>> {
    #[cfg(target_os = "android")]
    if let Some(n) = crate::android::names(dir) {
        return Ok(n);
    }
    Ok(std::fs::read_dir(dir)?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
}

pub fn open(file: &Path) -> io::Result<File> {
    #[cfg(target_os = "android")]
    if let Some(f) = crate::android::open(file) {
        return f;
    }
    File::open(file)
}
