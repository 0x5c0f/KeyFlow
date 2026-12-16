# KeyFlow

[English](README.en.md) | 简体中文

非粘贴型密码框辅助输入工具 — 通过模拟键盘输入绕过禁止粘贴的密码框，同时支持正常编辑器的粘贴模式。

## 适用场景

- 任何禁用粘贴功能的输入框
- 配合 Bitwarden 等密码管理器使用
- 正常编辑器中的格式化粘贴
- 固定文本快速输入（邮箱、API Key 等）

## 工作原理

1. 用户将鼠标悬停在目标输入框上
2. 按下全局热键（如 F7）
3. KeyFlow 自动：获取鼠标位置 → 点击聚焦 → 从密码管理器获取密码 → 输入密码
4. 根据 `input_mode` 配置选择输入方式：
   - `type`（默认）：模拟键盘逐字输入，绕过禁粘贴字段
   - `paste`：通过剪贴板 + Ctrl+V 粘贴，保留格式

## 系统要求

| 平台 | 状态 | 依赖 |
|------|------|------|
| Linux (X11) | ✅ 支持 | 无（纯 Rust X11 后端） |
| Linux (Wayland) | ❌ 暂不支持 | — |
| macOS | ❌ 不支持（预留平台接口） | — |
| Windows | ✅ 支持（10/11） | 无（Win32 SendInput；用户会话后台进程） |

> **注意：** Linux X11 版本的全局热键与键盘/鼠标注入均使用纯 Rust 的 `x11rb`（XTEST）实现，无需安装额外系统依赖。输入时会按当前键盘布局解析按键（Shift / CapsLock / 多布局），大写字母和符号不会再触发全局键盘映射修改。
>
> **Windows 注意：** Windows 版本使用 `RegisterHotKey` 注册全局热键、`SendInput` 注入键盘/鼠标，以当前用户会话内的后台进程运行（不是 Windows 服务）。若要输入到管理员权限窗口，需要以管理员身份运行 KeyFlow（UIPI 限制）。

## 安装

### 从源码构建

```bash
git clone https://github.com/0x5c0f/keyflow.git
cd keyflow
make build
make install  # 安装到 ~/.local/bin/（无需 sudo）
```

### 从 tarball 安装

```bash
# 下载并解压
tar -xzf keyflow-*-x86_64-linux.tar.gz
cd keyflow-*-x86_64-linux

# 一键安装（二进制 + 配置 + systemd 服务）
make install

# 卸载
make uninstall

# 升级（停止 → 安装 → 启动）
make upgrade
```

### systemd 服务（推荐）

安装后自动启用 systemd 用户服务，实现开机自启和进程守护：

```bash
# 启动服务
systemctl --user start keyflow

# 查看状态
systemctl --user status keyflow

# 查看日志
journalctl --user -u keyflow -f

# 查看 KeyFlow 状态（含 Daemon 运行状态/PID/实际配置路径）
keyflow status
```

Linux 下 `keyflow run` 使用单实例状态文件 `$XDG_RUNTIME_DIR/keyflow/keyflow.pid`（fallback `~/.local/state/keyflow`），systemd unit 通过 `RuntimeDirectory=keyflow` 自动创建/清理该目录；`keyflow status` 会显示 `Daemon: running (pid X)` 或 `not running`，并在 daemon 运行时显示它实际加载的配置文件路径。自定义配置可执行 `systemctl --user edit keyflow` 覆盖 `ExecStart=... run --config /path/to/keyflow.toml`。

### Windows

从 Release 下载 `keyflow-*-windows-x86_64.zip`，解压后包含：

- `keyflow.exe`：命令行工具
- `keyflow-agent.exe`：内部后台进程（由 `keyflow.exe` 管理；直接双击会提示并退出）
- `stop` 通过 `%LOCALAPPDATA%\keyflow\stop.request` 通知 Agent 正常退出，超时后按 PID 兜底终止；`autostart uninstall` 会同时停止运行中的 Agent
- `keyflow.toml.example`、`README.md`、`INSTALL-WINDOWS.md`

