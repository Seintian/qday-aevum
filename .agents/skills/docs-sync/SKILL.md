---
name: docs-sync
description: >-
  Use this skill during every iteration of code changes to keep Rustdoc, README.md,
  and docs/ strictly synchronized with the codebase.
---

# Mandatory Documentation Synchronization

Documentation is never optional and must ship in the same iteration as the code.

## Checklist
1. **Rustdoc Parity:**
   - Every `pub` module, struct, enum, variant, field, trait, and function has concise, accurate `//!` or `///` docs, including `# Errors` and `# Panics` sections where applicable.
   - Build docs with warnings denied:
     `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --quiet`
2. **Project Docs Parity:**
   - Update `docs/ARCHITECTURE.md` whenever modules, traits, Type-State transitions, or patterns change.
   - Update `README.md` whenever CLI flags, setup steps, or hackathon deliverables change.
   - Update `docs/CARGO_TOOLING.md` whenever new Cargo tools or scripts are integrated.
3. **Token-Efficient Verification:**
   - Verify no broken doc links or undocumented public symbols before committing.
