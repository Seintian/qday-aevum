---
name: slurm-offload
description: >-
  Use this skill when offloading compute-heavy Rust builds, benchmarks, fuzzing, or
  large test suites to the configured SLURM cluster (ssh $SLURM_HOST)
  while strictly obeying upstream rules and the 21k soft inode quota under $HOME.
---

# SLURM Cluster Offload Runbook

- **Cluster:** `ssh $SLURM_HOST`
- **Hard Constraint:** `$HOME` has a **21,000 soft inode limit**! A single Rust `target/` directory or `~/.cargo` cache can easily exceed 21k inodes if placed under `$HOME`.

## Mandatory Pre-Flight Protocol
1. **Check Quota First (Every Time):**
   ```bash
   ssh $SLURM_HOST "quota -v"
   ```
   Abort immediately if current inode usage is within 3,000 inodes of the 21k soft limit until cleaned up.
2. **Never Put `target/` or Cargo Caches in `$HOME`:**
   - Inspect available node-local scratch/tmp (e.g., `/tmp/$USER` or `$SLURM_TMPDIR`) inside your `sbatch` script.
   - Export:
     ```bash
     export CARGO_TARGET_DIR="${SLURM_TMPDIR:-/tmp/$USER}/qday-target"
     export CARGO_HOME="${SLURM_TMPDIR:-/tmp/$USER}/cargo-home"
     ```
   - Sync only tracked source files (never `.git/` bloat or local `target/`): use `git archive` or `rsync --exclude target --exclude .git`.
3. **Respect Upstream Cluster Rules:**
   - Never run heavy compilations or benchmarks on the login node; always submit via `srun` / `sbatch` with explicit `--time`, `--cpus-per-task`, and `--mem` limits.
4. **Mandatory Post-Run Cleanup:**
   - Retrieve only concise test/benchmark summaries (`--quiet` / tail).
   - Remove temporary build directories and re-run `quota -v` to confirm inode count returned to baseline.
