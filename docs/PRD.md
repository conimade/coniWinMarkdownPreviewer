# 产品与技术需求文档（PRD v2.0）
## 项目名称：coniWinMarkdownPreviewer（纯 Rust 原生自研排版渲染引擎重构版）

---

## 1. 文档概述与重构背景

### 1.1 项目定位
`coniWinMarkdownPreviewer` 是一款面向 Windows 10 / Windows 11 的原生文件资源管理器（File Explorer）预览窗格扩展（COM `IPreviewHandler`），支持 `.md` 与 `.markdown` 文件的即时高亮与富文本排版预览。

### 1.2 为什么从 WebView2 重构为自研引擎？
v1.0 版本依赖 Edge WebView2 (`webview2-com`) 进行 HTML 渲染，在实际生产与 Windows 低完整性沙盒（`prevhost.exe`）环境下暴露出以下架构痛点：
1. **启动与内存开销巨大**：每次预览需拉起多个 `msedgewebview2.exe` 渲染进程，冷启动耗时 300ms–800ms，单文件预览内存占用常超 120MB。
2. **低完整性沙盒（Low-Integrity）权限受限**：WebView2 强制依赖用户数据目录（UDF），在 `prevhost.exe` 沙盒中极易触发 `0x80000003` 初始化异常或文件锁定问题。
3. **重编译与部署锁死**：`msedgewebview2.exe` 驻留导致更新 DLL 时频繁报错 `Access is denied (os error 5)`。

### 1.3 重构核心目标（v2.0）
参照 `conimade/conilibrary` 中 `vplib-reader` 的自研排版渲染内核架构，彻底剥离 WebView2 及一切外部浏览器运行时，构建 **100% 纯 Rust、零磁盘写入、GPU/CPU 双模自研 Markdown 排版渲染引擎**：
- **极速冷启动**：首屏渲染延迟 **< 30ms**。
- **极致轻量化**：单 DLL 编译产物，运行时常驻内存 **< 25MB**。
- **沙盒零风险**：纯内存运行，完全不读写 `LocalAppDataLow` 或任何磁盘缓存目录。

---

## 2. 总体系统架构设计

### 2.1 架构分层流水线（Pipeline）

```text
[Windows File Explorer (prevhost.exe - Low Integrity)]
       │  COM: IInitializeWithStream / IInitializeWithFile
       ▼
┌──────────────────────────────────────────────────────────┐
│ 1. 流式输入与安全校验层 (Input & Guard)                    │
│    - UTF-8 / UTF-16LE (BOM) 自动解码与编码容错           │
│    - 大文件保护：>5MB 文件首屏优先解析前 200KB，其余增量加载 │
└──────────────────────────┬───────────────────────────────┘
                           ▼
┌──────────────────────────────────────────────────────────┐
│ 2. Markdown 语义块解析器 (src/markdown/parser.rs)        │
│    - 基于 pulldown-cmark 事件流转换为强类型 DocBlock 树   │
│    - 提取富文本样式片段 TextSpan (粗体/斜体/代码/删除线/链接) │
└──────────────────────────┬───────────────────────────────┘
                           ▼
┌──────────────────────────────────────────────────────────┐
│ 3. 主题与流式排版引擎 (src/layout/)                      │
│    - 自动读取注册表 AppsUseLightTheme 匹配 Light/Dark 配色 │
│    - cosmic-text 字体系统（定向加载系统字体，毫秒级初始化） │
│    - 计算每个 DocBlock 绝对坐标 (y_offset, height)        │
└──────────────────────────┬───────────────────────────────┘
                           ▼
┌──────────────────────────────────────────────────────────┐
│ 4. 原生 Win32 预览窗口与虚拟视口 (src/render/window.rs)  │
│    - CreateWindowExW 原生子窗口 (WS_CHILD | WS_VSCROLL)  │
│    - 虚拟视口裁剪：仅提交 [scroll_y, scroll_y + H] 可见块  │
│    - 交互状态机：滚轮/滚动条、文本划选复制、链接跳转      │
└──────────────────────────┬───────────────────────────────┘
                           ▼
┌──────────────────────────────────────────────────────────┐
│ 5. 双模光栅化后端 (GPU 优先 + CPU 零依赖兜底)            │
│    ├── 主后端：wgpu (DX12 / WARP) + glyphon 字形图集渲染   │
│    └── 兜底后端：tiny-skia 离屏光栅化 + GDI BitBlt 绘制    │
└──────────────────────────────────────────────────────────┘
```

---

## 3. 功能需求规范（Functional Requirements）

