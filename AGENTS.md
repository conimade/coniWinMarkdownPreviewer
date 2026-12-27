# AGENTS.md — coniWinMarkdownPreviewer 开发与安全宪章

本文件是所有 AI Coding Agents（OpenCode / Claude Code / Cursor 等）在本仓库工作的 **最高优先级行为准则**。在编写、修改或删除任何代码、配置与脚本前，必须严格遵守以下条款。

 
## Windows Shell Rules

- Current OS is Windows, You can use (`pwsh.exe`), if failed, then `powershell.exe`. Never generate Linux/POSIX commands (`grep`, `sed`, `awk`, `cat`, `head`, `tail`, `ls -la`, `rm -rf`, `export`, `which`).
- Prefer OpenCode built-in tools (`read`, `edit`, `write`, `glob`, `grep`) for file reading and searching instead of shell commands.
- When shell commands are needed, use native PowerShell cmdlets (`Get-Content`, `Select-String`, `Get-ChildItem`, `Remove-Item -Recurse -Force`, `$env:VAR=...`).
- 本仓库为 **Windows-only** 项目（Win32 / COM / WebView2），严禁生成 Linux/macOS 专属的构建命令、路径分隔符或脚本。

## PowerShell Environment Rules (`pwsh` 7+ vs. `powershell` 5.1)

1. **Check the Host Version First**
   - Always check `$PSVersionTable.PSVersion.Major` if environment behavior is uncertain.
   - `pwsh.exe` = PowerShell 7+ (.NET Core / .NET 8+).
   - `powershell.exe` = Windows PowerShell 5.1 (.NET Framework 4.x).
2. **Syntax & Operators (Do NOT use PS 7+ syntax in PS 5.1)**
   - **Ternary operator (`?:`)**: Supported in `pwsh` 7+, **syntax error** in 5.1. Use `if (...) { ... } else { ... }`.
   - **Pipeline chain operators (`&&` and `||`)**: Supported in `pwsh` 7+, **invalid** in 5.1. Use `; if ($LASTEXITCODE -eq 0) { ... }` or `-ErrorAction Stop` with `try/catch`.
   - **Null-coalescing (`??` and `??=`)**: Supported in `pwsh` 7+, **syntax error** in 5.1. Use `if ($null -eq $var) { ... }`.
3. **File Encoding (Crucial for UTF-8 & Non-ASCII Characters)**
   - **`pwsh` 7+**: Defaults to **UTF-8 without BOM** across `Out-File`, `Set-Content`, and `>`.
   - **`powershell` 5.1**: Defaults to **UTF-16 LE** (`>` / `Out-File`) or **Windows ANSI/GBK** (`Set-Content`), and reads UTF-8 files without BOM as ANSI (causing garbled text).
   - **Rule**: When writing scripts compatible with both, explicitly pass `-Encoding UTF8` (or use `[System.IO.File]::WriteAllText($path, $text, [System.Text.UTF8Encoding]::new($false))` for strict UTF-8 without BOM).
   - 本仓库源码与 Markdown 样本均为 UTF-8；`handler.rs` 已显式剥离 UTF-8 BOM，新增文件读写逻辑必须保持对 BOM 与非法 UTF-8（`from_utf8_lossy`）的容错。
4. **Cmdlet Parameter & Behavior Differences**
   - **`Invoke-RestMethod` / `Invoke-WebRequest`**:
     - In `powershell` 5.1, `Invoke-WebRequest` uses Internet Explorer's DOM parser unless `-UseBasicParsing` is passed (which fails in headless/Server Core environments). Always include `-UseBasicParsing` if 5.1 compatibility is needed.
     - In `pwsh` 7+, HTTP errors throw an exception by default, and `-SkipHttpErrorCheck` is available (not in 5.1).
   - **`ConvertFrom-Json`**:
     - `-AsHashtable` exists in `pwsh` 7+ only; `powershell` 5.1 only outputs `PSCustomObject`.
   - **`Get-ChildItem` / `Remove-Item`**:
     - Symbolic links and junctions behave differently (`-FollowSymlink` and `-Depth` edge cases). In 5.1, `Remove-Item -Recurse` on directory junctions can traverse into target folders if not handled carefully.
   - **`Start-Process`**:
     - `-ArgumentList` in 5.1 struggles with empty strings or nested quotes compared to `pwsh` 7+. 本项目提权命令（`regsvr32` / `taskkill`）均经 `Start-Process -Verb RunAs` 转发，嵌套引号必须按 README 中的转义写法（`` `"$PWD\...`" ``）仔细验证。
5. **Module & Execution Policy**
   - `pwsh` 7+ and `powershell` 5.1 have **separate module paths** (`Documents\PowerShell\Modules` vs. `Documents\WindowsPowerShell\Modules`) and **separate `$PROFILE` paths**.
   - Windows-only legacy modules (like older WMI `Get-WmiObject`) are removed in `pwsh` 7+; always prefer CIM cmdlets (`Get-CimInstance`), which work in both.

---

## 1. 核心架构铁律（Architecture Invariants）

1. **彻底零 WebView / 零浏览器内核**：
   - **严禁**引入 `webview2-com`、Edge WebView2 SDK、CEF、Electron 或任何基于 HTML/DOM 的渲染依赖。
   - 必须完全采用 **纯 Rust 原生自研排版与渲染管线**：`pulldown-cmark`（语义块 AST）→ `cosmic-text`（混排与流式布局）→ `wgpu` + `glyphon`（主 GPU 渲染）+ `tiny-skia` + GDI（零依赖 CPU 兜底）。
