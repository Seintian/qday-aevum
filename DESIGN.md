# Design Direction: AevumCoP Web Interface

> Updated with live `antislop-pixel` reference measurements (2026-12-27). The current `web/styles.css` still runs the interim Treasury Paper theme under **Current Implementation**; the **Measured Reference Direction** below is ready for confirmation before rebuilding visuals.

## Identity & Tone

Operational Confirmation of Payee (CoP), guarded `tUSD8` escrow, streaming vesting, and atomic batch payroll verifier on QDay Aevum Testnet (Chain ID 44005).

- **Design Read:** Institutional payment-clearing and verification console modeled on enterprise treasury instruments (sharp geometry, stark ink CTAs, mint-highlighted verification states, side-by-side JSON inspection).
- **Target Dial (Reference Direction):** `ENERGY 2 / RHYTHM 3 / MOTION 1`
- **Current Live Dial:** `ENERGY 1 / RHYTHM 2 / MOTION 1`

## Reference Candidates Evaluated (`antislop-pixel`)

| Candidate | Status | Viewport Captured | What It Contributes / Why Chosen or Rejected |
| --- | --- | --- | --- |
| `https://www.moderntreasury.com` | **Primary** | `1520x848` (`6145px` full, dsf `1.25`, 866 elements) | Pure `#ffffff` + warm sand `#f8f5f4` bands, stark `#151515` primary CTAs, deep teal `#29735c`/`#215b4b` + soft mint `#bae0cf` operational highlights, **sharp `2px-4px` corners** (25x `2px` measured), inset `1px` crisp rings, and paired JSON request/response inspector panels. Matches CoP verification + calldata preparation directly. |
| `https://tigerbeetle.com` | **Secondary (dark mode)** | `1520x848` (`15077px` full, dsf `1.25`, 2707 elements) | True `#000000` high-contrast systems canvas, crisp `2px-6px` radii (122x `6px`, 109x `2px`), `#93fdb5` mint/green ok signal, `#ffef5c` warning yellow, tight tabular developer layout. Useful reference strictly for dark mode without copying neon violet/purple text (`#9e8cfc`). |

## Measured Reference Tokens (`https://www.moderntreasury.com`)

Extracted strictly by `antislop-pixel` `capture.py` + `spec.py` (unmeasured properties omitted):

```css
:root {
  --color-bg: #ffffff;
  --color-surface-1: #151515;
  --color-surface-2: #f8f5f4;
  --color-surface-3: #bae0cf;
  --color-surface-4: #f0f8f9;
  --color-surface-5: #f9f6f8;
  --color-text: #000000;
  --color-text-2: rgba(255, 255, 255, 0.6);
  --color-text-3: #151515;
  --color-text-4: #ffffff;
  --color-border: rgba(21, 21, 21, 0.2);
  --color-border-2: #dcdcdc;
  --color-border-3: rgba(21, 21, 21, 0.13);
  --color-accent: #29735c;
  --font-body: mt-sans, ui-sans-serif, system-ui, sans-serif;
  --font-display: mt-neue-display, ui-sans-serif, system-ui, sans-serif;
  --font-mono: mt-mono, ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  --text-h1: 71px;
  --text-h2: 47px;
  --text-h3: 32px;
  --text-body: 16px;
  --leading-body: 24px;
  --radius-sm: 2px;
  --radius-md: 4px;
  --radius-lg: 6px;
  --radius-xl: 8px;
  --space-gap-1: 2px;
  --space-gap-2: 4px;
  --space-gap-3: 8px;
  --space-gap-4: 12px;
  --space-gap-5: 16px;
  --shadow-1: rgb(21, 21, 21) 0px 0px 0px 1px inset;
  --shadow-3: rgba(0, 0, 0, 0.1) 0px 4px 6px -1px, rgba(0, 0, 0, 0.1) 0px 2px 4px -2px;
}
```

### Secondary Dark-Mode Reference (`https://tigerbeetle.com`)

```css
:root {
  --color-bg: #000000;
  --color-surface-1: #93fdb5;
  --color-surface-3: rgba(255, 255, 255, 0.05);
  --color-surface-5: #ffef5c;
  --color-text: #ffffff;
  --color-text-2: #ededed;
  --color-text-3: #b4b4b4;
  --radius-sm: 2px;
  --radius-md: 4px;
  --radius-lg: 5px;
  --radius-xl: 6px;
}
```

### Font & Visual Hygiene Notes

- `mt-sans`, `mt-neue-display`, and `mt-mono` are proprietary Modern Treasury fonts; substitute offline-safe native system sans + monospace (zero CDN requests, strict CSP `default-src 'self'`).
- Use `#151515` for primary buttons in light mode and `#bae0cf` / `#f0f9f5` for subtle verified surface washes with `#215b4b` / `#151515` ink, giving AevumCoP a distinct treasury-clearing look from both `fasterthanli.me` (`#2454cf` cobalt) and `juicebox.money` (`#fff7e8` warm cream + `#4864c8`).
- In dark mode, keep `#101417` / `#000000` crisp surfaces with mint `#93fdb5` / `#6ee7a0` and amber `#ffef5c` semantic signals; skip TigerBeetle's purple accents (`#9e8cfc`).

## Current Implementation (Active Until Rebuild Confirmed)

| Role | Light (Treasury Paper) | Dark (Clearing Slate) |
| --- | --- | --- |
| `--bg` | `#F6F7F5` | `#101417` |
| `--surface` | `#FFFFFF` | `#171D21` |
| `--surface-muted` | `#ECEFEA` | `#20282E` |
| `--ink` | `#11161A` | `#EBF0EE` |
| `--ink-muted` | `#49545C` | `#9BA8B0` |
| `--rule` | `#D7DDD7` | `#2C363E` |
| `--border-strong` | `#6B767E` | `#69767F` |
| `--accent` | `#1D4F45` | `#6CC0B0` |
| `--accent-hover` | `#153B33` | `#88D0C2` |
| `--accent-ink` | `#FFFFFF` | `#101417` |

## UX & Security Constraints

- Strict CSP compatibility: zero inline `<script>`, zero inline `<style>`, zero `style="..."`, zero `innerHTML`.
- Never silently pre-fill magic hex addresses, salts, amounts, or JSON blobs into form inputs; start empty with plain placeholders, unit notes (`1 tUSD8 = 1,000,000 micro-units`), brief context explaining seeded demo payees, and explicit `Load sample ...` buttons.
- Working Light/System/Dark toggle (explicit-only `localStorage`), accessible ARIA tabs with arrow-key navigation, `16px` mobile inputs, `44px` tap targets, and non-color-only status prefixes.
