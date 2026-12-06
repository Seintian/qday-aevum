//! Command-line entrypoint, hardware profiler (`hw`), and empirical parameter-sweep
//! benchmarker (`bench [--sweep]`) for AevumCoP.

use std::io::{self, Write};
use std::process::ExitCode;
use std::time::Instant;

use aevum_core::{
    AevumNetwork, CoreError, EvmAddress, HardwareProfile, IdentityCommitment, PayeeDirectorySoa,
    PayrollBatchSoa, PerTxCapPolicy, TUsd8Amount, TuningConfig, VestingBatchSoa, VestingSchedule,
    verify_batch_adaptive,
};

fn print_info() -> io::Result<()> {
    let net = AevumNetwork::testnet();
    let mut out = io::stdout().lock();
    writeln!(
        out,
        "QDay Aevum Testnet | chain_id={} | rpc={} | tUSD8={} (decimals={})",
        net.chain_id, net.rpc_url, net.tusd8_contract, net.tusd8_decimals
    )
}

fn print_hw() -> Result<(), String> {
    let hw = HardwareProfile::detect();
    let tuning = TuningConfig::from_hardware(&hw);
    let payload = serde_json::json!({ "hardware": hw, "tuning": tuning });
    let text = serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?;
    writeln!(io::stdout().lock(), "{text}").map_err(|e| e.to_string())
}

fn build_bench_fixture(
    contacts: usize,
    batch_size: usize,
    tuning: &TuningConfig,
) -> Result<(PayeeDirectorySoa, PayrollBatchSoa, VestingBatchSoa), CoreError> {
    let mut dir = PayeeDirectorySoa::with_capacity(contacts, tuning, 10);
    let mut batch = PayrollBatchSoa::with_capacity(batch_size);
    let mut vesting = VestingBatchSoa::with_capacity(batch_size);

    let mut first_addr = EvmAddress::from_bytes([0x11_u8; 20]);
    let mut first_commit = IdentityCommitment::derive("Contact 0", "bench");

    for idx in 0..contacts {
        let mut raw = [0_u8; 20];
        let id_bytes = u64::try_from(idx).unwrap_or(0).to_be_bytes();
        for (dst, &src) in raw.iter_mut().zip(id_bytes.iter()) {
            *dst = src;
        }
        if let Some(last) = raw.last_mut() {
            *last = u8::try_from(idx & 0xff).unwrap_or(0);
        }
        let addr = EvmAddress::from_bytes(raw);
        let commit = IdentityCommitment::derive("Bench Contact", &idx.to_string());
        if idx == 0 {
            first_addr = addr;
            first_commit = commit;
        }
        dir.register(addr, commit);
    }

    let amount = TUsd8Amount::from_micro_units(250_000)?;
    for idx in 0..batch_size {
        batch.push(first_addr, amount, first_commit)?;
        let start = u64::try_from(idx % 100).unwrap_or(0);
        vesting.push(
            VestingSchedule::new(amount, start, start + 50, start + 100)?,
            0,
        );
    }

    Ok((dir, batch, vesting))
}

fn sweep_batch_configs(
    batch: &PayrollBatchSoa,
    dir: &PayeeDirectorySoa,
    default_tuning: TuningConfig,
    worker_candidates: &[usize],
    chunk_candidates: &[usize],
) -> Result<(u128, TuningConfig), String> {
    let policy = PerTxCapPolicy {
        max_micro_units: 1_000_000,
    };
    let mut out = io::stdout().lock();
    let mut best_us = u128::MAX;
    let mut best_cfg = default_tuning;

    for &workers in worker_candidates {
        for &chunk_elems in chunk_candidates {
            let cfg = TuningConfig {
                max_workers: workers,
                parallel_threshold: if workers == 1 { usize::MAX } else { 64 },
                chunk_elems,
                ..default_tuning
            };
            let t0 = Instant::now();
            let report =
                verify_batch_adaptive(batch, dir, &policy, &cfg).map_err(|e| e.to_string())?;
            let us = t0.elapsed().as_micros();
            writeln!(
                out,
                "[batch-soa] rows={} workers={} chunk={} elapsed_us={} approved={}",
                batch.len(),
                report.workers_used,
                chunk_elems,
                us,
                report.approved_count
            )
            .map_err(|e| e.to_string())?;
            if us < best_us {
                best_us = us;
                best_cfg = cfg;
            }
        }
    }
    Ok((best_us, best_cfg))
}

fn run_bench(sweep: bool) -> Result<(), String> {
    let hw = HardwareProfile::detect();
    let default_tuning = TuningConfig::from_hardware(&hw);
    let (dir, batch, vesting) =
        build_bench_fixture(2_048, 10_000, &default_tuning).map_err(|e| e.to_string())?;

    let mut out_claimable = vec![0_u128; vesting.len()];
    let t_vest = Instant::now();
    let total_claimable = vesting
        .evaluate_claimable_into(75, &mut out_claimable)
        .map_err(|e| e.to_string())?;
    writeln!(
        io::stdout().lock(),
        "[vesting-soa] streams={} elapsed_us={} total_claimable={}",
        vesting.len(),
        t_vest.elapsed().as_micros(),
        total_claimable
    )
    .map_err(|e| e.to_string())?;

    let mut worker_candidates = if sweep {
        vec![1, 2, 4, hw.logical_cpus]
    } else {
        vec![1, hw.logical_cpus]
    };
    worker_candidates.sort_unstable();
    worker_candidates.dedup();
    worker_candidates.retain(|&w| w >= 1 && w <= hw.logical_cpus);

    let chunk_candidates: &[usize] = if sweep {
        &[128, 256, 512, 1024]
    } else {
        &[default_tuning.chunk_elems]
    };

    let (best_us, best_cfg) = sweep_batch_configs(
        &batch,
        &dir,
        default_tuning,
        &worker_candidates,
        chunk_candidates,
    )?;

    writeln!(
        io::stdout().lock(),
        "[best-config] elapsed_us={best_us} workers={} chunk_elems={}",
        best_cfg.max_workers,
        best_cfg.chunk_elems
    )
    .map_err(|e| e.to_string())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let res = match args.first().map(String::as_str) {
        None | Some("info") => print_info().map_err(|e| e.to_string()),
        Some("hw") => print_hw(),
        Some("bench") => {
            let sweep = args.iter().any(|a| a == "--sweep");
            run_bench(sweep)
        }
        Some(other) => Err(format!(
            "unknown subcommand '{other}' (expected: info | hw | bench [--sweep])"
        )),
    };

    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            let _ = writeln!(io::stderr().lock(), "error: {err}");
            ExitCode::FAILURE
        }
    }
}
