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
| 2026-12-15 | keyflow | single-crate | 1 | 0 | 3 | 1 | 🔴 | 第四轮/独立复审 #2：G1–G4 pass、G5 warn（报告矛盾已更正）；新增 linux_state Drop unlink 竞争窗口 Medium 与权限窗口 Low；C9/MIGRATE-1 保留 |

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

```
### 2026-12-15 — single-crate（第三轮 / 独立复审）

**Health:** 🔴（MIGRATE-1 仍按标准保留 Critical；本分支相关项全部通过）
**Key findings:**
- MIGRATE-1: Critical OPEN -- single-crate，owner 决策保持单 crate（CLI 工具，模块内保持高内聚低耦合） @ Cargo.toml
- C9: Medium RECURRING -- 49 println!/eprintln! outside tests，owner 决策按 Rust 官方 CLI 指南保留（stdout 用户输出/eprintln 错误/log 诊断） @ src/autostart.rs, src/cli/*.rs, src/bin/keyflow-agent.rs
- S5: RESOLVED -- cargo audit exit 0（0 vulnerability, 0 warning, 201 crates；enigo/xkbcommon/memmap2 已移除）
- S1: RESOLVED -- 38 处 unsafe 均有 // SAFETY: 注释
- C1: RESOLVED -- 非测试代码无 unwrap/expect
- G1: RESOLVED -- cargo fmt -- --check exit 0
- G4: RESOLVED -- rust-toolchain.toml 固定 1.96.0；ci.yml/release.yml 使用 dtolnay/rust-toolchain@1.96.0
- G5: RESOLVED -- musl build 与 Windows msvc clippy/xwin build 本地实际验证通过
- C5: RESOLVED -- main.rs 2 行
- C10: RESOLVED -- 移除 macOS TODO/unimplemented!，不支持平台返回明确错误
- 复审发现并修复：linux_state 单实例 TOCTOU（改用排他文件锁 File::try_lock）；状态目录 0700/状态文件 0600
**Gate parity (G1–G5):** G1 pass, G2 pass, G3 pass (69 tests), G4 pass, G5 pass
**Resolved since last audit:** S5, G1, G4, G5, C5, C10, plus linux_state 并发锁与权限加固
**New this audit:** none（剩余均为 owner 决策保留项）
**Adversarial pass:** 独立 audit 子代理完成脚本与构建复核；发现 linux_state 并发状态文件竞争窗口，已用文件锁修复并复测；记录 run_bw_status 管道/Windows 子进程超时等 Low observations
```

```
### 2026-12-15 — single-crate（第四轮 / 独立复审 #2）

**Health:** 🔴（MIGRATE-1 仍按标准保留 Critical）
**Key findings:**
- MIGRATE-1: Critical RECURRING/OPEN -- single-crate（owner 决策保持单 crate） @ Cargo.toml
- C9: Medium RECURRING -- 49 println!/eprintln! outside tests（owner 决策按 CLI 指南保留） @ src/autostart.rs, src/cli/*.rs, src/bin/keyflow-agent.rs
- G5: Medium OPEN -- ci-gate 输出 G5 warn（两条 CI 构建命令未被 gate pass 自动验证）；第三轮报告误标 G5=pass 导致 check-report R4 失败，本次已更正为 G5=warn；本地手工 musl build / Windows gnu clippy / msvc xwin build 均 exit 0 @ .github/workflows/ci.yml
- LINUX-STATE-1: Medium NEW -- StateGuard::drop 先 remove_file 后释放 File 锁，acquire 无 inode 校验，存在窄窗口可让两个 daemon 同时运行 @ src/linux_state.rs:117-121,131-139
- LINUX-STATE-2: Low NEW -- 状态文件/目录以默认 umask 创建并写入后才 chmod 0600/0700（且忽略 chmod 错误） @ src/linux_state.rs:128,131-148
- S5: RESOLVED -- cargo audit exit 0（0 vulnerability, 0 warning, 201 crates）
- S1: RESOLVED -- 38 处 unsafe 标记（37 unsafe 块 + 1 unsafe extern fn）均有紧邻 // SAFETY: 注释
- C1/C2/C5/C10: RESOLVED -- 非测试无 unwrap/expect；main.rs 2 行；无 TODO/unimplemented/panic
- G1/G2/G3/G4: RESOLVED -- fmt/clippy/test（69 tests）/toolchain 1.96.0 一致
**Gate parity (G1–G5):** G1 pass, G2 pass, G3 pass (69 tests), G4 pass, G5 warn
**Recurring from last audit:** MIGRATE-1, C9
**New this audit:** LINUX-STATE-1, LINUX-STATE-2（G5 为报告与证据不一致纠正后重新记录）
**Resolved since last audit:** 无新增（S5/S1/C1/C2/C5/C10/G1/G2/G3/G4 保持已解决）
**Adversarial pass:** 独立子代理只读复核 scripts 与全部构建/交叉检查；发现报告 G5=pass 与 gate.jsonl G5=warn 矛盾并修复报告；实测 status 无 bw 分支即时返回、假慢 bw 2.023s 超时；逐处核对 SAFETY 注释；记录 linux_state Drop unlink 竞争窗口与权限时机、docs/HANDOVER.md:80 旧 create_new 描述
```

```
### 2026-12-15 — 第四轮修复与 Linux/Windows 真机验证

**Status:** 独立复审发现的 LINUX-STATE-1/2 已修复并复测；MIGRATE-1/C9/G5 保留记录
**Fixes:**
- LINUX-STATE-1 RESOLVED -- acquire 加锁后校验 fd 与路径 dev+ino 一致，不一致释放重试；Drop 仅删除仍指向已锁 inode 的路径；新增 3 个 linux_state 单元测试（单实例/清理、stale 文件、0700/0600 权限）
- LINUX-STATE-2 RESOLVED -- DirBuilderExt::mode(0o700) 与 OpenOptionsExt::mode(0o600) 创建时生效；set_permissions 错误不再忽略
- docs/HANDOVER.md 更新为 File::try_lock + inode 校验实现，补充双平台真机验证记录；测试数 69 -> 72
**Verification (Linux):**
- cargo fmt -- --check / clippy -D warnings / test（72 passed）/ audit（0 vuln, 0 warn）均通过
- musl release build、Windows gnu clippy、Windows msvc xwin release build、systemd-analyze verify、workflow YAML 解析通过
- Xephyr + GTK probe（取消 fcitx IM 环境变量）：status 显示 Daemon running + 实际配置；第二实例报 already running；type 输入 Abc123中文 完整；paste 输入 Paste456! 完整；SIGTERM 退出清理 pid 文件；stale pid 显示 not running；无 bw config 即时返回，假慢 bw 2.01s 超时，快速 bw unlocked
**Verification (Windows 真机 192.168.31.2 / Session 40):**
- 测试目录含空格 --config：autostart install 写 HKCU Run（含 --managed --config 引号）并立即启动 agent；status 显示 Agent running + 实际配置；keyflow run 第二实例报 KeyFlow is already running；autostart status/uninstall 正常
- type：Abc123 / 中文Pass123 / 长文本（含中文）完整；scancode 策略 Scan789 完整（WinForms 目标需 ImeMode=Disable，否则中文 IME 会组合输入）
- paste：Paste456! 完整，剪贴板三项排除格式 ExcludeClipboardContentFromMonitorProcessing / CanIncludeInClipboardHistory / CanUploadToCloudClipboard 均为 True
- stop 优雅退出并清理 pid 文件；测试后已删除测试任务/目录并恢复原 C:\tools\keyflow Run 键与 agent（状态正常）
```
