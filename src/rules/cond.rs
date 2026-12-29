//! Conditions, by the numbers the running game gives them.

/// The lasting conditions by their row in each game's `condition` table.
/// FFI numbers them from 4 (KO 4, Silence 5 … Confuse 11); FFII to FFVI
/// from 5 (KO 5, Silence 6, Sleep 7, Paralysis 8, Darkness 9, Poison 10,
/// Petrify 11, Confuse 12), so the numbers follow the game that is loaded.
pub(super) static COND_SHIFT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
pub fn set_condition_numbers(game: u8) {
    COND_SHIFT.store(if game == 1 { 0 } else { 1 }, std::sync::atomic::Ordering::Relaxed);
}
pub(super) fn cond_no(ff1: i32) -> i32 {
    ff1 + COND_SHIFT.load(std::sync::atomic::Ordering::Relaxed)
}
/// Which of the eight a condition row is, as one of the `Cond` names.
pub fn cond_kind(c: i32) -> Option<Cond> {
    use Cond::*;
    Some(match c - COND_SHIFT.load(std::sync::atomic::Ordering::Relaxed) {
        4 => Ko,
        5 => Silence,
        6 => Sleep,
        7 => Paralysis,
        8 => Dark,
        9 => Poison,
        10 => Stone,
        11 => Confuse,
        _ => return None,
    })
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cond {
    Ko,
    Silence,
    Sleep,
    Paralysis,
    Dark,
    Poison,
    Stone,
    Confuse,
}
#[allow(non_snake_case)]
pub fn KO() -> i32 {
    cond_no(4)
}
#[allow(non_snake_case)]
pub fn SILENCE() -> i32 {
    cond_no(5)
}
#[allow(non_snake_case)]
pub fn SLEEP() -> i32 {
    cond_no(6)
}
#[allow(non_snake_case)]
pub fn PARALYSIS() -> i32 {
    cond_no(7)
}
#[allow(non_snake_case)]
pub fn DARK() -> i32 {
    cond_no(8)
}
#[allow(non_snake_case)]
pub fn POISON() -> i32 {
    cond_no(9)
}
#[allow(non_snake_case)]
pub fn STONE() -> i32 {
    cond_no(10)
}
#[allow(non_snake_case)]
pub fn CONFUSE() -> i32 {
    cond_no(11)
}