配置文件路径：`%APPDATA%\keyflow\keyflow.toml`（可用全局 `--config <PATH>` 指定其他路径）

```powershell
# 前台运行（调试/首次验证，PowerShell 或 CMD）
.\keyflow.exe run

# 另一个终端里用 Ctrl+C 停止；或者停止后台 Agent：
.\keyflow.exe stop

# 后台/开机自启（写入 HKCU Run，登录后自动启动 keyflow-agent.exe，无需管理员）
.\keyflow.exe autostart install   # 写入 HKCU Run 并立即尝试启动 agent
.\keyflow.exe autostart status
.\keyflow.exe autostart uninstall   # 移除自启动并停止运行中的 agent
```

日志路径：`%LOCALAPPDATA%\keyflow\keyflow.log`

Windows 说明：

- 不使用 Windows 服务（Session 0 无法向用户桌面注入输入），采用当前用户登录会话内的后台进程；
- 目标窗口若以管理员权限运行，普通权限的 KeyFlow 无法输入（UIPI 静默丢弃），请以管理员身份运行 `keyflow.exe` / `keyflow-agent.exe`；UAC 安全桌面弹窗无法自动化；
- `type` 模式默认使用 Unicode `SendInput`（`KEYEVENTF_UNICODE`），支持中文/emoji；如遇 RDP/VNC/旧控制台等只接受扫描码的程序，可在 `[settings]` 设置 `type_strategy = "scancode"`；
- 高 DPI/多屏自动启用 Per-Monitor-V2 感知；
- 写入剪贴板的密码会附加 Windows 剪贴板历史/云同步排除格式；
- `paste` 模式在 Windows 上发送 `Ctrl+V`。

### 开发模式

```bash
make build
# 二进制文件在 target/debug/keyflow
```

## 快速开始

### 1. 查看帮助

```bash
keyflow --help
```

### 2. 配置 Bitwarden（可选）

```bash
# 安装 Bitwarden CLI
npm install -g @bitwarden/cli

# 首次登录
bw login

# 解锁并保存会话（交互式输入密码）
keyflow unlock
```

### 3. 添加热键绑定

```bash
# 剪贴板 + 逐字符输入（绕过禁粘贴字段）
keyflow bind add --name "my-server" --hotkey "F7" --provider clipboard

# Bitwarden + 逐字符输入
keyflow bind add --name "vnc-server" --hotkey "F8" --provider bitwarden --item-id "xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx"

# 静态文本（明文）
keyflow bind add --name "邮箱" --hotkey "F9" --provider static --content "user@example.com"

# 静态文本（加密）
keyflow bind add --name "API Key" --hotkey "F10" --provider static --content "enc:v1:xxx" --encrypted

# 组合键 — 使用修饰键
keyflow bind add --name "secure" --hotkey "Ctrl+Shift+F7" --provider clipboard

# 指定输入模式 / 缓存时间 / 剪贴板清理时间（可选）
keyflow bind add --name "编辑器粘贴" --hotkey "F11" --provider clipboard --input-mode paste
keyflow bind add --name "缓存密码" --hotkey "F12" --provider bitwarden --item-id "xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx" --input-mode type --cache-secs 300 --clipboard-clear-after-secs 5
```

### 热键格式

支持单键和组合键，用 `+` 连接修饰键：

| 格式 | 示例 | 说明 |
|------|------|------|
| 单键 | `F7` | 功能键直接使用 |
| 修饰键+键 | `Ctrl+F7` | 一个修饰键 |
| 多修饰键+键 | `Ctrl+Shift+F7` | 多个修饰键 |
| 修饰键+字母 | `Ctrl+P` | 修饰键+普通键 |

**支持的修饰键：** `Ctrl`、`Shift`、`Alt`、`Super`

**支持的按键：** `F1`-`F24`、`A`-`Z`、`0`-`9`、`Space`、`Tab`、`Esc`、`Enter`、`Backspace`、`Delete`、`Insert`、`Home`、`End`、`PageUp`、`PageDown`、方向键、标点符号

