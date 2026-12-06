# Architecture & Software Engineering Blueprint

## 1. Design Philosophy
This workspace enforces **atomic modularity**, **compile-time invariant verification**, and **root-cause error handling** across all crates.

## 2. Core Patterns

### Type-State Pipeline (`aevum-core::pipeline`)
Illegal state transitions (such as settling an unauthorized payment) are unrepresentable at compile time:
```text
Payment<Draft> --[authorize(&impl GuardrailPolicy)]--> Payment<Authorized>
                                                              |
                                         [settle(&impl SettlementStrategy)]
                                                              v
                                                      Payment<Settled>
```

### Strategy Pattern (`GuardrailPolicy`, `SettlementStrategy`)
Policy enforcement (spending caps, allowlists, time windows, agent session scopes) and settlement backends (dry-run simulator, Aevum JSON-RPC EVM rail, ERC-4337 paymaster rail) are decoupled behind minimal traits.

### Farm Task Parallelism (Batch & Verification Workloads)
When batching independent operations (e.g., verifying multiple payment intents, merkle proofs, or signature batches), organize execution as a structured **Farm** (emitter → bounded channel → worker pool → collector) with explicit backpressure and deterministic error aggregation.

### Platform-Agnostic Hardware Acceleration
Any compute-intensive cryptographic or hashing kernel must be isolated behind a safe trait with compile-time/runtime feature selection and a portable scalar fallback, preserving `unsafe_code = "forbid"` in all domain crates.

## 3. Workspace Crates
| Crate | Responsibility |
| :--- | :--- |
| `aevum-core` | Pure domain types (`TUsd8Amount`, `AevumNetwork`), `CoreError`, Type-State `Payment<S>`, Strategy traits. |
| `aevum-cli` | Thin CLI adapter delegating all business logic to `aevum-core`. |

## 4. Error-Handling Invariants
- Zero `unwrap()`, `expect()`, `panic!()`, `todo!()`, `unimplemented!()`, or unchecked indexing.
- Every fallible boundary maps to a root-cause variant in `CoreError` (or crate-specific error enum).
- Checked arithmetic (`checked_add`, `checked_sub`, `checked_mul`) is mandatory for all `tUSD8` micro-unit calculations.
