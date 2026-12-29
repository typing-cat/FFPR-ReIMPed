//! Look-ups by name or number in what the program read itself: a short sum in
//! place of the standard library's, which guards against strangers' keys and
//! took a seventh of the work in a town.
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// A table asked in every picture. The names are still compared in full.
pub type Names<K, V> = HashMap<K, V, BuildHasherDefault<Quick>>;

#[derive(Default)]
pub struct Quick(u64);

impl Quick {
    fn add(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}
impl Hasher for Quick {
    fn write(&mut self, b: &[u8]) {
        let (eights, rest) = b.split_at(b.len() & !7);
        for e in eights.chunks_exact(8) {
            self.add(u64::from_le_bytes(e.try_into().unwrap()));
        }
        self.add(rest.iter().fold(rest.len() as u64, |s, &c| s << 8 | u64::from(c)));
    }
    fn write_u8(&mut self, v: u8) {
        self.add(u64::from(v));
    }
    fn write_i32(&mut self, v: i32) {
        self.add(v as u32 as u64);
    }
    fn finish(&self) -> u64 {
        // (the table takes its place from the low bits and a mark from the top)
        self.0 ^ self.0 >> 32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_what_was_put_in() {
        let mut t: Names<String, usize> = Names::default();
        let all: Vec<String> = (0..2000).map(|i| format!("{}{i}", "column_".repeat(i % 4))).collect();
        for (i, n) in all.iter().enumerate() {
            t.insert(n.clone(), i);
        }
        assert!(all.iter().enumerate().all(|(i, n)| t.get(n.as_str()) == Some(&i)));
        assert_eq!(t.get("column"), None);
    }
}
