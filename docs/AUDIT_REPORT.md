# Architecture & Quality Audit Report

<!-- AUDIT-META
language: zh-CN
sections: summary, gate-parity, adversarial, issues, risk-plan, passed, skipped, observations
gates: G1=fail G2=pass G3=pass G4=warn G5=warn
-->

> **本报告应作为观察记录阅读，而非操作指令。** 每条发现写明观察到的事实、所对照的规则，以及严重度判断。严重度是审计者依据 `ai-dev-discipline v1` 作出的评估——项目所有者可以不同意，也可以把某条发现视为可接受的取舍。本次核验没有修改仓库中的任何代码、测试或配置。

| Field | Value |
|---|---|
| **Project** | keyflow |
| **Audit Date** | 2026-12-15（核验轮次） |
| **Auditor** | ai-dev-audit |
| **Standard** | ai-dev-discipline v1 |
| **Rust Edition** | 2021 |
| **Mode** | Single-Crate (Migration Required) |
| **Tools Run** | rg, jq, `ci-gate.sh` (Makefile fmt/clippy/test), `quality-scan.sh`, `security-scan.sh` (cargo audit), `detect-structure.sh` |

> 核验轮次基于同一未提交工作区（分支 `feature/windows-support`）；相比首轮审计，`Cargo.lock`、`src/cli/bind.rs` 及 6 个 `unsafe` 相关文件已有修复改动。

---

## Executive Summary

**Overall Health:** 🔴 Significant Issues

| Category | Status | Issues |
|---|---|---|
| MIGRATE. Architecture Mode | 🔴 | 1 |
| A. Workspace Structure | N/A | N/A |
| B. Dependency Direction | N/A | N/A |
| S. Security | 🟡 | 1 |
| G. CI Gate Parity | 🟡 | 3 |
| C. Code Quality | 🟡 | 3 |
| D. Module Organization | N/A | N/A |
| E. Frontend (SvelteKit) | N/A | N/A |

**Issue Count**

| Severity | Count |
|---|---|
| 🔴 Critical | 1 |
| 🟠 High | 1 |
| 🟡 Medium | 4 |
| 🔵 Low | 2 |
| **Total** | **8** |

**本轮已修复（首轮发现 → 当前状态）：**

| 首轮 ID | 首轮严重度 | 当前状态 | 证据 |
|---|---|---|---|
| C1 | High | ✅ 已解决 | `src/cli/bind.rs` 的 `unwrap()` 已移除，改为 `let summary = format!("Binding added: {} ({})", binding.name, binding.hotkey);`；`quality-scan.sh` 不再报告 C1 |
| S1 | High | ✅ 已解决 | 37 处 `unsafe` 块全部补充了 `// SAFETY:` 注释（脚本仍按 `unsafe {` 匹配报告 S1，但按 checklist「需要文档化安全不变量」的标准已满足） |
| S5（5/6 条） | Critical | ✅ 已解决 | `anyhow` 1.0.105、`rustix` 1.1.6、`serde_json` 1.0.157、`clipboard-win` 5.5.0；`cargo audit` 现退出 0（仅剩 1 条 allowed warning） |
| G1（部分） | High | ⚠️ 部分解决 | `src/cli/bind.rs` 已格式化；仍有 4 个文件未格式化 |

---

## CI Gate Parity

**Gate result:** 1 个 gate 失败（G1），G2/G3 通过，G4/G5 为告警
**Toolchain:** 本地 `rustc 1.96.0 (ac68faa20 2026-05-25)` / `cargo 1.96.0` vs 固定值 `stable`（来自 `.github/workflows/release.yml` 的 `dtolnay/rust-toolchain@stable`，属浮动通道）

| ID | Gate | Command run | Source | Result | Findings |
|---|---|---|---|---|---|
| G1 | Format | `cargo fmt -- --check` | Makefile:fmt | ❌ fail | 4 |
| G2 | Lint (`-D warnings`) | `cargo clippy -- -D warnings` | Makefile:clippy | ✅ pass | 0 |
| G3 | Test | `cargo test` | Makefile:test | ✅ pass | 69 tests passed |
| G4 | Toolchain parity | `rustc -V` vs pin | `.github/workflows/release.yml` | ⚠️ warn | 1 |
| G5 | Gate coverage | — | `.github/workflows/release.yml` | ⚠️ warn | 2 |