查看绑定：
```bash
keyflow bind list
```

### 4. 启动 daemon

```bash
# 前台运行（调试用/查看日志）
keyflow run

# 后台运行：Linux 推荐使用 systemd 用户服务
systemctl --user start keyflow

# Windows 后台/开机自启：keyflow.exe autostart install（见 Windows 小节）
```

### 5. 使用

1. 将鼠标悬停在目标输入框上
2. 按 F7（或你配置的热键）
3. 密码自动输入

## 输入模式

每个 binding 可配置 `input_mode`，控制文本如何传递到目标字段：

| 模式 | 行为 | 适用场景 |
|------|------|---------|
| `auto` | 默认，等同于 `type` | 未配置时的安全默认值 |
| `type` | 逐字符键盘输入 | 禁粘贴字段（VNC、密码框） |
| `paste` | 剪贴板粘贴（普通应用 Ctrl+V；终端自动改用 Ctrl+Shift+V / Shift+Insert） | 正常编辑器、终端（保留格式） |

**配置示例：**

```toml
# 逐字符输入（绕过禁粘贴字段）
[[bindings]]
name = "VNC 密码"
hotkey = "F7"
provider = "clipboard"
input_mode = "type"

# 粘贴模式（保留格式）
[[bindings]]
name = "编辑器粘贴"
hotkey = "F8"
provider = "clipboard"
input_mode = "paste"
```

## 静态文本输入

除了从剪贴板或 Bitwarden 获取内容，还可以直接在配置文件中定义要输入的文本：

### 明文模式

```toml
[[bindings]]
name = "邮箱地址"
hotkey = "F7"
provider = "static"
content = "user@example.com"
```

### 加密模式

对于敏感内容（如 API Key），可以使用加密存储：

1. 在配置文件中设置加密密钥：

```toml
[settings]
encryption_key = "your-secret-key"
```

2. 使用 `keyflow encrypt` 命令加密内容：

```bash
keyflow encrypt "your-api-key"
# 输出: enc:v1:aGVsbG8gd29ybGQ...
```

3. 在绑定中使用加密内容：

```toml
[[bindings]]
name = "API Key"
hotkey = "F8"
provider = "static"
content = "enc:v1:aGVsbG8gd29ybGQ..."
encrypted = true
```

**安全说明：** 加密密钥存储在配置文件中，与加密内容在同一位置。这提供了基本的保护，防止配置文件被直接查看时泄露敏感内容。

## 剪贴板清理

每个 binding 可独立配置剪贴板清理时间：

```toml
# 全局默认 5 秒后清理
[settings]
clipboard_clear_after_secs = 5

# 此 binding 3 秒后清理
[[bindings]]
name = "快速清理"
hotkey = "F7"
provider = "clipboard"
clipboard_clear_after_secs = 3

# 此 binding 不清理
[[bindings]]
name = "保留剪贴板"
hotkey = "F8"
provider = "clipboard"
clipboard_clear_after_secs = 0
```

**优先级：** binding 级别 > 全局设置

**行为：** 延迟时间到达后，如果剪贴板内容仍为本次输入的文本，KeyFlow 会将其恢复为输入前的内容（原内容不是文本时清空）；如果用户在等待期间复制了新内容，不会误删。

**粘贴模式：** 粘贴期间 KeyFlow 会保持对剪贴板的占用（X11 selection owner），确保粘贴拿到的是本次输入内容，避免第一次粘贴失败或粘到旧剪贴板内容。普通应用模拟 Ctrl+V；检测到终端窗口（GNOME Terminal、Konsole、xterm、Alacritty、kitty 等）时会自动改用终端粘贴快捷键（Ctrl+Shift+V 或 Shift+Insert），避免在终端里变成 quoted-insert（出现 `^M`）。

## CLI 命令

全局参数 `--config <PATH>` 可为任意命令指定配置文件（默认使用平台配置路径）：

```bash
keyflow --config /path/to/keyflow.toml run
keyflow run --config /path/to/keyflow.toml
keyflow --config /path/to/keyflow.toml bind list
```

