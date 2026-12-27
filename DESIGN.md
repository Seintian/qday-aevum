# Design Direction: AevumCoP Web Interface

Operational console for Confirmation of Payee (CoP), guarded `tUSD8` escrow, linear-cliff vesting, and atomic batch payroll on QDay Aevum Testnet (Chain ID `44005`).

- **Direction:** Crisp white and warm-sand `#f8f5f4` bands, `#151515` primary actions, teal `#215b4b` / mint `#e6f5ee` ok states, sharp `2px-4px` radii, and inset `1px` rings. Dark mode uses true black `#000000` with `#93fdb5` mint and `#ffef5c` warning accents.
- **Dial:** `ENERGY 2 / RHYTHM 3 / MOTION 1`

## Active Tokens (`web/styles.css`)

| Role | Light | Dark |
| --- | --- | --- |
| `--bg` | `#ffffff` | `#000000` |
| `--surface` | `#ffffff` | `#111416` |
| `--surface-muted` | `#f8f5f4` | `#1a1f22` |
| `--ink` | `#151515` | `#ffffff` |
| `--ink-muted` | `#525252` | `#b4b4b4` |
| `--rule` | `#dcdcdc` | `#2a3136` |
| `--border-strong` | `#6e6e6e` | `#717a80` |
| `--accent` | `#151515` | `#93fdb5` |
| `--accent-hover` | `#2f2f2f` | `#b2fec9` |
| `--accent-ink` | `#ffffff` | `#05190d` |
| `--brand-teal` | `#215b4b` | `#93fdb5` |
| `--status-ok` / bg / border | `#153d31` / `#e6f5ee` / `#29735c` | `#93fdb5` / `#0d1f14` / `#387d52` |
| `--status-warn` / bg / border | `#7c3f06` / `#fdf5e4` / `#c28d38` | `#ffef5c` / `#211e06` / `#8a7f18` |
| `--status-danger` / bg / border | `#991b1b` / `#fdefef` / `#c97f7f` | `#fca5a5` / `#261414` / `#853838` |

## Typography

Offline-safe system sans (`--font-sans` / `--font-display`) and system monospace (`--font-mono`) with zero external font requests.

## UX and Security Constraints

- Strict CSP: zero inline `<script>`, zero inline `<style>`, zero `style="..."`, zero `innerHTML`.
- Empty initial form inputs with plain placeholders, unit notes (`1 tUSD8 = 1,000,000 micro-units`), and explicit sample-loader buttons.
- Working Light/System/Dark toggle (explicit-only `localStorage`), ARIA tabs with arrow-key navigation, `16px` mobile inputs, `44px` tap targets, and non-color-only status labels.