### CI commands discovered but not run locally

- `cargo build --release --target x86_64-unknown-linux-musl` — 需要本地安装 musl 目标与 `musl-tools`，本次核验未执行；musl 静态构建是否可编译未被验证。
- `cargo build --release --features windows-agent` — 需要在 Windows 目标上构建，Linux 主机无法验证；Windows 平台代码（含全部 `unsafe` FFI 块）的可编译性未被本地验证。

### Gate failures

#### G1: Format Gate Fails on 4 Files

- **Observed:** `cargo fmt -- --check` 退出非 0，4 个文件需要重新格式化：
  ```
  Diff in /home/cxd/Projects/aiediter/KeyFlow/src/cli/config_cmd.rs:1:
  Diff in /home/cxd/Projects/aiediter/KeyFlow/src/input/keyboard.rs:8:
  Diff in /home/cxd/Projects/aiediter/KeyFlow/src/input/keyboard.rs:24:
  Diff in /home/cxd/Projects/aiediter/KeyFlow/src/input/mouse.rs:1:
  Diff in /home/cxd/Projects/aiediter/KeyFlow/src/provider/static_provider.rs:46:
  ```
  受影响的文件：`src/cli/config_cmd.rs`、`src/input/keyboard.rs`、`src/input/mouse.rs`、`src/provider/static_provider.rs`。首轮涉及的 `src/cli/bind.rs` 已不在失败列表中。
- **Standard:** `G1` — 项目自身的格式 gate（`Makefile` 的 `fmt` 目标：`cargo fmt -- --check`）必须通过。
- **Command:** `cargo fmt -- --check`
- **Assessment:** High — 格式 gate 是 `make check` 的第一步，失败会阻塞该项目的检查流程；按规则，gate 失败本身即 High。
- **Cause:** 未确定。观察到 diff 为导入排序与换行风格差异；不做归因推断。
- **Suggested response (advisory):** 由所有者决定是否执行格式化。G1 的修复是纯格式变更；修复后需重新运行 G3 测试 gate。
- **Effort (rough, advisory):** XS

---

## Adversarial Audit Pass

**Inputs reviewed:** `/tmp/quality2.jsonl`、`/tmp/security2.jsonl`、`/tmp/gate2.jsonl`、本报告草稿、`git status` 变更清单、`references/audit-checklist.md`（§MIGRATE、§S、§G、§C）与 `references/gotchas.md`
**Result:** Material gaps found（S1 与 C1 已修复但脚本仍按字面匹配报告；S5 剩余通告的可达性需按 gotcha 重新定级，已在报告中修正）

### Added or Reclassified Findings

| ID | Action | Severity | Location | Evidence |
|---|---|---|---|---|
| S1 | False positive（已解决） | — | 全部 37 处 `unsafe` 块 | 逐块检查 `// SAFETY:` 注释，缺失数为 0；`quality-scan.sh` 仍按 `unsafe {` 匹配输出 High，但 checklist 要求的是「文档化安全不变量」，现已满足，不再作为发现 |
| C1 | False positive（已解决） | — | `src/cli/bind.rs` | `quality-scan.sh` 不再报告；人工确认改为使用局部变量 `binding` 与 `summary` |
| S5 | Reclassified | Medium（从 Critical 降级） | `Cargo.lock` | 剩余唯一通告 `RUSTSEC-2026-0186`（`memmap2 0.8.0`，unsound）经 `xkbcommon` 仅由 `enigo` 在 `cfg(not(any(target_os = "linux", target_os = "windows")))` 目标（macOS）引入；Linux/Windows CI 构建目标不编译该路径；`cargo audit` 退出码已为 0（1 条 allowed warning）。按 gotcha「cargo audit Interpretation」对 feature/target 门控依赖降级为 Medium |
| G1 | Reclassified | High（保持） | `src/cli/*`、`src/input/*`、`src/provider/*` | 首轮 5 个文件 → 当前 4 个文件；`src/cli/bind.rs` 已格式化 |
| C9 | Pass（确认） | Medium（保持） | 8 个文件共 44 处 | 数量与首轮持平；仍为 CLI 用户可见输出与 checklist 约定错配 |

