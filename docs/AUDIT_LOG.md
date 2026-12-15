# Per-Project Audit Log

**This file is the audit log for the `keyflow` project.** The text below is the
template header retained from the skill's `audit-log.md`; entries are appended
at the end.

Per-project audit history. **Read this file before auditing this project again** — it reveals patterns, recurring issues, and project evolution over time.

## Purpose

This file tracks the audit history of this specific project:
1. **Project evolution** — track whether the project is improving or degrading
2. **Recurring issues** — identify persistent problems
3. **Gotcha validation** — real audit findings feed back into `references/gotchas.md`

## Summary Table

| Date | Project | Mode | 🔴 | 🟠 | 🟡 | 🔵 | Health | Notes |
|------|---------|------|-----|-----|-----|-----|--------|-------|
| 2026-12-15 | keyflow | single-crate | 2 | 3 | 3 | 2 | 🔴 | 6 RUSTSEC advisories, fmt gate failing, 37 unsafe FFI blocks, single-crate 5726 LoC |
| 2026-12-15 | keyflow | single-crate | 1 | 1 | 4 | 2 | 🔴 | 核验轮次：C1/S1 已解决，S5 降至 1 条 macOS 目标告警，G1 从 5 文件降至 4 文件 |

## Findings Log

Each audit appends its findings here:

```
### 2026-12-15 — single-crate

**Health:** 🔴
**Key findings:**
- MIGRATE-1: Critical OPEN -- single-crate 5726 LoC / 36 files, no [workspace] @ Cargo.toml
- S5: Critical OPEN -- 6 RUSTSEC advisories (anyhow 1.0.102, rustix 1.1.4, memmap2 0.8.0, serde_json 1.0.150 x3, clipboard-win 5.4.1 yanked) @ Cargo.lock
- S1: High OPEN -- 37 unsafe FFI blocks with zero SAFETY comments (Windows modules) @ src/autostart.rs, src/clipboard_holder.rs, src/hotkey/windows.rs, src/input/win.rs, src/windows_ipc.rs, src/bin/keyflow-agent.rs
- G1: High OPEN -- cargo fmt -- --check fails on 5 files @ src/cli/bind.rs, src/cli/config_cmd.rs, src/input/keyboard.rs, src/input/mouse.rs, src/provider/static_provider.rs
- C1: High OPEN -- unwrap() outside tests (2 calls on one line) @ src/cli/bind.rs:87
- C9: Medium OPEN -- 44 println!/eprintln! outside tests (mostly CLI user-facing output) @ src/autostart.rs, src/cli/*.rs, src/bin/keyflow-agent.rs
- G4: Medium OPEN -- floating 'stable' toolchain in CI, no rust-toolchain.toml @ .github/workflows/release.yml
- G5: Medium OPEN -- 2 CI build commands not verified locally (musl target, windows-agent feature) @ .github/workflows/release.yml
- C5: Low RECLASSIFIED (High->Low) -- main.rs 36 lines, pure wiring @ src/main.rs:1
- C10: Low RECURRING (from 2026-06-17 report) -- TODO macOS implementation @ src/hotkey/mod.rs:47
**Gate parity (G1–G5):** G1 fail (`cargo fmt -- --check`), G2 pass (`cargo clippy -- -D warnings`), G3 pass (`cargo test`, 69 tests), G4 warn (floating stable), G5 warn (2 unverified CI build commands)
**Recurring from last audit:** C10 (TODO marker, prior report 2026-06-17)
**New this audit:** MIGRATE-1, S5, S1, G1, C1, C9, G4, G5, C5
**Resolved since last audit:** none
**Adversarial pass:** Material gaps found (S5 reachability notes, C5 downgraded per main.rs gotcha, C9 CLI-output note added)
```

```
### 2026-12-15 — single-crate（核验轮次）

**Health:** 🔴
**Key findings:**
- MIGRATE-1: Critical OPEN -- single-crate 5726 LoC / 36 files, no [workspace] @ Cargo.toml
- G1: High OPEN -- cargo fmt -- --check fails on 4 files (bind.rs fixed) @ src/cli/config_cmd.rs, src/input/keyboard.rs, src/input/mouse.rs, src/provider/static_provider.rs
- S5: Medium RECLASSIFIED (Critical->Medium) -- remaining RUSTSEC-2026-0186 memmap2 0.8.0 via enigo/xkbcommon, only non-linux/windows (macOS) target; cargo audit exits 0 (1 allowed warning) @ Cargo.lock
- C9: Medium RECURRING -- 44 println!/eprintln! outside tests @ src/autostart.rs, src/cli/*.rs, src/bin/keyflow-agent.rs
- G4: Medium RECURRING -- floating 'stable' toolchain in CI @ .github/workflows/release.yml
- G5: Medium RECURRING -- 2 CI build commands not verified locally @ .github/workflows/release.yml
- C5: Low RECURRING -- main.rs 36 lines, pure wiring @ src/main.rs:1
- C10: Low RECURRING -- TODO macOS implementation @ src/hotkey/mod.rs:47
- C1: High RESOLVED -- unwrap() removed from src/cli/bind.rs
- S1: High RESOLVED -- all 37 unsafe blocks now have // SAFETY: comments (0 missing)
**Gate parity (G1–G5):** G1 fail (`cargo fmt -- --check`, 4 files), G2 pass (`cargo clippy -- -D warnings`), G3 pass (`cargo test`, 69 tests), G4 warn (floating stable), G5 warn (2 unverified CI build commands)
**Recurring from last audit:** C9, G4, G5, C5, C10, MIGRATE-1, G1
**New this audit:** none
**Resolved since last audit:** C1, S1, 5 of 6 S5 advisories (anyhow 1.0.105, rustix 1.1.6, serde_json 1.0.157, clipboard-win 5.5.0); G1 partially (bind.rs formatted)
**Adversarial pass:** Material gaps found (S1 script still flags unsafe blocks despite SAFETY comments — checked manually, 0 missing; S5 downgraded per cargo-audit gotcha)
```

Status values:
- `OPEN`: Evidence supports the finding in the current audit.
- `RECLASSIFIED`: Adversarial pass changed the severity or category.
- `FALSE-POSITIVE`: Evidence does not support reporting the finding.
- `RECURRING`: Same finding, same severity, seen in a previous audit. Re-reported
  deliberately. Repetition never raises the severity — see `references/gotchas.md`.
- `RESOLVED`: Finding no longer appears and the relevant check was covered.

There is intentionally no "accepted" or "waived" status. The audit cannot know
what the owner has decided, and re-reports findings either way. Whether a durable
finding still matters is the owner's call, not the audit's.

## Gotcha Validation Log

| Date | Gotcha ID | Discovery Context | Action |
|------|-----------|-------------------|--------|
| 2026-12-15 | CLI println vs C9 | 44 `println!` in a CLI tool are user-facing stdout output, not debug residuals; checklist C9 has no CLI exception and gotchas.md has no entry for it. Reported as Medium with a note that it is a convention/tool-shape mismatch. | Consider adding a CLI-tool gotcha to references/gotchas.md (not modified in this run) |

## How to Use This File

**Before auditing:** Read this file to see what was flagged before and whether it was resolved.

**After auditing:** Append findings. If you discovered a new false positive or a gotcha that was missing from `references/gotchas.md`, log it in the Gotcha Validation section AND update gotchas.md.

**Recurring findings:** mark them `RECURRING` and re-report them at the same
severity. Never escalate because a finding is old — see `references/gotchas.md` →
Recurring Issues. There is no "owner accepted" status by design.
