# TASKS.md — coniWinMarkdownPreviewer 自研原生渲染引擎重构清单

> **执行规则**：每次仅领取 **1 个未完成的 `[ ]` 任务**，完成编码与 `cargo check && cargo test` 验证后将其更新为 `[x]`。严禁重新引入 WebView2 或任何外部浏览器内核。

---

## 阶段一：依赖清理与语义块解析器（Markdown AST）

- [ ] **T01：清理 WebView2 依赖并配置纯 Rust 排版渲染栈**
  - **目标**：修改 `Cargo.toml`，移除 `webview2-com` 及相关临时目录依赖；引入 `cosmic-text`、`wgpu`、`glyphon`、`tiny-skia`（以及 `windows` crate 的 `Win32_Graphics_Gdi`、`Win32_UI_WindowsAndMessaging` 特性）。
  - **验收**：`cargo check` 通过，无任何 WebView2 残留引用。

- [ ] **T02：设计自研排版语义块模型 (`src/markdown/parser.rs`)**
  - **目标**：参考 `conilibrary` (`vplib-reader`) 的语义清洗设计，定义 `DocBlock` 枚举（`Heading(u8)`、`Paragraph`、`CodeBlock { lang, code }`、`BlockQuote`、`ListItem { ordered, index, depth }`、`Table`、`ThematicBreak`）与富文本片段 `TextSpan`（文本内容、粗体、斜体、删除线、行内代码、链接 URL）。
  - **验收**：编写单元测试，验证复杂 Markdown（嵌套列表、代码块、表格、行内样式）能无损转换为 `Vec<DocBlock>`。

---

## 阶段二：基于 `cosmic-text` 的流式排版引擎

- [ ] **T03：实现 GitHub 风格主题与系统深浅色自适应 (`src/layout/theme.rs`)**
  - **目标**：定义亮色（Light）与暗色（Dark）两套配色方案（背景色、正文色、引用块左边框色、代码块底色、分割线色）及字号阶梯（H1–H6、正文 15px、等宽代码字体）；通过读取 Windows 注册表 `AppsUseLightTheme` 自动切换主题。
  - **验收**：单元测试验证主题切换及颜色 Token 映射正确。

- [ ] **T04：构建 `cosmic-text` 字体系统与段落布局器 (`src/layout/engine.rs`)**
  - **目标**：初始化 `cosmic_text::FontSystem`（按需加载系统字体 `Segoe UI`、`Microsoft YaHei`、`Cascadia Code` / `Consolas`，禁止全盘扫描耗时）；根据预览窗口宽度 `viewport_width` 计算每个 `DocBlock` 的内部换行（`cosmic_text::Buffer`）、内边距（Padding）以及在文档中的绝对 `y_offset` 与 `height`。
  - **验收**：给定不同视口宽度（如 `400px` 与 `1000px`），能快速计算出准确的 `total_content_height` 且中英文混排不截断。

- [ ] **T05：实现表格（Table）与代码块（CodeBlock）专用排版布局**
  - **目标**：为 `DocBlock::Table` 实现按列宽比例分配的多单元格 `cosmic-text` 网格布局；为 `DocBlock::CodeBlock` 实现等宽字体排版与横向溢出裁剪/换行策略。
  - **验收**：包含多列表格与长代码行的 Markdown 文档布局计算无越界或重叠。

---

## 阶段三：原生 Win32 预览子窗口与交互

- [ ] **T06：重构 `IPreviewHandler` 窗口宿主 (`src/preview_handler.rs` & `src/render/window.rs`)**
  - **目标**：在 `SetWindow` 与 `DoPreview` 中使用 `CreateWindowExW` 创建无边框原生 Win32 子窗口（`WS_CHILD | WS_VISIBLE | WS_VSCROLL`），彻底替换原有的 WebView2 控制器创建逻辑。
  - **验收**：在 Windows 资源管理器中按 `Alt + P` 选中 `.md` 文件，能稳定创建原生子窗口并进入消息循环，不触发 `prevhost.exe` 崩溃。

- [ ] **T07：实现虚拟视口滚动（MouseWheel + 滚动条）与防抖重排 (`WM_SIZE`)**
  - **目标**：维护 `scroll_y` 状态，响应 `WM_MOUSEWHEEL`（支持平滑增量与高精触控板滚动）和 `WM_VSCROLL` 拖拽；响应 `WM_SIZE` 时触发 `LayoutEngine` 重新计算行宽并钳制 `scroll_y` 范围。
  - **验收**：长文档可流畅上下滚动，拖动资源管理器预览窗格边框调整宽度时排版实时自适应。

---

## 阶段四：GPU (`wgpu` + `glyphon`) 与 CPU 双模渲染管线

- [ ] **T08：实现背景装饰图元与字形图集渲染管线 (`src/render/wgpu_backend.rs`)**
  - **目标**：参照 `vplib-reader` 的渲染架构，基于 `wgpu`（DX12 后端，失败时自动降级为软件适配器 WARP）构建 2D 矩形管线（绘制代码块背景、引用块左侧竖条、表格边框、分割线）与 `glyphon::TextRenderer` 字形图集管线；仅提交当前视口 `[scroll_y, scroll_y + viewport_height]` 内的可见 `DocBlock`。
  - **验收**：大文件（10,000+ 行 Markdown）滚动渲染帧率稳定 60fps，内存占用 < 30MB。

- [ ] **T09：实现 `tiny-skia` + GDI 零依赖 CPU 兜底渲染器 (`src/render/cpu_backend.rs`)**
  - **目标**：当某些精简版 Windows 或虚拟机环境导致 `wgpu` 初始化失败时，自动回退至 `tiny-skia` 离屏光栅化 `cosmic-text` 字形，并通过 Win32 `StretchDIBits` / `BitBlt` 直接绘制到 `HDC`。
  - **验收**：强制禁用 GPU 适配器测试时，预览窗格仍能正常显示清晰的 Markdown 排版。

---

## 阶段五：阅读体验增强与发布验证

- [ ] **T10：支持基础文本选中、复制 (`Ctrl+C`) 与超链接点击**
  - **目标**：响应 `WM_LBUTTONDOWN` / `WM_MOUSEMOVE` / `WM_LBUTTONUP` 映射 `cosmic-text` 字符光标索引，绘制半透明选区高亮并支持 `Ctrl+C` 写入剪贴板；点击 `TextSpan` 链接时调用 `ShellExecuteW` 在默认浏览器打开。
  - **验收**：可在预览窗格内框选文字复制，点击外链可正常跳转。

- [ ] **T11：低完整性沙盒（Low-Integrity）与大文件流式保护测试**
  - **目标**：验证在 `prevhost.exe` 沙盒下零磁盘写入运行；对超过 `5MB` 的超大 Markdown 文件增加首屏前 200KB 优先排版、其余后台异步增量追加的保护机制，防止大文件卡死资源管理器。
  - **验收**：预览 10MB 日志/Markdown 文件瞬开不卡顿，无 `0x80000003` 异常。

- [ ] **T12：更新构建脚本与 `README.md` 文档**
  - **目标**：移除 `README.md` 中关于 `LocalAppDataLow` 缓存清理与 `msedgewebview2.exe` 进程占用的说明，更新为纯 Rust 原生自研引擎架构介绍。
  - **验收**：`cargo build --release` 生成单一独立 DLL（零外部运行时依赖），文档与代码完全一致。