### Pass Coverage

- MIGRATE-1：`detect-structure.sh` 确认 `mode=single-crate`、无 `[workspace]`、`total_loc=5726`
- MIGRATE-2/3：人工核对模块映射与职责分离，结论与首轮一致
- S1：逐块扫描 `unsafe {` 前置 3 行上下文，缺失 `SAFETY` 注释的块数为 0
- S2：`rg` 检索未发现硬编码凭据字面量
- S3：项目无数据库，无 SQL 语句
- S5：`cargo audit` 退出 0，剩余 1 条 allowed warning（`RUSTSEC-2026-0186`）；已按 gotcha 核对可达性
- G1–G5：`ci-gate.sh` 单次运行结果与本报告一致
- C1：`quality-scan.sh` 无 C1 报告；非测试代码 `unwrap()` 数量为 0（`rg` 剩余命中均在 `#[cfg(test)]` 模块内）
- C2：无 `expect()`；`src/hotkey/keys.rs:182` 的 `unreachable!()` 仍存在（记入 Observations）
- C8：`tests/` + 6 个内联 `#[cfg(test)]` 模块，G3 实际运行 69 个测试全部通过
- C10：`rg` 命中 1 处 TODO（`src/hotkey/mod.rs:47`）

### Assumptions

- 本报告基于核验时的未提交工作区状态；修复改动尚未提交，未对提交历史做归因。
- Windows 目标相关代码（37 处 `unsafe`，现均带 SAFETY 注释）未在本次 Linux 环境中编译，其编译正确性依赖 G5 中列出的未验证 CI 命令。

---

## Issues

### 🔴 Critical

#### MIGRATE-1: Single-Crate Architecture (Migration Required)

- **Observed:** 单一 `[package]` crate（`name = "keyflow"`），根 `Cargo.toml` 无 `[workspace]`；`detect-structure.sh` 报告 `crate_count=1`、`total_loc=5726`、`rust_files=36`。
- **Standard:** `MIGRATE-1` — ai-dev-discipline 将多 crate workspace 视为所有规模项目的架构标准；gotcha 进一步指出「单 crate 且 LoC 超过 2000 且关注点混杂属于真实架构问题」。
- **Assessment:** Critical — 按该标准判定。项目所有者可以认为对 CLI 工具单 crate 是刻意选择；但 5726 LoC、36 个文件且含平台实现、配置、加密、provider、CLI 多关注点，按标准应记录为 Critical。
- **Migration Map**

| Current path | Target crate | Target path | Notes |
|---|---|---|---|
| `src/main.rs` | `crates/app/` | `src/main.rs` | 入口，仅 CLI 解析与分发 |
| `src/cli/` | `crates/app/` | `src/commands/` | CLI 命令处理，无独立 server 层 |
| `src/daemon.rs`、`src/clipboard_holder.rs` | `crates/server/` | `src/lib.rs` | 运行时编排与生命周期 |
| `src/provider/` | `crates/domain/` + `crates/infra/` | `src/ports/` + `src/providers/` | `PasswordProvider` trait 属 domain，Bitwarden/CLI 调用属 infra |
| `src/crypto.rs` | `crates/domain/` | `src/crypto/` | 加密算法与封装 |
| `src/hotkey/`、`src/input/` | `crates/infra/` | `src/platform/` | 平台 I/O（X11/Win32/enigo） |
| `src/autostart.rs`、`src/windows_ipc.rs` | `crates/infra/` | `src/platform/` | 平台相关系统集成 |
| `src/config/` | `crates/config/` | `src/settings.rs` + `src/binding.rs` | 配置加载与校验 |
| `src/error.rs` | `crates/common/` | `src/errors.rs` | 共享错误类型 |

  说明：本项目没有 HTTP/api 层，`crates/api/` 在迁移中可省略；`crates/server/` 仅承担原 daemon 的编排职责。
- **Advisory migration outline:** 见 `references/migration-plan.md`；本项目无 api 层，7-crate 模板需按上表裁剪。
- **Estimated effort (rough, advisory):** XL（> 5000 LoC，按模板估算 1–2 天，实际依赖跨平台模块拆分）

---

### 🟠 High

#### G1: Format Gate Fails on 4 Files

