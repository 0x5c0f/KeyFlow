# KeyFlow Windows 安装与测试说明

解压后的文件：

- `keyflow.exe`：命令行工具
- `keyflow-agent.exe`：内部后台进程（由 `keyflow.exe` 管理，请勿直接双击；直接双击会弹出提示并退出）
- `keyflow.toml.example`：配置示例
- `README.md`：完整说明

## 配置文件

复制 `keyflow.toml.example` 到 `%APPDATA%\keyflow\keyflow.toml` 并按需修改。

也可以用全局参数 `--config <PATH>` 指定配置文件（相对路径会在当前目录解析为绝对路径；autostart 会把绝对路径写入 Run 项）：

```powershell
.\keyflow.exe --config D:\keyflow\keyflow.toml run
.\keyflow.exe --config D:\keyflow\keyflow.toml autostart install
```

## 快速测试（前台）

1. 打开一个终端（PowerShell 或 CMD），确认没有旧的 KeyFlow 在运行：
   ```powershell
   .\keyflow.exe stop
   ```
2. 前台启动（用于查看日志；也可以直接 `keyflow.exe run` 看控制台日志）：
   ```powershell
   .\keyflow.exe run
   ```
   如果 `keyflow.exe run` 报已运行，说明 `keyflow-agent.exe` 已在后台运行，先执行 `.\keyflow.exe stop`。
3. 编辑配置，至少确认绑定的 hotkey / provider / input_mode：
   ```powershell
   .\keyflow.exe config path
   .\keyflow.exe config show
   .\keyflow.exe bind list
   ```
4. 在普通文本框中复制一段测试文本（或使用 static/bitwarden provider），将鼠标悬停在目标输入框上，按热键测试：
   - `type` 模式绑定：英文、大写、符号、中文、换行、emoji 都应正确输入；
   - `paste` 模式绑定：普通编辑器应粘贴，Windows Terminal/conhost 应粘贴（Ctrl+V）；
   - 连续触发两次、按住热键 1 秒（应只触发一次）、按组合热键（如 Ctrl+Shift+F9）不应出现修饰键卡住；
   - 触发后立即把鼠标/焦点切到别的窗口，确认不会把密码输入到错误窗口（如出现请记录）。
5. 若遇到某些旧程序/RDP/VNC 字符丢失或错位，在 `%APPDATA%\keyflow\keyflow.toml` 的 `[settings]` 加：
   ```toml
   type_strategy = "scancode"
   ```
   然后重启 KeyFlow 再测。

## 后台 / 开机自启

```powershell
.\keyflow.exe autostart install   # 写入 HKCU\...\Run，并立即启动 keyflow-agent.exe（若未运行；无需管理员）
# 指定自定义配置：.\keyflow.exe --config D:\keyflow\keyflow.toml autostart install

.\keyflow.exe autostart status
.\keyflow.exe autostart uninstall # 移除自启动，并停止当前正在运行的 agent
.\keyflow.exe stop                # 停止后台 agent（文件停止请求 + PID 兜底终止）
.\keyflow.exe status              # 查看 agent PID / Bitwarden / 配置路径
```

- `autostart install` 会注册下次登录自启动（Run 项带 `--managed` 参数），并尝试立即启动 agent；如果当前不是交互式桌面会话（例如通过 Windows OpenSSH 的非交互会话调用），RegisterHotKey 会失败退出，此时只完成注册，下次在桌面登录时会正常启动。
- `keyflow-agent.exe` 不应直接双击运行：没有 `--managed` 参数时会弹出说明并退出，不会在后台静默启动。
- `stop` 通过 `%LOCALAPPDATA%\keyflow\stop.request` 通知 agent 正常退出；若 2.5 秒内无响应会按 PID 强制结束（权限不足时会提示以管理员身份运行）。

日志文件：`%LOCALAPPDATA%\keyflow\keyflow.log`

## 已知限制 / 常见问题

- 若日志出现 `RegisterHotKey failed ... os error 1409`（热键已被注册），说明配置中的热键被其它程序占用（例如 F12 常被其他软件占用），请在 `keyflow.toml` 中更换 hotkey 后重启 KeyFlow。
- 不是 Windows 服务（Session 0 无法向用户桌面注入输入）。
- 向管理员权限窗口输入需以管理员身份运行 KeyFlow（UIPI 限制）；UAC 弹窗无法自动化。
- 中文输入法开启时，type 模式使用 Unicode SendInput 一般不受影响；若某些旧程序有异常可尝试 `type_strategy = "scancode"`。
- 若高 DPI/多屏下光标位置或点击落点不对，请记录屏幕缩放比例、显示器坐标布局和日志。
