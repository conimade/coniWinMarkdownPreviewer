# coniWinMarkdownPreviewer

A lightweight, native Windows File Explorer Preview Pane handler (`IPreviewHandler`) for Markdown files (`.md`, `.markdown`), written in **Rust**.

Inspired by [Atrejoe/MarkdownPreview](https://github.com/Atrejoe/MarkdownPreview), rebuilt from scratch in Rust with zero .NET runtime dependencies.

---

## Features

- **Native COM `IPreviewHandler`**: Runs inside Windows `prevhost.exe` preview host with zero external runtime overhead.
- **Fast Markdown Parsing**: Powered by `pulldown-cmark` (tables, task lists, strikethrough, footnotes, heading attributes).
- **Clean GitHub-Style Rendering**: Uses Edge WebView2 (`webview2-com`) with embedded GitHub light/dark adaptive CSS.
- **Low-Integrity Sandbox Safe**: Configured for Windows `prevhost.exe` low-integrity environment using `LocalAppDataLow`.
- **One-Command Registration**: Supports standard `regsvr32` installation and uninstallation.

---

## Prerequisites

- **OS**: Windows 10 / Windows 11 (x64)
- **Runtime**: [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) (pre-installed on Windows 11 and modern Windows 10)
- **For Building from Source Only**: Rust toolchain (`x86_64-pc-windows-msvc`)

---

## Installation (For End Users)

### 1. Download the DLL
Download the latest `coni_win_markdown_previewer.dll` from the [GitHub Releases](https://github.com/conimade/coniWinMarkdownPreviewer/releases) page (or extract it from the release archive).

> **Important:** Move `coni_win_markdown_previewer.dll` to a **permanent folder** on your PC (for example, `C:\Tools\coniWinMarkdownPreviewer\coni_win_markdown_previewer.dll`). Do **not** move or delete the file after registering, or previews will stop working.

### 2. Register the Preview Handler
1. Open the Start Menu, search for **PowerShell** or **Command Prompt (CMD)**, right-click it, and select **Run as administrator**.
2. Run the following command (replace the path with where you saved the DLL):
   ```powershell
   regsvr32 "C:\Tools\coniWinMarkdownPreviewer\coni_win_markdown_previewer.dll"
   ```
   *Alternatively, from a normal PowerShell window in the DLL's folder, you can trigger the UAC prompt directly:*
   ```powershell
   Start-Process regsvr32 -ArgumentList "`"$PWD\coni_win_markdown_previewer.dll`"" -Verb RunAs
   ```
3. Click **OK** when you see the confirmation dialog: `DllRegisterServer in ... succeeded.`

---

## How to Use

1. Open **Windows File Explorer** (`Win + E`).
2. Press **`Alt + P`** (or click **View -> Show -> Preview pane** on the toolbar) to open the right-hand Preview Pane.
3. Click any **`.md`** or **`.markdown`** file once to render and view the formatted Markdown directly inside File Explorer.

---

## Build from Source (For Developers)

1. **Clone the repository:**
   ```powershell
   git clone https://github.com/conimade/coniWinMarkdownPreviewer.git
   cd coniWinMarkdownPreviewer
   ```

2. **Compile the Release DLL:**
   ```powershell
   cargo build --release
   ```
   The compiled binary will be located at `target\release\coni_win_markdown_previewer.dll`.

3. **Register for testing (as Administrator):**
   ```powershell
   regsvr32 target\release\coni_win_markdown_previewer.dll
   ```

4. **Rebuilding after code changes (if DLL is locked by Explorer):**
   If `cargo build --release` fails with `Access is denied (os error 5)`, terminate the preview host process first or rename the locked DLL before rebuilding:
   ```powershell
   Start-Process taskkill -ArgumentList "/f /im prevhost.exe /im msedgewebview2.exe" -Verb RunAs -Wait
   cargo build --release
   ```

---

## Uninstall

### Standard Uninstall (When the DLL Still Exists)
1. Open **PowerShell** or **Command Prompt (CMD)** as **Administrator**.
2. Run `regsvr32 /u` pointing to the exact DLL path you registered:
   ```powershell
   regsvr32 /u "C:\Tools\coniWinMarkdownPreviewer\coni_win_markdown_previewer.dll"
   ```
3. Once the `DllUnregisterServer ... succeeded` dialog appears, you can safely delete the DLL file.

### Manual Registry Cleanup (If the DLL Was Already Deleted)
If you deleted the DLL before running `regsvr32 /u`, run the following in an **Administrator PowerShell** window to remove leftover registry entries:

```powershell
$clsid = "{8A7E9C41-3F2B-4D19-9E6A-7B2C5D8F1042}"
Remove-Item -Path "Registry::HKEY_CLASSES_ROOT\CLSID\$clsid" -Recurse -Force -ErrorAction SilentlyContinue
Remove-ItemProperty -Path "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\PreviewHandlers" -Name $clsid -ErrorAction SilentlyContinue
Remove-Item -Path "Registry::HKEY_CLASSES_ROOT\.md\ShellEx\{8895b1c6-b41f-4c1c-a562-0d564250836f}" -Recurse -Force -ErrorAction SilentlyContinue
Remove-Item -Path "Registry::HKEY_CLASSES_ROOT\.markdown\ShellEx\{8895b1c6-b41f-4c1c-a562-0d564250836f}" -Recurse -Force -ErrorAction SilentlyContinue
```

*(Optional)* To remove cached WebView2 user data, delete `%LOCALAPPDATA%Low\coniWinMarkdownPreviewer`.

---

## Troubleshooting

- **`DllRegisterServer failed with error code 0x80004005` or `0x80070005`**
  - **Cause:** The terminal was not running with Administrator privileges.
  - **Fix:** Re-open PowerShell or CMD using **Run as administrator** and run `regsvr32` again.
- **Preview pane shows "No preview available"**
  - Ensure **Microsoft Edge WebView2 Runtime** is installed on your machine.
  - Check if another preview handler (such as Microsoft PowerToys) has overridden `.md` associations; re-running `regsvr32` will re-bind `.md` to `coniWinMarkdownPreviewer`.
  - Make sure the DLL is stored in a standard local path (e.g., `C:\Tools\`) rather than a restricted or temporary folder.
- **Cannot delete or overwrite `coni_win_markdown_previewer.dll` ("File in use")**
  - Open **Task Manager** and end **`prevhost.exe`**, or run `Start-Process taskkill -ArgumentList "/f /im prevhost.exe" -Verb RunAs -Wait` in PowerShell.

---

## License

MIT License