- **Observed:** `cargo fmt -- --check` 退出非 0，4 个文件需要重新格式化（`src/cli/config_cmd.rs`、`src/input/keyboard.rs`、`src/input/mouse.rs`、`src/provider/static_provider.rs`）。详见「CI Gate Parity → Gate failures」。
- **Standard:** `G1` — 项目自身的格式 gate（`Makefile:fmt`：`cargo fmt -- --check`）。
- **Assessment:** High — gate 失败本身即 High，且 `make check` 的第一步即失败。
- **Suggested response (advisory):** 所有者决定是否执行格式化；修复后需重新运行 G3 测试 gate。
- **Effort (rough, advisory):** XS

---

### 🟡 Medium

#### S5: Remaining Advisory in Target-Gated Dependency (RUSTSEC-2026-0186)

- **Observed:** `cargo audit` 退出码 0，报告 1 条 allowed warning：
  ```
  Crate:     memmap2
  Version:   0.8.0
  Warning:   unsound
  Title:     Unchecked pointer offset in crate `memmap2`
  ID:        RUSTSEC-2026-0186
  Solution:  Upgrade to >=0.9.11 (patched)
  ```
  `security-scan.sh` 仍按字面匹配输出 1 条 `S5 critical fail`。依赖路径：`memmap2 0.8.0` ← `xkbcommon 0.7.0` ← `enigo 0.2.1` ← `keyflow`，其中 `enigo` 仅在 `cfg(not(any(target_os = "linux", target_os = "windows")))`（macOS）目标声明。
- **Standard:** `S5` — `cargo audit` 报告零漏洞方为通过；gotcha 要求对 dev 依赖、feature 门控、无实际暴露的通告按实际可达性定级。
- **Assessment:** Medium — 从首轮 Critical 降级：该 crate 仅在 macOS 目标进入构建图，Linux/Windows CI 构建目标不编译它；`cargo audit` 自身已退出 0 并将其归为 allowed warning。风险限于 macOS 目标且未在本仓库 CI 覆盖范围内，但升级成本很低。
- **Suggested response (advisory — the owner decides):** 尝试 `cargo update -p memmap2` 拉高版本（受 `xkbcommon` 版本约束）；若上游无法满足，记录为 macOS 目标已知告警。
- **Effort (rough, advisory):** XS

#### C9: `println!`/`eprintln!` Outside Tests (44 Occurrences)

- **Observed:** `quality-scan.sh` 报告 44 处 `println!`/`eprintln!`，分布在 8 个文件：`src/autostart.rs`(15)、`src/cli/unlock.rs`(7)、`src/cli/bind.rs`(7)、`src/cli/status.rs`(6)、`src/cli/stop.rs`(4)、`src/cli/config_cmd.rs`(3)、`src/cli/encrypt.rs`(1)、`src/bin/keyflow-agent.rs`(1)；另有 `src/cli/unlock.rs:37` 的 `print!` 交互提示。日志路径已使用 `log` crate（`src/main.rs` 初始化 `env_logger`）。
- **Standard:** `C9` — 测试之外零 `println!`/`dbg!`/`eprintln!`，应使用 `tracing`/日志宏。
- **Assessment:** Medium — 按 checklist 判定。但需注明：这是 CLI 工具，`println!` 用于向 stdout 输出命令结果（`status`、`bind list`、`encrypt` 输出密文等），属于用户界面而非调试残留；把 stdout 输出改成日志宏反而会破坏 CLI 契约。此条更接近约定与工具形态的错配，所有者可判定为可接受取舍。
- **Suggested response (advisory — the owner decides):** 若采纳 C9，需区分「面向用户的 stdout 输出」与「诊断输出」；或在此项目上明确记录 C9 例外。
- **Effort (rough, advisory):** S（若仅处理诊断类输出则为 XS）

#### G4: Floating Toolchain Channel

