# Architecture & Quality Audit Report

<!-- AUDIT-META
language: zh-CN
sections: summary, gate-parity, adversarial, issues, risk-plan, passed, skipped, observations
gates: G1=pass G2=pass G3=pass G4=pass G5=warn
-->

> 本报告记录 `chore/audit-linux-status` 分支工作区的独立复审结果（第四轮 / 独立复审 #2，由独立 audit 子代理按 ai-dev-audit 流程只读执行）。报告是观察记录，不是操作指令；严重度按 `ai-dev-discipline v1` 评估，所有者可以做出不同取舍。本次复审未修改任何源代码、测试、Cargo 配置或 CI 配置，仅更新本报告与 `docs/AUDIT_LOG.md`。修复后补充：主会话已修复 LINUX-STATE-1 与 LINUX-STATE-2，并新增 3 个 `linux_state` 单元测试（总测试数 69→72）；详见 Issues 与 `docs/AUDIT_LOG.md`。

| Field | Value |
|---|---|
| **Project** | keyflow |
| **Audit Date** | 2026-12-15（第四轮 / 独立复审 #2） |
| **Auditor** | independent audit subagent + ai-dev-audit |
| **Standard** | ai-dev-discipline v1 |
| **Rust Edition** | 2021 |
| **Mode** | Single-Crate（owner 决策：不拆 workspace） |
| **Tools Run** | rg, jq, `detect-structure.sh`, `quality-scan.sh`, `security-scan.sh`, `ci-gate.sh`, `check-report.sh`, cargo fmt/clippy/test/audit, musl build, Windows cross clippy/xwin build, python yaml, systemd-analyze |

## Executive Summary

**Overall Health:** 🔴（按标准因 MIGRATE-1 仍为 Critical；本分支功能/安全/质量门禁除 G5 未由 ci-gate 自动验证外均通过）

| Category | Status | Issues |
|---|---|---|
| MIGRATE. Architecture Mode | 🔴 | 1（owner 已决定保持单 crate） |
| A. Workspace Structure | N/A | N/A |
| B. Dependency Direction | N/A | N/A |
| S. Security | 🟢 | 0 |
| G. CI Gate Parity | 🟡 | 1（G5 warn） |
| C. Code Quality | 🟡 | 1（C9 owner 保留） |
| D. Module Organization | N/A | N/A |
| E. Frontend (SvelteKit) | N/A | N/A |

**Issue Count**

| Severity | Count |
|---|---|
| 🔴 Critical | 1 |
| 🟠 High | 0 |
| 🟡 Medium | 2 |
| 🔵 Low | 0 |
| **Total** | **3** |

**本轮核验结果（相对第三轮报告）：**

| 上轮项 | 上轮声明 | 本轮状态 | 证据 |
|---|---|---|---|
| G5 | pass | ⚠️ 更正为 warn（报告与 ci-gate 不一致已修复） | `ci-gate.sh` 对两条 CI 构建命令输出 `G5 warn`；本地另行手工运行 `cargo build --release --target x86_64-unknown-linux-musl` 与 `cargo xwin build --release --target x86_64-pc-windows-msvc --features windows-agent` 均 exit 0，但按 skill 规则报告中 G5 必须与 ci-gate 一致 |
| S5 | RESOLVED | ✅ 保持 RESOLVED | `cargo audit` exit 0，201 crate 依赖，0 vulnerabilities，0 warnings |
| S1 | RESOLVED | ✅ 保持 RESOLVED | 38 处 `unsafe` 标记（37 个 `unsafe {` 块 + 1 个 `unsafe extern "system" fn`）均有紧邻 `// SAFETY:` 注释，人工逐处复核缺失 0 |
| G1 | RESOLVED | ✅ 保持 RESOLVED | `cargo fmt -- --check` exit 0 |
| G2 | RESOLVED | ✅ 保持 RESOLVED | `cargo clippy --all-targets -- -D warnings` exit 0（另 Windows gnu target clippy 也 exit 0） |
| G3 | RESOLVED | ✅ 保持 RESOLVED | `cargo test` exit 0，独立审计时 69 tests passed；修复后 72 tests passed（39+9+20+4） |
| G4 | RESOLVED | ✅ 保持 RESOLVED | 本地 rustc/cargo 1.96.0 与 `rust-toolchain.toml` 及两个 workflow 的 1.96.0 一致 |
| C1/C2/C5/C10 | RESOLVED | ✅ 保持 RESOLVED | quality-scan 无 C1/C2；`src/main.rs` 2 行；无 TODO/panic/unimplemented |
| C9 | Medium | 🟡 RECURRING | quality-scan 报 49 处 `println!`/`eprintln!`（CLI 用户输出，owner 决策保留） |
| linux_state 单实例 | 已修复 | ✅ 已修复（审计后） | 旧实现存在 Drop unlink 竞争窗口；主会话已改为加锁后校验 fd/path inode 并重试、Drop 仅删同 inode，并新增并发/清理/stale/权限单测 |
| linux_state 权限 | 已修复 0600/0700 | ✅ 已修复（审计后） | 主会话已改为创建时 `DirBuilderExt::mode(0o700)`/`OpenOptionsExt::mode(0o600)` 并检查 `set_permissions` 错误 |

