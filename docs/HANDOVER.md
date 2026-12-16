# KeyFlow 交接文档

> 最近更新：2026-12-15（v0.2.0-rc.1 之后，本轮实现与本地验证完成）
> 当前工作分支：`chore/audit-linux-status`（从 `main` 切出，**已推送到 origin，未合并到 main**；最新状态以 git log / GitHub Actions 为准）

## 项目概览

KeyFlow 是一个非粘贴型密码框辅助输入工具：鼠标悬停在目标输入框，按全局热键 → 点击聚焦 → 从 provider 取内容 → 按 `input_mode` 模拟输入。

- **当前版本**：`v0.2.0-rc.1`（`main` 提交 `48e0149`，Cargo.toml 版本 `0.2.0`）
- **已支持平台**：
  - Linux X11：`x11rb` XTEST 注入 + `XGrabKey` 热键；纯 Rust，无 enigo
  - Windows 10/11：Win32 `SendInput` + `RegisterHotKey`；per-user 后台 `keyflow-agent.exe`；HKCU Run 自启动
  - macOS/BSD：**不支持**（enigo 死代码已移除，保留返回错误/接口说明）
  - Linux Wayland：**不支持**（明确排除）
- **技术栈**：Rust 2021，单 crate（`src/lib.rs` + `src/main.rs` + `src/bin/keyflow-agent.rs`），TOML 配置，clap CLI。

## 关键功能与实现位置

| 模块 | 文件 | 说明 |
|---|---|---|
| 配置 | `src/config/{mod,binding}.rs` | `~/.config/keyflow/keyflow.toml`（Linux）/ `%APPDATA%\keyflow\keyflow.toml`（Windows）；全局 `--config <PATH>` 可覆盖 |
| CLI | `src/cli/` | `run`（前台）、`stop`、`status`、`bind add/remove/list`、`config show/path`、`unlock`、`encrypt`；Windows 另有 `autostart install/status/uninstall` |
| 输入 | `src/input/x11.rs`、`src/input/win.rs` | Linux X11 XTEST（按 keymap 解析、Shift/CapsLock、长文本 remap 分批）；Windows SendInput Unicode/扫描码、DPI 感知、Ctrl+V |
| 热键 | `src/hotkey/{keys,linux,windows}.rs` | 平台无关 `Key` 解析；Linux XGrabKey；Windows RegisterHotKey + MOD_NOREPEAT |
| Provider | `src/provider/` | clipboard、bitwarden（Windows 支持 bw.exe/bw.cmd）、static（AES-256-GCM + Argon2id）、cached（TTL 缓存） |
| 剪贴板 | `src/clipboard_holder.rs` | 持久 holder；Linux X11 selection 保活/恢复；Windows 剪贴板历史/云同步排除格式 + 全局锁 |
| Windows 生命周期 | `src/autostart.rs`、`src/windows_ipc.rs`、`src/bin/keyflow-agent.rs` | HKCU Run（带 `--managed`、可选 `--config`）；PID 文件 `%LOCALAPPDATA%\keyflow\keyflow.pid`（PID + config 路径）；`stop.request` 文件停止请求 + PID 兜底终止；`keyflow-agent.exe` GUI 子系统无控制台，双击无 `--managed` 弹提示退出 |
| daemon | `src/daemon.rs` | 异步 worker + 防重入；等待修饰键释放；点击后 settle；type/paste 流程；缓存/清理 |
| 系统服务 | `packaging/systemd/keyflow.service` | Linux systemd 用户服务；已增加 `RuntimeDirectory=keyflow` 配合 pid 状态 |

## Windows 已验证事实（真实主机 192.168.31.2，Session 40 交互桌面经任务计划测试）

- 交互会话 `keyflow.exe autostart install`：写 HKCU Run（`"keyflow-agent.exe" --managed [--config "..."]`）并立即启动 Agent；
- `keyflow.exe stop`：文件请求 + PID 兜底，0.07s 内停止；日志 `Stop request received, shutting down`；
- `keyflow.exe autostart uninstall`：删除 Run 项并停止运行中 Agent；
- `keyflow.exe status`：显示 `Agent: running (pid X)`，并显示运行中 Agent 实际配置路径（pid 文件第二行）；
- `--config` 在子命令前后均可，Windows 路径含空格已验证；
- type/paste/剪贴板/中文/换行/长文本/热键/剪贴板历史排除均已常规测试通过。

Windows 测试注意：通过 Windows OpenSSH 登录的会话是 **Session 0**（非交互窗口站），`RegisterHotKey` 报 os error 1459；交互桌面测试可通过 `Register-ScheduledTask -LogonType Interactive -UserId DESKTOP-H9KV1N4\chenxiaodong` 在 Session 40 启动 agent 验证。不要在交付中保留测试用 Run 键/进程。

## 分支/发布状态

