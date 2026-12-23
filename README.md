# MD Opener

A small Markdown reader and editor for Windows, written in Rust. Files always open in reading mode. Select **Edit** to change the Markdown source, then **Preview** to see how it looks. Only **Save** or **Ctrl+S** writes your changes to disk.

The window uses your Windows light or dark theme at startup. The app renders the first file while WebView2 starts and loads the editor only when you select **Edit**.

## Get started

1. Download **md-opener-windows-x64.zip** from the [latest release](https://github.com/Boryyy/md-opener/releases/latest).
2. Extract the ZIP into a folder you want to keep. Leave `WebView2Loader.dll` beside `md-opener.exe`.
3. Run `md-opener.exe` and choose a file, or drop a file onto the window.

For a per-user installation, run `.\Install.ps1` in PowerShell from the extracted folder. This copies the app into `%LOCALAPPDATA%\Programs\MD Opener`, adds a Start menu shortcut and registers it with Windows. To make it the default, go to **Settings → Apps → Default apps → MD Opener** and choose it for **.md**.

The Windows x64 build requires the [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). No Rust installation is needed to run it.

## Controls

| Control | Action |
| --- | --- |
| Ctrl+O | Choose another file |
| Ctrl+E | Switch between editing and preview |
| Ctrl+S | Save changes to the open file |
| Ctrl++ or Ctrl+- | Zoom in or out from 50% to 250% |
| Ctrl+mouse wheel | Zoom the document or editor |
| Ctrl+0 | Reset zoom to 100% |
| F5 or Ctrl+R | Reload from disk and keep your scroll position |
| Alt+Left | Return to the previous document |
| Outline button | Show or hide the heading list when there are multiple headings |

The app asks before discarding unsaved edits. If another program changes the file, saving stops so you can copy your edits elsewhere before reloading.

You can also pass a path on the command line.

```powershell
.\md-opener.exe "C:\Notes\Project plan.md"
```

MD Opener reads UTF-8 files up to 8 MiB with the extensions `.md`, `.markdown`, `.mdown` and `.mkd`. It supports tables, code blocks, footnotes, task lists and strikethrough.

Raw HTML appears as text. Remote images are blocked. Relative links to Markdown files and PNG, JPEG, GIF and WebP images work within the document folder and its subfolders. Images have a combined 16 MiB limit per document. HTTP and HTTPS links open in your default browser when clicked.

## Build from source

On Windows, use stable Rust with the MSVC toolchain, Visual Studio C++ Build Tools, the Windows SDK and WebView2.

```powershell
cargo test --locked
cargo build --release --locked
.\target\release\md-opener.exe .\README.md
```

The MSVC build links the WebView2 loader statically. If you build with the GNU toolchain, copy the matching `WebView2Loader.dll` from the `webview2-com-sys` build output beside the executable.
