# AGENTS.md — coniWinMarkdownPreviewer 开发与安全宪章

本文件是所有 AI Coding Agents（OpenCode / Claude Code / Cursor 等）在本仓库工作的 **最高优先级行为准则**。在编写、修改或删除任何代码、配置与脚本前，必须严格遵守以下条款。

> **项目速览（Project Snapshot）**
> - **项目**：`coniWinMarkdownPreviewer` — 原生 Windows 资源管理器预览窗格处理器（COM `IPreviewHandler`），为 `.md` / `.markdown` 文件提供 GitHub 风格渲染。
> - **形态**：Rust `cdylib` DLL（`coni_win_markdown_previewer.dll`），经 `regsvr32` 注册，运行于 `prevhost.exe`（低完整性级别 / STA）宿主内。
> - **渲染管线**：`IStream` 读取 → `pulldown-cmark` 解析 → 内嵌 GitHub CSS 的 HTML → Edge WebView2 显示（脚本禁用 + 严格 CSP）。
> - **运行时依赖**：仅 Microsoft Edge WebView2 Runtime，零 .NET / 零外部运行时。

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

## 1. 执行纪律与防死循环规范（Execution Rules）

- **行动优先（Action Over Deliberation）**：在调用工具前，分析思考不超过 3 句话。立即通过读取文件、运行命令或局部修改来验证假设，禁止空想。
- **拒绝分析瘫痪（No Analysis Paralysis）**：遇到存在多种实现方式的细节问题时，选择最简单、可工作的方案直接落地，通过编译器和测试结果来验证，而不是在思考中反复权衡。
- **严格循环限制（Strict Loop Limit）**：在没有产生实质性的状态变更（如修改代码、运行新测试、切换排查方向）之前，严禁重复相同的推理步骤或反复重读同一份文件。
- **DLL 占用不空转**：`cargo build` 报 `Access is denied (os error 5)` 说明 DLL 被 `prevhost.exe` 锁定，必须按第 7 节的解锁流程处理后重建，严禁原地反复重试同一构建命令。

---

## 2. 工作区导航与必读顺序（Context Navigation）

在修改任何代码前，必须按顺序检查以下项目文档（若文件存在）：

1. **需求与架构设计**：阅读 `./README.md` `./docs/PRD.md`，确认功能边界（安装注册、预览渲染、卸载、故障排查）与核心架构，将其作为唯一真实来源（Source of Truth）。
2. **开发与安全宪章**：阅读本文件（`./AGENTS.md`），确认数据安全红线与技术栈约束。
3. **原子化任务清单**：
   - 阅读 `./TASKS.md`（若存在），每次 **仅领取 1 个未完成的 `[ ]` 任务**。完成编码并验证通过后，将其标记为 `[x]`（或按项目约定归档），git commit，再进入下一个任务。
   - 在修复代码库中的问题后，阅读根目录下的 `PROBLEMS_REPORTS_SPEC.md`（若存在），标准化地记录问题分析与修复过程。所有修复的问题都必须在 `problems/` 目录下生成对应的分析报告，以便于知识沉淀、代码审查和后续回溯。

**源码地图（Code Map）**：

| 路径 | 职责 |
| --- | --- |
| `src/lib.rs` | COM DLL 基础设施：`DllMain` / `DllGetClassObject` / `DllCanUnloadNow` / `DllRegisterServer` / `DllUnregisterServer`、`IClassFactory`、注册表注册与卸载 |
| `src/handler.rs` | `IPreviewHandler` / `IInitializeWithStream` / `IOleWindow` 实现；流读取（5 MiB 截断、UTF-8 BOM 剥离）；预览生命周期编排 |
| `src/markdown.rs` | `pulldown-cmark` 解析 → HTML 组装（内嵌 CSS + CSP 头），纯函数渲染层 |
| `src/webview.rs` | Win32 宿主窗口类 + WebView2 环境/控制器创建、resize / destroy、低完整性用户数据目录 |
| `assets/github-markdown.css` | GitHub 风格样式（亮/暗自适应），经 `include_str!` 编译期内嵌进 DLL |
| `Cargo.toml` | 依赖锁定与 release profile（体积优化：`opt-level="s"` + LTO + strip） |

---

## 3. 数据安全与持久化红线（最高优先级）