- **Observed:** `.github/workflows/release.yml` 使用 `dtolnay/rust-toolchain@stable`，未固定具体版本；项目无 `rust-toolchain.toml` / `rust-toolchain`。本地工具链为 `rustc 1.96.0 (ac68faa20 2026-05-25)`。
- **Standard:** `G4` — 项目固定了 CI 工具链时本地结果才可信；浮动通道（`stable`）无法断言 parity。
- **Assessment:** Medium — 浮动通道下 rustfmt/clippy 的规则集会随上游发布变化，本地 G1 失败/通过不必然与 CI 一致（尤其 edition 2021 的格式风格随 rustfmt 版本变化）。
- **Suggested response (advisory):** 在仓库根添加 `rust-toolchain.toml` 固定版本，并让 CI 使用同一 pin。
- **Effort (rough, advisory):** XS

#### G5: Two CI Build Commands Not Verified Locally

- **Observed:** CI 发现的两个构建命令未在本次核验中执行：
  ```
  cargo build --release --target x86_64-unknown-linux-musl   (.github/workflows/release.yml)
  cargo build --release --features windows-agent             (.github/workflows/release.yml)
  ```
- **Standard:** `G5` — 未运行的 CI gate 即未验证的 gate，报告不得声称完整 CI parity。
- **Assessment:** Medium — 前者需要 musl 目标与 `musl-tools`，后者需要 Windows 目标；两者都未验证，尤其 Windows 目标正是新增 `unsafe` 代码所在路径，其编译正确性目前没有本地证据。
- **Suggested response (advisory):** 在具备 musl 工具链的环境运行第一条；Windows 构建依赖 CI 或 Windows 主机验证。
- **Effort (rough, advisory):** S

---

### 🔵 Low

#### C5: `main.rs` 超过 30 行限制（36 行）

- **Observed:** `src/main.rs` 共 36 行（限制 30 行），内容为 `env_logger` 初始化、`Cli::parse()`、配置路径覆盖、`match` 分发 7 个命令。
- **Standard:** `C5` — `app/src/main.rs` 不超过 30 行且仅做接线。
- **Assessment:** Low（从 checklist 的 High 降级）— 按 gotcha「app/main.rs Line Count」，36 行纯接线（无结构体、无处理器、无业务逻辑）比 25 行内含内联处理函数的 `main.rs` 风险更低；仅因行数超限记录。
- **Suggested response (advisory):** 可将 `Autostart` 分发或日志初始化移到 `cli` 模块以回到 30 行内，属可选整理。
- **Effort (rough, advisory):** XS

#### C10: TODO Marker

- **Observed:** `src/hotkey/mod.rs:47` 存在 `// TODO: macOS implementation`（其下 `src/hotkey/mod.rs:48` 为 `unimplemented!("macOS hotkey manager not yet implemented")`）。
- **Standard:** `C10` — 生产代码路径中零 TODO/FIXME/HACK 标记。
- **Assessment:** Low — 单条平台占位标记，非隐藏缺陷；但注意 macOS 目标上 `create_hotkey_manager()` 会直接 `unimplemented!()` panic（见 Observations）。
- **Suggested response (advisory):** 保留标记即可，或改为返回 `KeyflowError` 而非 `unimplemented!()`。
- **Effort (rough, advisory):** XS

---

## Risk Priority Plan

| Priority | ID | Title | Suggested response | Notes |
|---|---|---|---|---|
| 1 | MIGRATE-1 | 迁移到多 crate workspace | 所有者决策 | 架构标准问题，改动大 |
| 2 | G1 | 格式 gate 失败（4 个文件） | 所有者决定是否格式化 | 修复为纯格式变更 |
| 3 | S5 | 剩余 RUSTSEC-2026-0186（memmap2，macOS 目标） | 尝试升级或记录告警 | 已从 Critical 降级为 Medium |
| 4 | G5 | 两个 CI 构建命令未验证 | 在对应环境验证 | Windows 路径尤其需要 |
| 5 | G4 | 工具链浮动 `stable` | 添加 `rust-toolchain.toml` | 影响 G1/G2 可复现性 |
| 6 | C9 | 44 处 `println!`/`eprintln!` | 所有者决定是否视为 CLI 例外 | 约定与工具形态错配 |
| 7 | C10 | TODO 标记 | 保留或改为返回错误 | 与 macOS `unimplemented!()` 相关 |
| 8 | C5 | `main.rs` 36 行 | 可选整理 | 纯接线，风险低 |

### Suggested Triage Allocation

**Immediate owner review:**
- MIGRATE-1（单 crate 架构）

