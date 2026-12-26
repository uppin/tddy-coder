//! Calls a function that exists only with debug assertions, from a `debug_assert!`, whose argument is
//! compiled in every build. This is how #1323 broke master's release build past green PR checks.

#[cfg(debug_assertions)]
fn check_ops(ops: &[u8]) -> bool {
    !ops.is_empty()
}

pub fn apply(ops: &[u8]) -> usize {
    debug_assert!(check_ops(ops));
    ops.len()
}