保障用户系统状态（注册表）、WebView2 用户数据及已发布契约的向后兼容性是最高原则：

1. **严禁破坏性注册表与契约变更**：
   - 本项目的"持久化状态"是 Windows 注册表项与 WebView2 用户数据目录。注册/卸载逻辑必须 **幂等、可逆、最小化**。
   - `RegDeleteTreeW` / `RegDeleteValueW` 只允许作用于本项目自有的键：`HKCR\CLSID\{8A7E9C41-3F2B-4D19-9E6A-7B2C5D8F1042}`、`HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\PreviewHandlers` 下本项目 CLSID 对应的值、`.md` / `.markdown` 的 `ShellEx\{8895b1c6-b41f-4c1c-a562-0d564250836f}` 子键。严禁删除整个 `.md` 键、整个 `PreviewHandlers` 键或其他厂商（如 PowerToys）的处理器条目。
   - **CLSID 是已发布契约**：`{8A7E9C41-3F2B-4D19-9E6A-7B2C5D8F1042}` 一经发布严禁变更，否则已安装用户升级后预览失联并产生注册表残留。
2. **卸载清理最小化（逻辑删除优先的项目化落地）**：
   - 卸载只移除本项目写入的键值，严禁"顺手清理"共享键、用户文档或 WebView2 用户数据目录；`%LOCALAPPDATA%Low\coniWinMarkdownPreviewer` 仅在 README 指引下由用户手动可选删除。
3. **强制原子写入（Atomic Write）**：
   - 未来若引入本地配置/状态文件，严禁直接打开原文件覆盖写入（防止崩溃或断电导致文件损坏清空）。
   - 必须遵循标准原子写入流程：`写入临时文件 (.tmp) -> 刷盘校验 (fsync) -> 原子重命名覆盖原文件 (rename)`。
4. **并发与宿主线程安全**：
   - DLL 以 `ThreadingModel = Apartment`（STA）注册，`RefCell` / `Rc` 状态严禁跨线程共享或发送到其他线程。
   - 严禁阻塞 `prevhost.exe` 的 UI/消息循环：流读取必须保留 **5 MiB 上限（`MAX_MARKDOWN_BYTES`）** 与分块读取；WebView2 初始化必须走异步完成回调，严禁自旋阻塞等待。
5. **不可信内容渲染安全（Security Invariants）**：
   - 预览的 Markdown 属于不可信输入。严禁开启 WebView2 脚本执行（保持 `SetIsScriptEnabled(false)`）、严禁开启 DevTools、严禁放宽 HTML 中的 CSP（`default-src 'none'; style-src 'unsafe-inline'; img-src data: https: http:;`）。
   - WebView2 用户数据目录必须位于低完整性可写的 `LocalAppDataLow`（`%LOCALAPPDATA%Low\coniWinMarkdownPreviewer`），严禁改到普通 `%LOCALAPPDATA%` 或 DLL 所在目录。
   - 沙箱参数（`--no-sandbox --disable-gpu-sandbox --disable-features=RendererCodeIntegrity`）是为低完整性 prevhost 定制的兼容性开关，任何调整必须走第 4 节确认门禁。
6. **密钥与敏感信息隔离**：
   - 严禁在代码中硬编码任何 API Key、私钥、密码或 Token，严禁将敏感凭证写入日志或提交至 Git 仓库。

---

## 4. 变更前强制确认机制（Stop-and-Ask Gate）

在执行以下高风险操作前，**必须停止编码，向开发者列出影响范围与迁移/回滚方案，获得明确批准后再动手**：

1. **核心契约变更**：修改 CLSID、prevhost AppID（`{6d2b5079-2f0b-48dd-ab7f-97cec514d30b}`）、`IPreviewHandler` ShellEx GUID、`ThreadingModel`、DLL 导出函数签名或注册表布局。
2. **底层注册/卸载逻辑变更**：修改 `register_server` / `unregister_server`、`DllGetClassObject` 类工厂逻辑或 WebView2 用户数据目录位置。
3. **批量系统操作**：编写批量注册表清理脚本、批量删除文件或影响其他应用文件关联的逻辑。
4. **核心工程配置变更**：修改 `Cargo.toml`（新增依赖、`windows` crate features、release profile）、`assets/github-markdown.css` 或 CI/CD 配置。
5. **安全边界变更**：调整 CSP、脚本/DevTools 开关、WebView2 沙箱参数或 5 MiB 输入上限。