### 3.1 Markdown 语法支持矩阵（GFM 标准）
| 语法元素 | 支持级别 | 视觉与排版规范 |
| :--- | :---: | :--- |
| **标题 (`H1` – `H6`)** | 完整支持 | 阶梯字号（28px → 14px），`H1`/`H2` 底部带 1px 浅色分割底线，支持段前/段后留白 |
| **段落 (`Paragraph`)** | 完整支持 | 15px 正文字号，1.6 倍行高，支持中英文混排自动换行与标点避头尾优化 |
| **行内富文本 (`TextSpan`)** | 完整支持 | 支持 **粗体**、*斜体*、***粗斜体***、~~删除线~~、`行内代码`（圆角浅灰底色）、超链接（主题蓝 + 悬停下划线） |
| **代码块 (`CodeBlock`)** | 完整支持 | 等宽字体（`Cascadia Code` / `Consolas`），圆角背景卡片 + 1px 边框；超长行支持自动折行或横向偏移 |
| **引用块 (`BlockQuote`)** | 完整支持 | 左侧 4px 垂直色条，内缩进 16px，文字颜色降阶柔和显示，支持多层嵌套引用 |
| **有序 / 无序列表** | 完整支持 | 支持多级缩进（每级 24px），无序列表渲染圆点/空心圆/方块标记，有序列表渲染对齐数字序号 |
| **任务列表 (`TaskList`)** | 完整支持 | 渲染矢量复选框（`[ ]` 未选中方框 / `[x]` 主题色勾选框） |
| **表格 (`Table`)** | 完整支持 | 表头加粗与底色区分，奇偶行斑马纹微弱交替背景，单元格 1px 网格边框，支持左/中/右文本对齐 |
| **水平分割线 (`HR`)** | 完整支持 | 1px 水平居中贯穿线，上下 16px 呼吸间距 |
| **图片占位 (`Image`)** | 安全降级 | 出于沙盒网络隔离与瞬开性能考虑，不发起外部 HTTP 请求；渲染为带边框的图片图标 + `Alt 文本` 标签 |

### 3.2 主题与自适应外观
- **系统深浅色联动**：启动时读取 `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize\AppsUseLightTheme`：
  - `1`：启用 **GitHub Light** 主题（背景 `#FFFFFF`，正文 `#1F2328`，代码块底色 `#F6F8FA`）。
  - `0`：启用 **GitHub Dark** 主题（背景 `#0D1117`，正文 `#E6EDF3`，代码块底色 `#161B22`）。
- **响应窗口缩放 (`WM_SIZE`)**：拖动资源管理器预览窗格宽度时，防抖（16ms 内）触发流式重排，保持当前阅读锚点（Anchor Block）相对位置不丢失。
- **高 DPI 适配（Per-Monitor DPI V2）**：正确获取宿主机 `GetDpiForWindow`，所有字号、间距、边框线宽按 `dpi / 96.0` 缩放，杜绝高分屏模糊。

### 3.3 用户交互功能
1. **平滑滚动**：
   - 支持鼠标滚轮（`WM_MOUSEWHEEL`）及高精度触控板像素级增量滚动。
   - 联动原生 Win32 垂直滚动条（`WS_VSCROLL`），支持拖拽滑块、点击轨道翻页、键盘 `Up`/`Down`/`PageUp`/`PageDown`/`Home`/`End` 导航。
2. **文本划选与复制**：
   - 鼠标左键按下拖拽可跨段落选择文本，渲染半透明主题色选区高亮。
   - 支持 `Ctrl + C` 或右键菜单“复制”，通过 Win32 Clipboard API (`OpenClipboard` / `SetClipboardData(CF_UNICODETEXT)`) 写入纯文本。
3. **超链接交互**：
   - 鼠标悬停在链接 `TextSpan` 上时，光标自动切换为手型（`IDC_HAND`）。
   - 左键点击 `http://` 或 `https://` 链接时，调用 `ShellExecuteW` 交由系统默认浏览器安全打开（严禁打开本地可执行文件协议如 `file://` 或 `cmd://`）。

---

## 4. 核心技术实现细节（参照 `conilibrary`）

### 4.1 语义块解析器 (`src/markdown/parser.rs`)
摒弃拼接 HTML 字符串的做法，直接消费 `pulldown_cmark::Parser` 事件流构建扁平化块数组 `Vec<DocBlock>`：
```rust
pub struct TextSpan {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub strikethrough: bool,
    pub code: bool,
    pub link_url: Option<String>,
}

pub enum DocBlock {
    Heading { level: u8, spans: Vec<TextSpan> },
    Paragraph { spans: Vec<TextSpan> },
    CodeBlock { language: Option<String>, code: String },
    BlockQuote { blocks: Vec<DocBlock> },
    ListItem { ordered: bool, number: Option<u64>, depth: u16, checked: Option<bool>, spans: Vec<TextSpan> },
    Table { alignments: Vec<Alignment>, headers: Vec<Vec<TextSpan>>, rows: Vec<Vec<Vec<TextSpan>>> },
    ThematicBreak,
}
```

### 4.2 字体系统加速策略 (`cosmic-text`)
在 `prevhost.exe` 中，若调用 `FontSystem::new()` 默认全盘扫描 `C:\Windows\Fonts` 的数百个字体文件，会造成 200ms–400ms 的冷启动延迟。
- **优化方案**：使用 `FontSystem::new_with_locale_and_db("zh-CN", Database::new())`，仅通过路径直接定向加载核心系统字体（如 `segoeui.ttf`、`msyh.ttc`、`consola.ttf` / `CascadiaMono.ttf`），将字体初始化时间压缩至 **< 8ms**。