## CI Gate Parity

**Gate result:** G1–G4 green, G5 warn（ci-gate 未自动执行两条构建命令，本地已补充手工验证）
**Toolchain:** local `rustc 1.96.0 (ac68faa20 2026-05-25)` / `cargo 1.96.0` vs pinned `1.96.0` from `rust-toolchain.toml`

| ID | Gate | Command run | Source | Result | Findings |
|---|---|---|---|---|---|
| G1 | Format | `cargo fmt -- --check` | Makefile:fmt / .github/workflows/ci.yml | ✅ pass | 0 |
| G2 | Lint (`-D warnings`) | `cargo clippy --all-targets -- -D warnings` | Makefile:clippy / .github/workflows/ci.yml | ✅ pass | 0 |
| G3 | Test | `cargo test` | Makefile:test / .github/workflows/ci.yml | ✅ pass | 72 tests passed（独立审计时 69；修复后 +3 linux_state tests） |
| G4 | Toolchain parity | `rustc -V` vs `rust-toolchain.toml` pin | rust-toolchain.toml / .github/workflows/*.yml | ✅ pass | 0 |
| G5 | Gate coverage | ci-gate 未执行 CI 构建命令 | .github/workflows/ci.yml | ⚠️ warn | 2 |

### CI commands discovered but not run locally by ci-gate

- `cargo build --release --target x86_64-unknown-linux-musl` — ci-gate 只执行 fmt/clippy/test；本审计另行手工执行，exit 0（release 已完成）。
- `cargo build --release --features windows-agent` — ci-gate 未执行（Linux 主机上该 Windows 命令不直接适用）；本审计另行手工执行 `cargo clippy --target x86_64-pc-windows-gnu --features windows-agent --all-targets -- -D warnings`（exit 0）与 `cargo xwin build --release --target x86_64-pc-windows-msvc --features windows-agent`（exit 0）。GitHub Actions 上真实 Windows runner 运行尚未触发（分支未推送）。

额外验证命令结果：
- `cargo audit`：exit 0，0 vulnerabilities，0 warnings（201 crate dependencies）；
- `python3` `yaml.safe_load` 解析 `.github/workflows/ci.yml` 与 `release.yml`：输出 `yaml ok`；
- `systemd-analyze verify packaging/systemd/keyflow.service`：exit 0；
- `keyflow status` 实测（临时配置）：无 bitwarden binding 立即输出 `Bitwarden: not configured (no bitwarden bindings)`；假慢 `bw` 脚本 2.023s 返回 `Bitwarden: timeout (bw status did not finish within 2s)`。

## Adversarial Audit Pass

**Inputs reviewed:** `/tmp/quality.jsonl`、`/tmp/security.jsonl`、`/tmp/gate.jsonl`、`/tmp/detect.json`、完整 `git diff`、`src/linux_state.rs`、`src/cli/status.rs`、`src/daemon.rs`、`src/config/mod.rs`、`src/cli/mod.rs`、`src/hotkey/mod.rs`、`src/input/mod.rs`、`docs/HANDOVER.md`、`README.md`、`README.en.md`、`docs/AUDIT_LOG.md`、`packaging/systemd/keyflow.service`、两个 workflow 与 `rust-toolchain.toml`。

### 独立复审发现与处理

| 发现 | 严重度判断 | 处理 |
|---|---|---|
| 第三轮报告将 G5 标为 `pass`，而 `ci-gate.sh` 实际输出 `G5 warn`（两条 CI 构建命令未被 gate 自动验证），导致 `check-report.sh` R4 失败 | 中（报告与证据矛盾） | 本报告已更正为 `G5=warn`，并在 Gate Parity 明确列出 ci-gate 未跑命令与本地手工验证证据 |
| `StateGuard::drop` 先 `remove_file`，之后字段 `_file` 才 drop 释放锁；若另一进程已打开旧 inode 并在解锁后拿到 `try_lock`，它会在已被 unlink 的 inode 上运行，随后第三个进程可创建新文件再获锁，破坏单实例 | 中（本分支核心特性残留 TOCTOU 窗口） | 记录为 Medium 问题，建议不要在 Drop 中 unlink，或 acquire 加锁后校验 fd 与路径 inode 一致后再重试；**审计后已由主会话修复**（inode 校验重试 + Drop 条件删除 + 3 个单测） |
| `acquire` 以默认 umask 创建文件并写入后再 `set_permissions(0600)`；目录同样先 `create_dir_all` 再 chmod 0700，且 chmod 错误被忽略 | 低（写入内容仅 PID/config 路径，且窗口很小） | 记录为 Low；建议 `OpenOptionsExt::mode(0o600)` / `DirBuilderExt::mode(0o700)` 从创建时生效；**审计后已由主会话修复并检查错误** |
| 多 bitwarden binding 仅取第一个 binding 的 `cli_path` 执行 `bw status` | 低（状态展示用途，行为可接受） | 记录观察，不作为问题 |
| `run_bw_status` 在 `try_wait` 后发现子进程退出时调用 `wait_with_output`；若孙进程继承 stdout/stderr 管道，管道 EOF 可能晚于 2s 超时逻辑 | 低（现有观察保留） | 记录观察 |
| Windows `.cmd` 包装的 `bw status` 超时只 kill 直接 cmd 进程 | 低（现有观察保留） | 记录观察 |
| `docs/HANDOVER.md:80` 仍写“原子 create_new + /proc 校验”，与当前 File::try_lock 实现不一致 | 文档一致性（非代码缺陷） | 记入 Observations；本次只读不改 HANDOVER；**审计后已由主会话更新** |
| 不存在 `src/input/keyboard.rs`/`mouse.rs` 引用残留于当前 README/代码；历史 `docs/superpowers/` 设计文档仍提及 enigo，属历史归档 | 说明 | 无当前代码问题 |
| `unsafe` 38 处均有紧邻 SAFETY 注释；`src/linux_state.rs` 自身无 `unsafe`，也无自动化测试覆盖并发/锁行为 | 说明 | 记入 Observations |

## Pass Coverage

- MIGRATE-1：`detect-structure.sh` 确认 `mode=single-crate`、无 `[workspace]`（owner 决策保持单 crate）
- MIGRATE-2/3：模块职责清晰，无循环依赖/God-module 观察
- S1：38 处 unsafe 标记均有紧邻 `// SAFETY:` 注释（人工逐处核对缺失 0）
- S2：无硬编码凭据
- S3：无数据库/SQL
- S5：`cargo audit` exit 0
- C1/C2：quality-scan 无非测试 `unwrap()`/`expect()` 报告
- C5：`src/main.rs` 2 行
- C8：72 tests passed（修复后新增 3 个 `linux_state` 单元测试）
- C10：无 TODO/FIXME/HACK/unimplemented!/todo!/panic!
- G1/G2/G3/G4：见 CI Gate Parity；G5 为 warn

## Issues

### 🔴 Critical

#### MIGRATE-1: Single-Crate Architecture（owner 决策接受）

- **Observed:** 单 crate（`name = "keyflow"`），根 `Cargo.toml` 无 `[workspace]`；`detect-structure.sh` 报告 single-crate，total_loc 5925，35 个 Rust 文件。
- **Standard:** MIGRATE-1 将多 crate workspace 视为标准。
- **Assessment:** Critical（按标准）；owner 已明确决策保持单 crate（CLI 工具、高内聚低耦合），按审计规则持续保留记录。

### 🟡 Medium

#### C9: `println!`/`eprintln!` Outside Tests（owner 决策：CLI 惯例接受）

- **Observed:** `quality-scan.sh` 报告 49 处 `println!`/`eprintln!`，分布于 `src/autostart.rs`、`src/cli/*.rs`、`src/bin/keyflow-agent.rs`。
- **Standard:** C9 要求测试外零 `println!`。
- **Assessment:** Medium（RECURRING）。owner 决策依据 Rust 官方 CLI 指南保留（stdout 用户输出、stderr 错误、log 诊断）；按规则持续记录，不变更严重度。

#### G5: CI Gate Coverage Warn

- **Observed:** `ci-gate.sh` 输出 `G5 warn`：`cargo build --release --target x86_64-unknown-linux-musl` 与 `cargo build --release --features windows-agent` 未被该 gate pass 验证。
- **Standard:** G5 要求 CI 中发现的构建/测试命令均被验证。
- **Assessment:** Medium（本轮由报告矛盾纠正后重新记录）。补充证据：本审计本地手工执行 musl build（exit 0）、Windows gnu target clippy（exit 0）、Windows msvc xwin release build（exit 0）；后续分支已推送并完成真实 GitHub Actions 运行校验：run 49713678966 的 Linux/Windows jobs 均 success（2026-12-16）。

#### LINUX-STATE-1: `StateGuard` Drop 先 unlink 后解锁，残留单实例竞争窗口（✅ 审计后已修复）

- **Observed:** `src/linux_state.rs:117-121` 的 `Drop` 调用 `fs::remove_file(&self.path)`，字段 `_file` 在 `Drop::drop` 之后才释放 `try_lock`；`src/linux_state.rs:131-139` 的 `acquire` 先 open 再 `try_lock`，没有校验 fd 对应 inode 与路径当前 inode 是否一致。
- **Standard:** 单实例必须互斥；同文件并发控制不得存在 TOCTOU。
- **Assessment:** Medium。调度交错场景：进程 B 在 A 运行期间 open 旧 inode 后暂停 → A 退出先 unlink 再解锁 → B 在已 unlink 的 inode 上获得锁并继续运行（状态文件路径不存在）→ 进程 C 创建新文件并获锁，两个 daemon 可同时运行。窗口窄但真实存在。
- **Resolution（审计后修复）:** `acquire` 在 `try_lock` 成功后用 `dev+ino` 校验 fd 与路径一致，不一致则释放重试；`Drop` 仅当路径仍指向已锁 inode 时 `remove_file`；新增 `acquire_is_single_instance_and_cleans_up`、`stale_pid_file_is_ignored_and_replaced`、`state_dir_and_file_permissions_are_restricted` 三个单元测试。

### 🔵 Low

#### LINUX-STATE-2: 状态文件/目录权限在创建后才收紧（✅ 审计后已修复）

- **Observed:** `src/linux_state.rs:128` 先 `create_dir_all` 再 `let _ = fs::set_permissions(&dir, 0o700)`；`src/linux_state.rs:131-137` 先 `OpenOptions::create(true)` 打开并写入 PID/config 路径，之后 `src/linux_state.rs:148` 才 `set_permissions(0o600)`。
- **Standard:** 包含运行时状态的文件应从一开始就以最小权限创建。
- **Assessment:** Low（写入内容为 PID 与配置路径，非密钥；窗口短暂，且 chmod 失败时仍继续）。
- **Resolution（审计后修复）:** 目录使用 `DirBuilderExt::mode(0o700)`、文件使用 `OpenOptionsExt::mode(0o600)` 创建时生效，并检查 `set_permissions` 错误；权限单测校验 0700/0600。

## Risk Priority Plan

| Priority | ID | Title | Suggested response | Notes |
|---|---|---|---|---|
| 1 | MIGRATE-1 | 单 crate 架构 | owner 已决定保持单 crate | 不拆 workspace；保持模块内高内聚低耦合 |
| 2 | G5 | CI 构建命令未由 ci-gate 验证 | 推送后确认 GitHub Actions 实际通过；本地已验证 | 不改变 CI 配置 |
| 3 | LINUX-STATE-1 | Drop 先 unlink 后解锁残留竞争 | ✅ 已修复：加锁后 inode 校验重试 + Drop 条件删除 + 3 个单测 | 已复测通过 |
| 4 | C9 | CLI `println!` | owner 已决定按 CLI 惯例保留 | 与审计约定错配，不改破坏 CLI 契约 |
| 5 | LINUX-STATE-2 | 权限创建后收紧 | ✅ 已修复：创建时 mode(0700/0600) + 检查 set_permissions 错误 | 已复测通过 |

## Passed Checks

✅ S1、S2、S3、S5、C1、C2、C5、C8、C10、G1、G2、G3、G4、MIGRATE-2、MIGRATE-3

## Skipped / Not Applicable

- §A、§B、§D：单 crate 模式（无 workspace 结构检查）
- C3、C4、C6、C7：无 domain/infra 分 crate 结构
- S4：CLI 工具，无 HTTP server/认证中间件
- §E：无前端

## Observations

- `Status` 显示逻辑：`src/cli/status.rs` 在无 bitwarden binding 时不再 spawn `bw`，有 binding 时使用 2s 超时并 kill 直接子进程；实测输出与 2.0s 超时符合预期。daemon 运行时通过 `linux_state::read_agent_config()` 读取实际配置，`Config::default_path()` 已尊重 `--config` override。
- `src/linux_state.rs` 已新增 3 个单元测试（single instance/cleanup、stale 文件、0700/0600 权限），并保留手写 Xephyr 单实例/status/stale/SIGTERM 验证记录。
- `docs/HANDOVER.md` 已更新为当前 `File::try_lock` + inode 校验重试实现，并补充第四轮独立审计修复记录与双平台真机验证记录；`README.md` / `README.en.md` 的平台与状态说明与代码一致。
- 历史设计文档 `docs/superpowers/**` 仍提及 enigo/keyboard.rs/mouse.rs，属于归档记录，不属于当前代码/README 不一致。
- 当前分支 `chore/audit-linux-status` 已提交并推送；CI workflow 真实 GitHub Actions 运行已通过（run 49713678966，Linux + Windows jobs success）。
- 本次独立复审仅更新 `docs/AUDIT_REPORT.md` 与 `docs/AUDIT_LOG.md`，未修改任何源代码、测试、Cargo 或 CI 文件。