2. **禁止全盘扫描系统字体**：
   - 在 `prevhost.exe` 中调用 `cosmic_text::FontSystem::new()` 会触发全盘扫描 `C:\Windows\Fonts`（导致 200ms–400ms 卡顿）。
   - **强制要求**：必须使用 `FontSystem::new_with_locale_and_db("zh-CN", Database::new())` 并按需定向加载核心系统字体（如 `segoeui.ttf`、`msyh.ttc`、`consola.ttf` / `CascadiaMono.ttf`），确保字体初始化耗时 **< 8ms**。
3. **虚拟视口与惰性塑形（Virtual Viewport & Lazy Shaping）**：
   - 严禁在打开文件时一次性对全文所有段落执行 `cosmic-text` 文本塑形（Shaping）。
   - 必须实现按需排版：首屏以外的 `DocBlock` 仅作高度估算，仅当块进入 `[scroll_y - 300.0, scroll_y + viewport_h + 300.0]` 可视缓冲区时才执行精确塑形与 GPU 字形图集提交。
4. **大文件流式保护**：
   - 超过 `5MB` 的 Markdown 文件必须截断或分片优先解析前 `200KB` 以保障首屏瞬开（≤ 80ms），严禁阻塞 COM `DoPreview` 主线程。

---

## 2. Windows 低完整性沙盒安全红线（Low-Integrity Sandbox Rules）

本 DLL 运行于 Windows File Explorer 预览宿主进程 **`prevhost.exe`（Low Integrity Level）** 中，违反以下任一条款将直接导致 `0x80000003` 异常或被系统拦截：

1. **绝对禁止任何磁盘写入（Zero Disk I/O）**：
   - **严禁**调用 `std::fs::File::create`、`std::fs::write`、`OpenOptions::new().write(true)` 或创建任何临时文件/缓存目录（包括 `%LOCALAPPDATA%` 和 `LocalAppDataLow`）。
   - 所有状态、字形图集（Glyph Atlas）、排版缓存必须 **100% 驻留进程内存**。
2. **严禁任意网络请求与外部子进程**：
   - **严禁**发起任何 HTTP/HTTPS 请求（Markdown 中的远程图片 `![alt](https://...)` 一律降级渲染为带边框的图片占位符 + Alt 文本）。
   - 仅允许在用户**显式左键点击** `http://` 或 `https://` 超链接时，通过 `ShellExecuteW` 交由系统默认浏览器打开；**严禁**执行 `file://`、`cmd://`、`powershell:` 等危险 URI 协议。
3. **FFI / COM 边界 Panic 隔离**：
   - 所有暴露给 Windows COM 与 Win32 消息循环的入口（`DllGetClassObject`、`IPreviewHandler::DoPreview`、`SetWindow`、`Unload`、`WndProc`）**必须**使用 `std::panic::catch_unwind` 包裹。
   - **绝对禁止**任何 Rust `panic!` 跨越 FFI 边界，防止拖垮宿主机 `prevhost.exe` 或 `explorer.exe`。
4. **COM 兼容红线**：
   - 保持现有 CLSID `{8A7E9C41-3F2B-4D19-9E6A-7B2C5D8F1042}` 与 `DllRegisterServer` / `DllUnregisterServer` 注册表契约不变，确保老用户可直接通过 `regsvr32` 覆盖升级。

---

## 3. AI Agent 单任务闭环工作流（Execution Protocol）

1. **每次仅执行 1 个任务**：
   - 读取根目录 `TASKS.md`，严格按顺序领取**唯一一个**未完成的 `[ ]` 任务。禁止跨任务提前修改无关模块，禁止一次性重构整个代码库。
2. **变更前先读后写**：
   - 修改任何文件前，必须先读取目标文件及 `docs/PRD.md` 中对应的技术接口定义，确保结构体字段、方法签名与现有模块一致。
3. **PowerShell 环境指令规范（Windows）**：
   - 在终端执行命令时，优先兼容 Windows PowerShell 5.1 与 PowerShell 7+：使用 `;` 分隔命令而非 `&&`（若在 `pwsh` 中可按需使用），执行构建前若遇到 DLL 被 `prevhost.exe` 锁定（`os error 5`），先执行 `taskkill /f /im prevhost.exe` 释放句柄。
4. **闭环验证与状态更新**：
   - 每个任务编码完成后，必须执行 `cargo check` 与 `cargo test` 验证编译零错误、单元测试全通过。
   - 确认无误后，将 `TASKS.md` 中对应任务的 `[ ]` 更新为 `[x]`，并简明汇报改动文件与验证结果。


**注册冒烟测试（仅限获得开发者批准 + 管理员终端）**：

```powershell
# 注册
regsvr32 "target\release\coni_win_markdown_previewer.dll"
# 人工验证：Win+E 打开资源管理器 -> Alt+P 打开预览窗格 -> 单击 .md 文件确认渲染
# 验证完成后卸载，保持开发机干净
regsvr32 /u "target\release\coni_win_markdown_previewer.dll"
```

- 修改注册/卸载逻辑后，必须额外验证：重复注册幂等、卸载后无残留键值、`.md` 与 `.markdown` 关联均正确恢复。