### 4.3 虚拟视口与按需排版（Virtual Viewport）
每个 `DocBlock` 对应一个排版缓存节点 `LayoutNode`：
```rust
pub struct LayoutNode {
    pub block_index: usize,
    pub y_offset: f32,
    pub height: f32,
    pub buffer: Option<cosmic_text::Buffer>, // 惰性塑形（Lazy Shaping）
}
```
- **惰性塑形机制**：首次打开超长文档时，对首屏以外的块先按字符数估算高度；当用户滚动进入可视窗口 `[scroll_y - 300.0, scroll_y + viewport_h + 300.0]` 时，再执行精确的 `cosmic_text` 文本塑形（Shaping）并动态修正总滚动高度，保证 **10MB 大文件打开即秒开**。

### 4.4 双模渲染管线（GPU + CPU 回退）
1. **主渲染路径（`wgpu` + `glyphon`）**：
   - 使用 `wgpu::Backends::DX12` 创建 `Surface` 绑定至子窗口 `HWND`。
   - **图元渲染器（Primitive Renderer）**：使用单个实例化渲染管线（Instanced Quad Pipeline，复刻 `vplib-renderer` 思路）批量绘制所有圆角矩形背景（代码块底色、行内代码胶囊、引用竖条、表格边框与分割线）。
   - **字形图集渲染器（`glyphon::TextRenderer`）**：将可见区域内的 `cosmic_text::Buffer` 上传至 GPU 纹理图集，单次 DrawCall 完成全屏文字渲染。
2. **零依赖兜底路径（`tiny-skia` + GDI `BitBlt`）**：
   - 若用户处于无显卡驱动的精简版 Windows、远程桌面（RDP）或受限虚拟机导致 `wgpu::Instance::request_adapter` 返回 `None`，自动无缝降级至 CPU 软件光栅化：
   - 使用 `tiny_skia::Pixmap` 绘制背景与圆角装饰框，遍历 `cosmic_text` 的 `SwashCache` 光栅化字形像素混合到 Pixmap，最后通过 Win32 `StretchDIBits` 直接写入窗口 `HDC`。

---

## 5. 非功能性需求与安全红线

### 5.1 性能指标（KPI）
| 指标项 | 目标值 | 测试基准 |
| :--- | :--- | :--- |
| **冷启动到首帧渲染** | ≤ 30 ms | 普通 README.md（约 5KB） |
| **10MB 大文件首屏开启** | ≤ 80 ms | 10MB 纯文本/日志型 Markdown |
| **滚动帧率** | ≥ 60 FPS | 连续鼠标滚轮/滑块快速滚动 |
| **运行时峰值内存** | ≤ 30 MB | 单窗口预览常规文档 |
| **DLL 编译产物体积** | ≤ 6 MB | `cargo build --release`（启用 LTO 与 `strip = true`） |

### 5.2 低完整性沙盒与安全红线（`AGENTS.md` 强制约束）
1. **绝对禁止磁盘写入**：代码库中禁止出现任何对 `std::fs::File::create`、`Write`、`LOCALAPPDATA` 的调用；所有状态、缓存、字形图集均驻留进程内存。
2. **禁止外部进程与网络访问**：严禁启动子进程（除用户显式点击外链调用 `ShellExecuteW`），严禁加载远程图片或执行 Markdown 内嵌的 `<script>` / `<iframe>` 标签（原生解析器直接忽略原始 HTML 脚本标签，天然免疫 XSS）。
3. **Panic 安全边界**：COM 接口边界（`DllGetClassObject`、`DoPreview`、`WndProc`）必须使用 `std::panic::catch_unwind` 包裹，防止任何 Rust Panic 跨 FFI 边界导致宿主 `prevhost.exe` 或 `explorer.exe` 崩溃。

---

## 6. 编译、安装与验收标准

### 6.1 构建与注册流程（保持向后兼容）
- **编译**：`cargo build --release` 生成单一独立文件 `target\release\coni_win_markdown_previewer.dll`。
- **安装/卸载**：继续沿用标准 `regsvr32 coni_win_markdown_previewer.dll` 与 `regsvr32 /u` 注册表机制，CLSID `{8A7E9C41-3F2B-4D19-9E6A-7B2C5D8F1042}` 保持不变，老用户可直接覆盖升级。

### 6.2 最终验收清单（Definition of Done）
- [ ] `Cargo.toml` 中零 `webview2` 相关依赖，系统无 Edge WebView2 Runtime 时仍可正常预览。
- [ ] 任务管理器中预览 `.md` 文件时，仅出现 `prevhost.exe` 进程，**不再生成任何 `msedgewebview2.exe` 子进程**。
- [ ] 支持中文、英文、Emoji 混排，标题、代码块、引用、列表、表格、分割线排版还原度达到 GitHub Markdown 视觉水准。
- [ ] 支持系统深色/浅色主题自动切换、窗口缩放自适应、鼠标滚轮滚动、文本划选复制与外链点击跳转。
- [ ] 连续切换预览 50 个不同 `.md` 文件无内存泄漏、无句柄泄漏、无 `prevhost.exe` 崩溃。