---

## 5. 架构边界与技术栈约束

- **技术栈锁定**：Rust（edition 2021，target `x86_64-pc-windows-msvc`）+ `windows` / `windows-core` 0.58 + `webview2-com` 0.33 + `pulldown-cmark` 0.12，产物为 `cdylib` DLL。严禁引入 .NET、Node.js、Electron 等外部运行时或未经批准的重型依赖；严禁擅自更改 crate 产物类型。
- **职责解耦**（与第 2 节源码地图对应）：
  - `markdown.rs` 是纯函数渲染层，严禁引入 Win32 / COM / WebView2 依赖，保持可独立单测。
  - `webview.rs` 只负责宿主窗口与 WebView2 生命周期，严禁在其中做 Markdown 解析或注册表操作。
  - `handler.rs` 只做 COM 接口编排与状态管理；注册表读写只集中在 `lib.rs`。
- **unsafe 纪律**：`unsafe` 块保持最小化；FFI 入参指针必须先判空（返回 `E_POINTER`）；HRESULT 一律转为 `windows::core::Result` 传播，严禁静默吞错；`Unload` / `Drop` 必须完整释放 WebView2 控制器与宿主窗口，防止句柄泄漏。
- **体积约束**：release profile 以体积优先（`opt-level="s"`、`lto=true`、`codegen-units=1`、`strip=true`），新增依赖须评估对 DLL 体积的影响。

---

## 6. 调试隔离与命令行操作禁令

1. **严禁污染真实系统状态**：
   - 注册表是机器级全局状态：未经开发者批准，严禁在开发机执行 `regsvr32`（注册/卸载）做实验；单元测试只覆盖纯逻辑（如 `render_markdown_to_html`），文件读写一律使用独立临时目录。
   - 严禁把开发机真实用户文档目录当作测试样本来源或写入目标。
2. **禁止破坏现场式调试**：
   - 排查"预览不可用"时，严禁上来就删注册表、删 WebView2 用户数据目录或卸载重装；必须先无损排查：核对注册表键值、确认 WebView2 Runtime 已安装、检查 `.md` 关联是否被其他处理器（PowerToys 等）抢占、确认 DLL 未被移动或删除。
3. **进程操作禁令**：
   - 严禁结束 `explorer.exe`（会摧毁用户桌面会话）。仅当重建被锁 DLL 时，才按第 7 节流程结束 `prevhost.exe` / `msedgewebview2.exe`。
4. **高危 Git 与代码操作禁令**：
   - **严禁执行** `git reset --hard`、`git clean -fd`、`rm -rf` 或 `git push --force`。
   - **严禁** 为了绕过编译或 CI 报错而删除已有单元测试、注释断言、关闭静态检查（clippy）或吞掉异常/错误。

---

## 7. 单任务原子化验证门禁（Verification Gate）

每次仅完成 1 个任务，修改完成后必须运行项目对应的自动化校验命令，全部通过后方可结束当前任务：

- **格式与静态检查**：`cargo fmt --check`；`cargo clippy --all-targets -- -D warnings`
- **构建与类型检查**：`cargo check`
- **自动化测试**：`cargo test`
- **发布构建**：`cargo build --release`（产物：`target\release\coni_win_markdown_previewer.dll`）

**DLL 被锁（`os error 5`）的标准解锁重建流程**（严禁反复重试构建）：

```powershell
Start-Process taskkill -ArgumentList "/f /im prevhost.exe /im msedgewebview2.exe" -Verb RunAs -Wait
cargo build --release
```

**注册冒烟测试（仅限获得开发者批准 + 管理员终端）**：

```powershell
# 注册
regsvr32 "target\release\coni_win_markdown_previewer.dll"
# 人工验证：Win+E 打开资源管理器 -> Alt+P 打开预览窗格 -> 单击 .md 文件确认渲染
# 验证完成后卸载，保持开发机干净
regsvr32 /u "target\release\coni_win_markdown_previewer.dll"
```

- 修改注册/卸载逻辑后，必须额外验证：重复注册幂等、卸载后无残留键值、`.md` 与 `.markdown` 关联均正确恢复。