//! Runtime-facing helpers for native, wasm, and deterministic test adapters.
//!
//! Phase 3A keeps this facade intentionally small. Queue driving, task
//! scheduling, and cancellation live in later Phase 3 subphases.

#[cfg(test)]
pub mod test;
