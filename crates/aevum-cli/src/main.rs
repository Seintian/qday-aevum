//! Command-line entrypoint for QDay Aevum stablecoin workflows.

use std::io::{self, Write};
use std::process::ExitCode;

use aevum_core::AevumNetwork;

fn run() -> io::Result<()> {
    let net = AevumNetwork::testnet();
    let mut stdout = io::stdout().lock();
    writeln!(
        stdout,
        "QDay Aevum Testnet | chain_id={} | rpc={} | tUSD8={} (decimals={})",
        net.chain_id, net.rpc_url, net.tusd8_contract, net.tusd8_decimals
    )
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            let _ = writeln!(io::stderr().lock(), "error: {err}");
            ExitCode::FAILURE
        }
    }
}
