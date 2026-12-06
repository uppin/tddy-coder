//! Memory a process dirties shows in its footprint. Its own test binary: nothing else in this
//! process allocates or frees while it measures.

use tddy_metrics::process_tree::read_process;

const DIRTIED: usize = 256 * 1024 * 1024;

/// Bytes the compressor cannot fold away (an xorshift stream), so the pages stay costly.
fn incompressible(len: usize) -> Vec<u8> {
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state as u8
        })
        .collect()
}

#[test]
fn memory_this_process_dirties_shows_in_its_footprint() {
    // Given
    let me = std::process::id();
    let before = read_process(me)
        .expect("this process is readable")
        .footprint_bytes;

    // When
    let block = incompressible(DIRTIED);
    let after = read_process(me)
        .expect("this process is readable")
        .footprint_bytes;
    std::hint::black_box(&block);

    // Then — the allocator and the kernel round, so the growth is at least most of what was dirtied
    let grown = after.saturating_sub(before);
    assert!(
        grown >= 200 * 1024 * 1024,
        "dirtying 256 MiB grew the footprint by only {grown} bytes ({before} → {after})"
    );
}
