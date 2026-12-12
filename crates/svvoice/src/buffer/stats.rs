#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct AudioBufferStats {
    pub active_slots: usize,
    pub free_slots: usize,
    pub retired_slots: usize,
    pub acquire_count: u64,
    pub release_count: u64,
    pub stale_resolution_count: u64,
}