```
keyflow
├── run              # 前台启动 daemon（监听热键）
├── stop             # 停止 daemon（Windows: 停止后台 Agent）
├── status           # 查看 daemon (Linux)/Agent (Windows) 和 Bitwarden 状态
├── bind
│   ├── add          # 添加热键绑定
│   ├── remove       # 删除热键绑定
│   └── list         # 列出所有绑定
├── config
│   ├── show         # 显示当前配置
│   └── path         # 显示配置文件路径
├── unlock           # 解锁 Bitwarden
├── encrypt          # 加密文本（用于 static 绑定）
└── autostart        # Windows 专用：install / uninstall / status（支持 --config）
```

## 配置文件

配置文件路径：Linux `~/.config/keyflow/keyflow.toml`，Windows `%APPDATA%\keyflow\keyflow.toml`；也可用全局 `--config <PATH>` 指定任意路径。

完整配置示例见 [`keyflow.toml.example`](keyflow.toml.example)。

```toml
[settings]
clipboard_clear_after_secs = 5
# encryption_key = "your-secret-key"  # 用于加密 static 绑定的内容
# focus_delay_ms = 120               # 点击目标后等待焦点稳定（默认 Linux 60 / Windows 120）
# type_delay_ms = 2                  # 字符/按键间隔（默认 Linux 1 / Windows 2）
# type_strategy = "unicode"          # Windows type 模式：unicode（默认）或 scancode（RDP/VNC/旧程序）

[[bindings]]
name = "VNC 密码"
hotkey = "F7"
provider = "bitwarden"
item_id = "xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx"
input_mode = "type"
cache_secs = 300

[[bindings]]
name = "编辑器粘贴"
hotkey = "F8"
provider = "clipboard"
input_mode = "paste"
clipboard_clear_after_secs = 0

[[bindings]]
name = "邮箱地址"
hotkey = "F9"
provider = "static"
content = "user@example.com"
```

## 开发

```bash
# 构建
make build

# 运行测试
make test

# 代码检查
make check

# 清理
make clean

# 显示所有可用命令
make help
```

## 架构

```
src/
├── lib.rs          # 库入口
├── main.rs         # CLI 入口
├── error.rs        # 统一错误类型
├── crypto.rs       # 加密/解密（AES-256-GCM + Argon2id）
├── clipboard_holder.rs # 剪贴板持有者（X11 selection 保活/恢复；Windows 剪贴板历史排除）
├── autostart.rs    # per-user 自启动（Windows HKCU Run）
├── linux_state.rs  # Linux 单实例/PID 与配置状态（XDG_RUNTIME_DIR）
├── windows_ipc.rs  # Windows 单实例与停止请求（仅 Windows 编译）
├── config/         # 配置管理（TOML 解析）
│   ├── mod.rs      # Config、Settings
│   └── binding.rs  # Binding、InputMode
├── provider/       # 密码提供者
│   ├── mod.rs      # PasswordProvider trait
│   ├── clipboard.rs# 剪贴板提供者
│   ├── bitwarden.rs# Bitwarden CLI 提供者
│   ├── static_provider.rs # 静态文本提供者
│   └── cached.rs   # 密码缓存包装器
├── input/          # 输入模拟
│   ├── mod.rs      # InputEngine trait + 平台选择
│   ├── x11.rs      # Linux X11 后端（x11rb XTEST，按键盘布局解析/Shift/CapsLock）
│   ├── win.rs      # Windows 后端（SendInput Unicode/扫描码/Ctrl+V，DPI 感知）
├── hotkey/         # 全局热键管理
│   ├── mod.rs      # HotkeyManager trait
│   ├── keys.rs     # 平台无关快捷键解析（Key/修饰键 flags）
│   ├── linux.rs    # X11 实现
│   └── windows.rs  # Windows RegisterHotKey 实现
├── daemon.rs       # 后台守护进程
├── bin/
│   └── keyflow-agent.rs # Windows 无控制台后台进程（--features windows-agent）
└── cli/            # CLI 命令定义
```

## License

MIT
