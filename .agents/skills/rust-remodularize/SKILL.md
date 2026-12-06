---
name: rust-remodularize
description: >-
  Use this skill after every iteration of code changes to re-modularize and refactor
  Rust crates into atomic symbols, cohesive modules, and advanced SE patterns.
---

# Post-Iteration Rust Re-Modularization

## Checklist
1. **Symbol & Module Atomicity:**
   - Ensure each file owns a single cohesive responsibility (target `< 250` LOC per file, `< 60` LOC per function, cognitive complexity `<= 15` per `clippy.toml`).
   - Split mixed domain logic, transport/IO, and policy rules into dedicated submodules or workspace crates.
2. **SE Pattern Enforcement:**
   - **Type-State Pipeline:** Encode illegal state transitions out of existence via zero-sized marker types and `PhantomData`.
   - **Strategy Pattern:** Abstract pluggable algorithms (policies, settlement rails, hashers, signers) behind minimal traits.
   - **Farm Task Parallelism:** Structure independent batch workloads (e.g., signature verification, payment batching) as emitter → worker pool → collector pipelines with bounded channels and backpressure.
   - **Platform-Agnostic Hardware Acceleration:** Isolate SIMD / hardware-accelerated kernels behind safe, portable feature-detected abstractions with scalar fallbacks (while keeping `unsafe_code = "forbid"` in high-level crates).
3. **Idiomatic Hygiene:**
   - Verify zero `unwrap()`, `expect()`, `panic!()`, `todo!()`, `unimplemented!()`, or unchecked indexing.
   - Prefer iterators, newtypes, `const fn`, `#[must_use]`, and borrowed slices over unnecessary clones.
4. **Validation:**
   - Run `cargo clippy --workspace --all-targets -- -D warnings` and `cargo machete`.
   - Update `docs/ARCHITECTURE.md` and Rustdoc if module boundaries changed.
