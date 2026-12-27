# Design Direction: AevumCoP Web Interface

## Identity & Tone

Operational Confirmation of Payee (CoP), guarded `tUSD8` escrow, and payroll verification interface for the QDay Aevum Testnet (Chain ID 44005). Styled after a quiet institutional clearing ledger rather than a dark-neon Web3 template.

- **Design Read:** Treasury verification and guarded stablecoin settlement console for hackathon judges and operators, in a calm clearing-ledger style.
- **Dial:** `ENERGY 1 / RHYTHM 2 / MOTION 1`

## Palette (2 neutral cores + 1 accent)

All text pairings verified >= 4.5:1 (WCAG AA) and interactive borders >= 3.0:1 using `contrast-check.py`.

| Role | Light (Treasury Paper) | Dark (Clearing Slate) | Purpose |
| --- | --- | --- | --- |
| `--bg` | `#F6F7F5` | `#101417` | Page canvas |
| `--surface` | `#FFFFFF` | `#171D21` | Header, cards, form panels |
| `--surface-muted` | `#ECEFEA` | `#20282E` | Result boxes, read-only labels |
| `--ink` | `#11161A` | `#EBF0EE` | Primary headings and body copy |
| `--ink-muted` | `#49545C` | `#9BA8B0` | Labels, metadata, helper copy |
| `--rule` | `#D7DDD7` | `#2C363E` | Hairline dividers |
| `--border-strong` | `#6B767E` | `#69767F` | Interactive borders (3:1+) |
| `--accent` | `#1D4F45` | `#6CC0B0` | Primary actions, active tab, focus ring |
| `--accent-hover` | `#153B33` | `#88D0C2` | Hover state for primary buttons |
| `--accent-ink` | `#FFFFFF` | `#101417` | Text on `--accent` fill |
| `--status-ok` | `#166534` | `#6EE7A0` | Verified exact match / valid state |
| `--status-warn` | `#92400E` | `#FCD34D` | Warning / wallet-required state |
| `--status-danger` | `#991B1B` | `#FCA5A5` | Address poisoning / validation error |

## Typography (offline-safe, zero network fetch)

- **UI / Headings (`--font-sans`):** `system-ui, -apple-system, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif` (native legibility, zero external CDN requests).
- **Addresses / Telemetry / Output (`--font-mono`):** `ui-monospace, "SFMono-Regular", Menlo, Monaco, Consolas, monospace` with `tabular-nums`.

## Constraints & Security Alignment

- Strict CSP compatibility: zero inline `<script>`, zero inline `<style>`, zero `style="..."` attributes.
- Zero `innerHTML`, `outerHTML`, or `document.write`; all dynamic output rendered via `createElement` + `textContent`.
- Flat `1px` rules, `4px` to `6px` radii, zero pill badges, zero gradients, zero glow, zero glassmorphism.
- Working Light / System / Dark theme toggle writing `localStorage` only after explicit user interaction.
- Accessible tabs (`role="tab"`, `aria-selected`, arrow-key navigation), explicit `<label for>`, `16px` mobile inputs, `44px` mobile touch targets, non-color-only status prefixes, and `prefers-reduced-motion: reduce`.
