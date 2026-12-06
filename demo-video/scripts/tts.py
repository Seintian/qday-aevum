#!/usr/bin/env python3
"""Generates natural conversational voiceover MP3s via edge-tts and writes src/timeline.json."""

import asyncio
import json
import math
import pathlib
import shutil
import subprocess
import edge_tts

VOICE = "en-US-BrianMultilingualNeural"
FPS = 30
PAD_SECONDS = 0.65

SCENES = [
    {
        "id": "intro",
        "kind": "intro",
        "title": "AevumCoP",
        "subtitle": "Safer Stablecoin Payments & Programmable Payroll on QDay Aevum",
        "badge": "QDay Aevum Builder Challenge #1 • Chain 44005 • tUSD8",
        "narration": (
            "Sending stablecoins has one scary flaw: type one wrong character, or paste a spoofed address, "
            "and your money is gone for good. AevumCoP fixes that on QDay Aevum by bringing banking-style "
            "Confirmation of Payee together with guarded escrow and programmable payroll."
        ),
    },
    {
        "id": "cop-poison",
        "kind": "shot",
        "shot": "shots/01-cop-poison.png",
        "title": "Catching Address-Poisoning Before You Send",
        "badge": "Instant Lookalike Warning",
        "narration": (
            "Attackers often send fake transactions from lookalike wallets that share the exact same "
            "first and last characters as a real contact. When someone pastes that spoofed address here, "
            "AevumCoP flags it right away and tells you which real contact is being impersonated."
        ),
    },
    {
        "id": "cop-register",
        "kind": "shot",
        "shot": "shots/02-cop-register.png",
        "title": "Private Payee Verification Without Exposing Names",
        "badge": "Payee: Seintian Treasury (0x354C...Ef82)",
        "narration": (
            "To make payments verifiable without putting private names on a public blockchain, "
            "recipients register a cryptographic commitment tied to their wallet. "
            "Here, we register our MetaMask wallet as Seintian Treasury in one click."
        ),
    },
    {
        "id": "escrow-prepare",
        "kind": "shot",
        "shot": "shots/03-escrow-prepare.png",
        "title": "Guarded tUSD8 Escrow on Chain 44005",
        "badge": "Escrow → Seintian Treasury • Chain 44005",
        "narration": (
            "Once a payee is verified, AevumCoP prepares the tUSD8 escrow transaction directly for MetaMask "
            "on QDay Aevum Testnet. Even on-chain, the smart contract double-checks the payee's identity "
            "and refuses the transfer if anything doesn't match."
        ),
    },
    {
        "id": "vesting",
        "kind": "shot",
        "shot": "shots/04-vesting.png",
        "title": "Streaming Payroll With Built-In Cliff & Safety",
        "badge": "Fair Contractor Payouts",
        "narration": (
            "For ongoing contractor payroll, teams can stream tUSD8 over time with a cliff and end date. "
            "Workers can claim what they have earned at any moment, and if a contract ever ends early, "
            "everything already earned stays protected while only the unvested remainder returns to the employer."
        ),
    },
    {
        "id": "batch",
        "kind": "shot",
        "shot": "shots/05-batch.png",
        "title": "All-or-Nothing Batch Payroll",
        "badge": "Verified: Seintian Treasury + Alice • Spoof Blocked",
        "narration": (
            "Paying a whole team at once? AevumCoP screens every row in the payroll batch before settlement, "
            "approving verified wallets like Seintian Treasury while catching spoofed rows automatically. "
            "On-chain, batch payouts are atomic—if a single recipient fails verification, no funds leave your wallet."
        ),
    },
    {
        "id": "outro",
        "kind": "outro",
        "title": "Ready to Run Anywhere on QDay Aevum",
        "badge": "Open Source Apache-2.0 • github.com/Seintian/qday-aevum",
        "narration": (
            "AevumCoP is open source under Apache 2.0, fully tested end to end, and packaged in a tiny "
            "ready-to-run Docker container. Check out the repo on GitHub and try safer tUSD8 payments on QDay Aevum."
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
    if audio_dir.exists():
        shutil.rmtree(audio_dir)
    audio_dir.mkdir(parents=True, exist_ok=True)
    timeline = []

    for idx, scene in enumerate(SCENES, start=1):
        fname = f"{idx:02d}-{scene['id']}.mp3"
        out_path = audio_dir / fname
        comm = edge_tts.Communicate(scene["narration"], VOICE, rate="+0%")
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