- `main`：`48e0149`，标签 `v0.2.0-rc.1`，GitHub Release 已清理为仅 Linux tar.gz + Windows zip（删除旧 macOS 资产和旧 v0.2.0-rc.2/3/4/6 残留 Release；tag 保留）。
- 之前分支 `feature/windows-support` 已删除。后续修改从 `main` 切新分支，测试完成后才提交/合并/打标签；默认不主动 push。
- `chore/audit-linux-status` 已推送；GitHub Actions CI（`.github/workflows/ci.yml`）真实运行已通过：Linux（fmt/clippy/test 72/musl build）与 Windows（fmt/clippy/test/build with windows-agent）两个 job 全绿（run 49713678966，2026-12-16）。

## 本轮待办（chore/audit-linux-status）

用户已确认的决策：
1. Linux 补齐：`run` 单实例 + PID/配置状态文件；`status` 显示 `Daemon: running (pid X)` / `not running` + 实际配置；systemd 仍是唯一启停/自启动管理者，不新增 Linux `autostart`/`stop`；`packaging/systemd/keyflow.service` 增加 `RuntimeDirectory=keyflow`（状态目录 `$XDG_RUNTIME_DIR/keyflow`，fallback `~/.local/state/keyflow`）。
2. 修复 `keyflow status` 慢：无 bitwarden binding 时不执行 `bw status`；有 bitwarden binding 时 `bw status` 加 2s 超时并 kill。
3. 审计其他项：
   - G1：格式化剩余文件（`config_cmd.rs`、`static_provider.rs` 等）；
   - G4：新增 `rust-toolchain.toml` 固定 `1.96.0`（components rustfmt/clippy），CI 显式用同版本；
   - G5：新增 `.github/workflows/ci.yml`（push/PR：Linux fmt/clippy/test/musl build；Windows clippy/test/build with `--features windows-agent`），不推送验证（用户网络慢，本地验证为主，等次日再推 CI）；
   - S5/C10：移除 `enigo` 依赖及 `src/input/keyboard.rs`/`mouse.rs` 死代码；macOS/其他平台接口返回明确 “不支持平台” 错误（不再 `unimplemented!()` panic），移除 TODO；`cargo audit` 归零；
   - C5：`main.rs` 精简到 <30 行（日志初始化/配置覆盖/命令分发移至 cli helper）；
   - C9：按 Rust 官方 CLI 指南保留 `println!`（stdout 用户输出）/`eprintln!`（stderr），不改；
   - MIGRATE-1：**不拆 workspace**，保持单 crate（owner 决策），注意高内聚低耦合。
4. 全部完成后启动独立 `audit` 子代理使用 `ai-dev-audit` 技能复审并更新 `docs/AUDIT_*`；用户要求防止“自开发自测试”。
5. 提交/推送/打标签需用户明确指示；CI 推送验证等用户通知。

## 常用本地验证命令

```bash
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release --target x86_64-unknown-linux-musl
cargo clippy --target x86_64-pc-windows-gnu --features windows-agent --all-targets -- -D warnings
cargo xwin build --release --target x86_64-pc-windows-msvc --features windows-agent
cargo audit
```


## 本轮进度（chore/audit-linux-status）

已完成：
- Linux `src/linux_state.rs`：`$XDG_RUNTIME_DIR/keyflow/keyflow.pid`（PID + 配置路径）；`keyflow run` 单实例（`File::try_lock` 排他锁 + 加锁后 fd/path inode 一致性校验与重试；Drop 仅删除同 inode 文件；目录 0700/文件 0600 创建时生效）；`/proc` 进程校验；3 个单元测试覆盖单实例/清理、stale 文件、权限；`status` 显示 `Daemon: running/not running` 与运行中配置；`ctrlc` 启用 `termination` 支持 SIGTERM 清理；systemd unit 增加 `RuntimeDirectory=keyflow`/`RuntimeDirectoryMode=0700`。
- `keyflow status` 提速：无 bitwarden binding 时跳过 `bw status`（本机 0.55s→~0.003s）；有 bitwarden binding 时使用其 `cli_path`、2s 超时并 kill；超时输出 `Bitwarden: timeout ...`。
- 审计：
  - macOS/BSD/enigo：移除 `enigo` 依赖与 `src/input/{keyboard,mouse}.rs`；非 Linux/Windows 输入返回明确“不支持平台”错误；新增 `KeyflowError::UnsupportedPlatform`；移除 macOS TODO/panic；已删除 `memmap2`/`xkbcommon` 等依赖；`cargo audit` 0 vulnerability（无 warning）。
  - G4：新增 `rust-toolchain.toml`（1.96.0 + rustfmt/clippy），workflow 改用 `dtolnay/rust-toolchain@1.96.0`。
  - G5：新增 `.github/workflows/ci.yml`（Linux fmt/clippy/test/musl；Windows fmt/clippy/test/build + windows-agent）。未推送验证（用户要求网络恢复后再推）。
  - G1：全仓 `cargo fmt -- --check` 通过（原失败文件已格式化/删除）。
  - C5：`main.rs` 精简为 2 行，日志/配置覆盖/dispatch 移到 `src/cli/mod.rs::run()`。
  - C9：按 Rust 官方 CLI 指南保留 `println!`，不改（owner 决策，审计预期外部记录）。
  - MIGRATE-1：owner 决策不拆 workspace，保持单 crate。
