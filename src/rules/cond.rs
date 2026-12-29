//! Conditions, by the numbers the running game gives them.
use crate::data::ways;

/// The lasting conditions by their row in each game's `condition` table.
/// FFI numbers them from 4 (KO 4, Silence 5 … Confuse 11), FFII to FFVI from
/// 5, so the numbers follow the game that runs. `n` counts from KO.
pub(super) fn cond_no(n: i32) -> i32 {
    ways::now().first_cond + n
}
/// Which of the eight a condition row is, as one of the `Cond` names.
pub fn cond_kind(c: i32) -> Option<Cond> {
    use Cond::*;
    Some(match c - ways::now().first_cond {
        0 => Ko,
        1 => Silence,
        2 => Sleep,
        3 => Paralysis,
        4 => Dark,
        5 => Poison,
        6 => Stone,
        7 => Confuse,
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
    cond_no(0)
}
#[allow(non_snake_case)]
pub fn SILENCE() -> i32 {
    cond_no(1)
}
#[allow(non_snake_case)]
pub fn SLEEP() -> i32 {
    cond_no(2)
}
#[allow(non_snake_case)]
pub fn PARALYSIS() -> i32 {
    cond_no(3)
}
#[allow(non_snake_case)]
pub fn DARK() -> i32 {
    cond_no(4)
}
#[allow(non_snake_case)]
pub fn POISON() -> i32 {
    cond_no(5)
}
#[allow(non_snake_case)]
pub fn STONE() -> i32 {
    cond_no(6)
}
#[allow(non_snake_case)]
pub fn CONFUSE() -> i32 {
    cond_no(7)
}
