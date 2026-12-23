#![windows_subsystem = "windows"]

mod markdown;

use rfd::{FileDialog, MessageDialog, MessageLevel};
use serde_json::json;
use std::{
    env,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::{Window, WindowBuilder},
};
use wry::{DragDropEvent, NewWindowResponse, WebContext, WebView, WebViewBuilder};

enum Action {
    Message(String),
    Drop(PathBuf),
}

fn show_error(message: &str) {
    MessageDialog::new()
        .set_title("MD Opener")
        .set_level(MessageLevel::Error)
        .set_description(message)
        .show();
}

fn read_document(path: &Path) -> Result<String, String> {
    if !markdown::is_markdown(path) {
        return Err("Choose a Markdown file (.md, .markdown, .mdown or .mkd).".into());
    }
    let mut bytes = Vec::new();
    const LIMIT: u64 = 8 * 1024 * 1024;
    File::open(path)
        .and_then(|file| file.take(LIMIT + 1).read_to_end(&mut bytes))
        .map_err(|e| format!("Could not read {}\n{e}", path.display()))?;
    if bytes.len() as u64 > LIMIT {
        return Err("This file exceeds the 8 MiB reading limit.".into());
    }
    String::from_utf8(bytes).map_err(|_| "Save this Markdown file as UTF-8 and try again.".into())
}

fn display(
    window: &Window,
    view: &WebView,
    path: &Path,
    keep_position: bool,
    anchor: &str,
) -> Result<(), String> {
    let source = read_document(path)?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let doc = json!({
        "name": name,
        "html": markdown::render(&source, path),
        "keep": keep_position,
        "anchor": anchor,
    });
    view.evaluate_script(&format!("showDocument({doc})"))
        .map_err(|e| e.to_string())?;
    window.set_title(&format!("{name} — MD Opener"));
    Ok(())
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let events = EventLoopBuilder::<Action>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_title("MD Opener")
        .with_inner_size(LogicalSize::new(980, 760))
        .with_min_inner_size(LogicalSize::new(420, 320))
        .build(&events)?;
    let messages = events.create_proxy();
    let drops = events.create_proxy();
    let data_dir =
        env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("MD Opener").join("WebView"));
    let mut context = WebContext::new(data_dir);
    // WebView2 loads the built-in HTML with NavigateToString. Block any
    // subsequent top-level navigation, including from the context menu.
    let first_load = std::cell::Cell::new(true);
    let view = WebViewBuilder::new_with_web_context(&mut context)
        .with_html(include_str!("reader.html"))
        .with_navigation_handler(move |_| first_load.replace(false))
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_ipc_handler(move |req| {
            let _ = messages.send_event(Action::Message(req.into_body()));
        })
        .with_drag_drop_handler(move |event| {
            if let DragDropEvent::Drop { paths, .. } = event
                && let Some(path) = paths.into_iter().next()
            {
                let _ = drops.send_event(Action::Drop(path));
            }
            true
        })
        .build(&window)?;

    let mut initial = env::args_os().nth(1).map(PathBuf::from);
    let mut current: Option<PathBuf> = None;
    let mut history = Vec::new();
    events.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        let action = match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                *flow = ControlFlow::Exit;
                return;
            }
            Event::UserEvent(action) => action,
            _ => return,
        };
        let mut keep_position = false;
        let mut back = false;
        let mut anchor = String::new();
        let path = match action {
            Action::Drop(path) => Some(path),
            Action::Message(message) => match message.as_str() {
                "ready" => initial.take().or_else(|| current.clone()),
                "open" => FileDialog::new()
                    .set_parent(&window)
                    .add_filter("Markdown", &["md", "markdown", "mdown", "mkd"])
                    .pick_file(),
                "reload" => {
                    keep_position = true;
                    current.clone()
                }
                "back" => {
                    back = true;
                    history.last().cloned()
                }
                _ => {
                    let Some(link) = message.strip_prefix("link:") else {
                        return;
                    };
                    if let Some(url) = markdown::web_link(link) {
                        if let Err(e) = open::that(url.as_str()) {
                            show_error(&e.to_string());
                        }
                        return;
                    }
                    if let Some((_, fragment)) = link.split_once('#') {
                        anchor = fragment.to_owned();
                    }
                    current
                        .as_ref()
                        .and_then(|path| markdown::sibling(path, link))
                }
            },
        };
        if let Some(path) = path {
            match display(&window, &view, &path, keep_position, &anchor) {
                Ok(()) => {
                    if back {
                        history.pop();
                    } else if let Some(previous) = current.take().filter(|p| *p != path) {
                        history.push(previous);
                    }
                    current = Some(path);
                    let _ = view.evaluate_script(&format!("setBack({})", !history.is_empty()));
                }
                Err(message) => show_error(&message),
            }
        }
    });
}

fn main() {
    if let Err(e) = run() {
        show_error(&format!("Could not start MD Opener.\n{e}"));
    }
}