**Planned remediation:**
- G1（格式 gate）
- G4 / G5（工具链固定与未验证构建命令）

**Track and revisit:**
- S5（macOS 目标剩余告警）
- C9（`println!` 约定）

**Backlog:**
- C5、C10

---

## Passed Checks

✅ MIGRATE-2: 模块可清晰映射到多 crate 布局，未发现循环依赖或 God-module
✅ MIGRATE-3: 配置、加密、输入、热键、provider、CLI 职责分属不同模块
✅ S1: 37 处 `unsafe` 块全部带有 `// SAFETY:` 注释（已修复）
✅ S2: `rg` 检索未发现硬编码凭据字面量（唯一命中为交互提示语）
✅ S3: 项目无数据库，无 SQL 拼接
✅ C1: 非测试代码无 `unwrap()`（`src/cli/bind.rs` 已修复）
✅ C2: 非测试代码无 `expect()`
✅ C8: 存在 `tests/` 目录与 6 个内联 `#[cfg(test)]` 模块
✅ G2 (lint gate): `cargo clippy -- -D warnings` 退出 0 — 无被拒绝的 lint 警告
✅ G3 (test gate): `cargo test` 退出 0 — 69 个测试通过

---

## Skipped / Not Applicable

- **§A、§B、§D：** 单 crate 模式，workspace 结构与依赖方向检查不适用（`dep-check.sh` 输出 B1 skipped）。
- **C3、C6、C7：** 无 domain/infra 分 crate 结构，`anyhow`/`thiserror` 作用域检查不适用（`src/error.rs` 使用 `thiserror`，CLI 使用 `anyhow`）。
- **C4：** `quality-scan.sh` 报告 skipped：未识别到 domain 角色 crate，DTO 泄漏检查不适用。
- **S4：** CLI 工具，无 HTTP server / 路由，无认证中间件可检查。
- **§E：** 无 SvelteKit 前端（`frontend-scan.sh` 退出 1，`has_frontend=false`）。
- **G5 中的两条构建命令：** 未在本地执行（musl 目标 / Windows 目标），CI parity 未完整验证，已在 G5 中记录。

---

## Observations

- 核验轮次中工作区仍处于未提交状态（分支 `feature/windows-support`）；本轮修复体现在 `Cargo.lock`、`src/cli/bind.rs` 与 6 个含 `unsafe` 的文件中，均未提交。
- `src/hotkey/mod.rs:48` 在 macOS 目标上调用 `unimplemented!("macOS hotkey manager not yet implemented")`——这是运行时 panic 而非返回错误；当前 `input/mod.rs` 在 macOS 上使用 `enigo` 回退，但热键管理器会 panic。checklist 无对应检查项（C2 只覆盖 `expect`），故列为观察。
- `quality-scan.sh` 的 S1 检查只匹配 `unsafe {` 字面量，不检查前置 `SAFETY` 注释，因此修复后的代码仍会出现在脚本输出中；本次核验通过人工逐块检查确认 37 处均已文档化（缺失数为 0）。这是脚本能力边界，不是代码问题。
- 平台专用文件体量较大：`src/input/x11.rs` 1003 行、`src/hotkey/linux.rs` 505 行、`src/daemon.rs` 342 行。这些文件内部有 `#[cfg(test)]` 测试，但模块粒度粗，是 §MIGRATE 迁移时的主要拆分工作量。
- `src/daemon.rs` 将 `config.settings.bw_session` 写入进程环境变量 `BW_SESSION`（`std::env::set_var`）。这是 Bitwarden 会话凭据在进程内的传递方式；属于业务/安全设计观察，不在本审计 checklist 范围内。
- 项目同时依赖 `thiserror`（`src/error.rs`）与 `anyhow`（CLI/daemon 编排层），符合分层惯例，非问题。
- `Makefile` 的 `check` 目标为 `fmt clippy test`，与 `.github/workflows/release.yml` 中的构建步骤不完全一致（CI 只跑 release 构建，不跑 fmt/clippy/test）；CI 未把代码质量 gate 纳入流水线，因此 G1 失败不会在 CI 中暴露。

---

*Report generated by ai-dev-audit. Standards: ai-dev-discipline v1.*
*File: docs/AUDIT_REPORT.md*