- 本地验证：Linux `cargo fmt --check`、`clippy -D warnings`、`test`（当时 36+9+20+4=69；修复后新增 3 个 linux_state 测试，共 72）、`cargo audit` 均通过；Xephyr 实测 Linux `run` 状态文件/单实例/`status`/SIGTERM 清理；status 无 bitwarden 3ms、假慢 bw 2s 超时通过；Windows target clippy/check 通过。

- 本地回归验证已通过：`cargo fmt -- --check`；`cargo clippy --all-targets -- -D warnings`；`cargo test`（72 tests）；`cargo audit`（0 vulnerability / 0 warning）；`cargo build --release --target x86_64-unknown-linux-musl`；`cargo xwin build --release --target x86_64-pc-windows-msvc --features windows-agent`；Windows target clippy `-D warnings`；`systemd-analyze verify packaging/systemd/keyflow.service`；两个 workflow YAML 语法解析通过。

- 独立 `audit` 子代理已按 `ai-dev-audit` 流程完成检查（fmt/clippy/test/audit/结构/CI 配置）。其发现 `linux_state` 单实例 `create_new` TOCTOU 竞争窗口（两进程同时启动可能互相删除状态文件）已修复：改为对状态文件持有排他 advisory file lock（`File::try_lock`），`running_pid` 同时校验进程与锁状态；目录 0700/文件 0600；已重新 Xephyr E2E 验证单实例/status/stale/SIGTERM。`docs/AUDIT_REPORT.md`、`docs/AUDIT_LOG.md` 已更新记录本轮核验。
- 子代理会话在输出最终 Markdown 前被中止；审计结论按它已执行的工具结果 + 修复后工作区状态整理，剩余仅 MIGRATE-1（owner 决策保持单 crate）和 C9（owner 决策 CLI println 惯例）两项记录保留。

### 二次独立审计与修复（2026-12-15）
- 第二次独立 `audit` 子代理（`ai-dev-audit` 第四轮）完成检查：G1/G2/G3/G4 pass，G5 warn（ci-gate 不自动跑两条构建命令，本地手工执行均通过）；S5/S1/C1/C2/C5/C10 保持 resolved；保留 MIGRATE-1、C9 两项 owner 决策项。
- 审计新发现并已修复：
  - LINUX-STATE-1（Medium）：`StateGuard::drop` unlink 与 `acquire` 之间残留单实例竞争窗口 → `acquire` 加锁后校验 fd 与路径 inode 一致，不一致则释放重试；`Drop` 仅删除仍指向已锁 inode 的路径；新增 3 个 `linux_state` 单元测试。
  - LINUX-STATE-2（Low）：权限创建后才收紧 → `DirBuilderExt::mode(0o700)`、`OpenOptionsExt::mode(0o600)` 创建时生效，并检查 `set_permissions` 错误；`docs/AUDIT_REPORT.md`、`docs/AUDIT_LOG.md` 已记录修复状态。
- 双平台真机验证（2026-12-15）：
  - Linux X11（Xephyr 隔离，GTK 目标禁用 fcitx IM 环境）：`keyflow run --config` 单实例、`status` 显示 `Daemon: running (pid X)` + 实际配置、无 bitwarden binding 即速返、假慢 bw 2.01s 超时、快速 bw unlocked、`type` 输入 `Abc123中文` 完整、`paste` 输入 `Paste456!` 完整、SIGTERM 清理 pid 文件、stale pid 忽略；`systemd-analyze verify` 通过。
  - Windows 真机（192.168.31.2 / Session 40 交互桌面，测试后已恢复原 `C:\tools\keyflow` Run 键与 agent）：含空格 `--config` 路径；`autostart install` 写 Run（带引号 config）并立即启动 agent；`status` 显示 `Agent: running (pid X)` 与实际配置；`keyflow run` 单实例报 `KeyFlow is already running`；type `Abc123` / `中文Pass123` / 长文本（含中文）完整；scancode `Scan789` 完整；paste `Paste456!` 完整且剪贴板排除格式三项均为 True；`stop` 优雅退出并清理 pid 文件；`autostart status/uninstall` 正常。注意：WinForms 目标需设 `ImeMode=Disable`（或切英文输入法），否则会像真实 IME 一样把注入字符当作拼音组合；Linux 测试需取消 `GTK_IM_MODULE/XMODIFIERS` 等 fcitx 环境变量。
- 审计记录：`docs/AUDIT_REPORT.md`、`docs/AUDIT_LOG.md` 已更新第四轮结果与修复记录。

待完成：
- 等用户审阅后按指示合并到 main / 打标签（当前分支已推送、CI 已通过）。
- 如需更新阶段，先确认 `docs/HANDOVER.md`、`docs/AUDIT_*` 是否随本次提交。
