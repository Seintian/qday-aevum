#!/usr/bin/env python3
"""Generates neural voiceover MP3s via edge-tts and writes exact frame-synced src/timeline.json."""

import asyncio
import json
import math
import pathlib
import subprocess
import edge_tts

VOICE = "en-US-AndrewNeural"
FPS = 30
PAD_SECONDS = 0.7

SCENES = [
    {
        "id": "intro",
        "kind": "intro",
        "title": "AevumCoP",
        "subtitle": "Confirmation of Payee, Guarded Escrow & Streaming Payroll on QDay Aevum",
        "badge": "QDay Aevum Builder Challenge #1 • Chain ID 44005 • tUSD8",
        "narration": (
            "Welcome to AevumCoP, a hardware-adaptive Confirmation of Payee, guarded escrow, "
            "and streaming payroll platform built in safe Rust and Solidity for the QDay Aevum Testnet."
        ),
    },
    {
        "id": "cop-poison",
        "kind": "shot",
        "shot": "shots/01-cop-poison.png",
        "title": "Stopping Address-Poisoning Attacks in Under 1 Microsecond",
        "badge": "SWAR Packed u64 Edge Keys • 16/16 Lookalike Nibbles Blocked",
        "narration": (
            "Stablecoin transfers are irreversible. Address-poisoning attacks spoof the visible "
            "first and last bytes of a trusted contact. Here, AevumCoP packs address edges into "
            "L1-cache-dense 64-bit keys and catches a 16-of-16 lookalike spoof in under one microsecond."
        ),
    },
    {
        "id": "cop-valid",
        "kind": "shot",
        "shot": "shots/02-cop-valid.png",
        "title": "Constant-Time Confirmation of Payee Verification",
        "badge": "Zero-Alloc Keccak-256 • Constant-Time ct_eq_32",
        "narration": (
            "When paying a legitimate registered recipient, AevumCoP derives the payee's cryptographic "
            "identity commitment through a zero-allocation stack buffer and verifies it in constant time "
            "before any funds move."
        ),
    },
    {
        "id": "escrow-prepare",
        "kind": "shot",
        "shot": "shots/03-escrow-prepare.png",
        "title": "Verified tUSD8 On-Chain Escrow on QDay Aevum",
        "badge": "Pure-Rust ABI Encoder • MetaMask EIP-1193 • Chain 0xABE5",
        "narration": (
            "Our Rust backend prepares verified ERC-20 approve and guarded escrow calldata for "
            "tUSD8 on Chain 44005. On-chain, AevumCoPVault reverts if the recipient's commitment "
            "does not match, protecting payers from irreversible loss."
        ),
    },
    {
        "id": "vesting",
        "kind": "shot",
        "shot": "shots/04-vesting.png",
        "title": "Deterministic Cliff & Linear Streaming Payroll",
        "badge": "Branchless Fixed-Point u128 • 15.6 ns / Stream",
        "narration": (
            "For contractor payroll, AevumCoP provides deterministic cliff and linear vesting streams "
            "in tUSD8. Branchless fixed-point math guarantees exact conservation of funds—every micro-unit "
            "is either vested to the payee or safely refundable on revocation."
        ),
    },
    {
        "id": "batch",
        "kind": "shot",
        "shot": "shots/05-batch.png",
        "title": "Hardware-Adaptive Parallel Batch Payroll",
        "badge": "Data-Oriented SoA • Cache-Padded Parallelism • Atomic Rollback",
        "narration": (
            "Before executing multi-recipient payroll, our Structure-of-Arrays verifier audits every row "
            "for CoP compliance and spending caps in microseconds. On-chain, batchGuardedPay is fully atomic: "
            "if even one recipient is spoofed, the entire batch safely reverts."
        ),
    },
    {
        "id": "outro",
        "kind": "outro",
        "title": "Engineered for Safety, Speed & Zero Attack Surface",
        "badge": "Open Source Apache-2.0 • github.com/Seintian/qday-aevum",
        "narration": (
            "Built with zero unsafe Rust, zero unwraps, 47 automated tests plus 256 Foundry fuzz runs, "
            "156 microseconds for ten thousand vesting streams, and a 13 megabyte read-only Distroless "
            "container. Explore AevumCoP on GitHub."
        ),
    },
]


def probe_duration(path: pathlib.Path) -> float:
    out = subprocess.check_output(
        [
            "ffprobe",
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
            str(path),
        ],
        text=True,
    ).strip()
    return float(out)


async def main() -> None:
    audio_dir = pathlib.Path("public/audio")
    audio_dir.mkdir(parents=True, exist_ok=True)
    timeline = []

    for idx, scene in enumerate(SCENES, start=1):
        fname = f"{idx:02d}-{scene['id']}.mp3"
        out_path = audio_dir / fname
        comm = edge_tts.Communicate(scene["narration"], VOICE, rate="+4%")
        await comm.save(str(out_path))
        dur = probe_duration(out_path)
        frames = math.ceil((dur + PAD_SECONDS) * FPS)
        entry = dict(scene)
        entry["audio"] = f"audio/{fname}"
        entry["durationSec"] = round(dur, 3)
        entry["frames"] = frames
        timeline.append(entry)
        print(f"Generated {fname} ({dur:.2f}s -> {frames} frames)")

    out_json = pathlib.Path("src/timeline.json")
    out_json.write_text(json.dumps({"fps": FPS, "scenes": timeline}, indent=2), encoding="utf-8")
    total_frames = sum(s["frames"] for s in timeline)
    print(f"Wrote src/timeline.json | total={total_frames} frames ({total_frames / FPS:.1f}s)")


if __name__ == "__main__":
    asyncio.run(main())
