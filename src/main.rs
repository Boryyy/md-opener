#![windows_subsystem = "windows"]

mod document;
mod markdown;

use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
use serde_json::json;
use std::{
    env,
    path::{Path, PathBuf},
};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    platform::windows::{IconExtWindows, WindowBuilderExtWindows},
    window::{Icon, Theme, Window, WindowBuilder},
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

fn confirm_discard(window: &Window) -> bool {
    MessageDialog::new()
        .set_parent(window)
        .set_title("Unsaved changes")
        .set_level(MessageLevel::Warning)
        .set_description("Discard your unsaved changes? Choose Cancel to keep editing.")
        .set_buttons(MessageButtons::OkCancel)
        .show()
        == MessageDialogResult::Ok
}

struct Page {
    source: String,
    html: String,
}

impl Page {
    fn load(path: &Path) -> Result<Self, String> {
        let source = document::read(path)?;
        let html = markdown::render(&source, path);
        Ok(Self { source, html })
    }
}

fn display(
    window: &Window,
    view: &WebView,
    path: &Path,
    page: Page,
    keep_position: bool,
    anchor: &str,
    id: u64,
) -> Result<String, String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let doc = serde_json::to_string(&(id, &name, page.html, keep_position, anchor))
        .map_err(|e| e.to_string())?;
    view.evaluate_script(&format!("openDocument(...{doc})"))
        .map_err(|e| e.to_string())?;
    window.set_title(&format!("{name} — MD Opener"));
    Ok(page.source)
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    // Parse the first document while Windows starts the renderer.
    let mut initial = env::args_os().nth(1).map(PathBuf::from);
    let mut first_page = initial
        .clone()
        .map(|path| std::thread::spawn(move || Page::load(&path)));
    let events = EventLoopBuilder::<Action>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_visible(false)
        .with_title("MD Opener")
        .with_window_icon(Icon::from_resource(1, Some((32, 32).into())).ok())
        .with_taskbar_icon(Icon::from_resource(1, Some((64, 64).into())).ok())
        .with_inner_size(LogicalSize::new(980, 760))
        .with_min_inner_size(LogicalSize::new(420, 320))
        .build(&events)?;
    let dark = window.theme() == Theme::Dark;
    let paper = if dark {
        (25, 27, 30, 255)
    } else {
        (255, 254, 250, 255)
    };
    window.set_background_color(Some(paper));
    let messages = events.create_proxy();
    let drops = events.create_proxy();
    let data_dir =
        env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("MD Opener").join("WebView"));
    let mut context = WebContext::new(data_dir);
    // WebView2 loads the built-in HTML with NavigateToString. Block any
    // subsequent top-level navigation, including from the context menu.
    let first_load = std::cell::Cell::new(true);
    let view = WebViewBuilder::new_with_web_context(&mut context)
        .with_background_color(paper)
        .with_html(
            include_str!("reader.html")
                .replace("{{theme}}", if dark { "dark" } else { "light" })
                .replace("<!-- LOGO -->", include_str!("../assets/markdown.svg")),
        )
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

    let mut current: Option<PathBuf> = None;
    let mut original = String::new();
    let mut dirty = false;
    let mut id = 0_u64;
    let mut history = Vec::new();
    events.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        let action = match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if !dirty || confirm_discard(&window) {
                    *flow = ControlFlow::Exit;
                }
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
                "ready" => {
                    if initial.is_none() {
                        window.set_visible(true);
                    }
                    initial.take()
                }
                "present" => {
                    window.set_visible(true);
                    return;
                }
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
                _ if message.starts_with('[') => {
                    // A queued event from a previous file must never modify the current one.
                    let Ok((file_id, command, text)) =
                        serde_json::from_str::<(u64, String, String)>(&message)
                    else {
                        return;
                    };
                    let Some(path) = current.as_ref().filter(|_| file_id == id) else {
                        return;
                    };
                    match command.as_str() {
                        "edit" => {
                            let source = original.strip_prefix('\u{feff}').unwrap_or(&original);
                            let _ =
                                view.evaluate_script(&format!("beginEdit({id},{})", json!(source)));
                        }
                        "dirty" => dirty = text == "yes",
                        "preview" => {
                            let html = markdown::render(&text, path);
                            let _ = view.evaluate_script(&format!("preview({id},{})", json!(html)));
                        }
                        "save" => match document::save(path, &original, &text) {
                            Ok(saved) => {
                                original = saved;
                                dirty = false;
                                let _ = view.evaluate_script(&format!("finishSave({id},true)"));
                            }
                            Err(error) => {
                                let _ = view.evaluate_script(&format!("finishSave({id},false)"));
                                show_error(&error);
                            }
                        },
                        _ => {}
                    }
                    return;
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
        if let Some(path) = path
            && (!dirty || confirm_discard(&window))
        {
            let page = match first_page.take() {
                Some(job) => job
                    .join()
                    .unwrap_or_else(|_| Err("Could not load this file.".into())),
                None => Page::load(&path),
            };
            match page.and_then(|page| {
                display(&window, &view, &path, page, keep_position, &anchor, id + 1)
            }) {
                Ok(source) => {
                    id += 1;
                    dirty = false;
                    original = source;
                    if back {
                        history.pop();
                    } else if let Some(previous) = current.take().filter(|p| *p != path) {
                        history.push(previous);
                    }
                    current = Some(path);
                    let _ = view.evaluate_script(&format!("setBack({})", !history.is_empty()));
                }
                Err(message) => {
                    window.set_visible(true);
                    show_error(&message);
                }
            }
        }
    });
}

fn main() {
    if let Err(e) = run() {
        show_error(&format!("Could not start MD Opener.\n{e}"));
    }
}
