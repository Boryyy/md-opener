# MD Opener

A small, read-only Markdown viewer for Windows, written in Rust. Open a file from Explorer or drop it onto the window. Use the outline to jump between headings.

## Get started

1. Download **md-opener-windows-x64.zip** from the [latest release](https://github.com/Boryyy/md-opener/releases/latest).
2. Extract the ZIP into a folder you want to keep. Leave `WebView2Loader.dll` beside `md-opener.exe`.
3. Run `md-opener.exe` and choose a file.

To open Markdown files by double-clicking, right-click a **.md** file in Explorer, select **Open with → Choose another app**, browse to the extracted executable and select **Always**.

The Windows x64 build requires the [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). No Rust installation is needed to run it.

## Reading

| Control | Action |
| --- | --- |
| Ctrl+O | Choose another file |
| F5 or Ctrl+R | Reload from disk and keep your scroll position |
| Alt+Left | Return to the previous document |
| Outline button | Show or hide the heading list when there are multiple headings |
| Half-circle button | Switch between light and dark themes |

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
