use base64::{Engine, engine::general_purpose::STANDARD};
use percent_encoding::percent_decode_str;
use pulldown_cmark::{Event, Options, Parser, Tag, html};
use std::{
    fs,
    io::Read,
    path::{Component, Path, PathBuf},
};
use url::Url;

pub fn is_markdown(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| {
            ["md", "markdown", "mdown", "mkd"]
                .iter()
                .any(|x| ext.eq_ignore_ascii_case(x))
        })
}

pub fn web_link(link: &str) -> Option<Url> {
    Url::parse(link)
        .ok()
        .filter(|url| matches!(url.scheme(), "https" | "http") && url.has_host())
}

// Resolve only relative paths inside the document's directory, including after
// following symlinks. Reject drive prefixes, network paths and alternate streams.
pub fn sibling(document: &Path, link: &str) -> Option<PathBuf> {
    let raw = link.split(['#', '?']).next()?;
    let name = percent_decode_str(raw).decode_utf8().ok()?;
    let relative = Path::new(name.as_ref());
    if name.is_empty()
        || name.contains(':')
        || !relative
            .components()
            .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
    {
        return None;
    }
    let root = std::path::absolute(document)
        .ok()?
        .parent()?
        .canonicalize()
        .ok()?;
    let file = root.join(relative).canonicalize().ok()?;
    (file.starts_with(root) && file.is_file()).then_some(file)
}

fn image_data(document: &Path, link: &str, remaining: &mut usize) -> Option<String> {
    let path = sibling(document, link)?;
    let mime = match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "png" => "png",
        "jpg" | "jpeg" => "jpeg",
        "gif" => "gif",
        "webp" => "webp",
        _ => return None,
    };
    let file = fs::File::open(path).ok()?;
    if file.metadata().ok()?.len() > *remaining as u64 {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(*remaining as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    *remaining = remaining.checked_sub(bytes.len())?;
    Some(format!(
        "data:image/{mime};base64,{}",
        STANDARD.encode(bytes)
    ))
}

pub fn render(source: &str, document: &Path) -> String {
    let mut budget = 16 * 1024 * 1024;
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES;
    let events =
        Parser::new_ext(source.trim_start_matches('\u{feff}'), options).map(|mut event| {
            match &mut event {
                Event::Html(text) | Event::InlineHtml(text) => return Event::Text(text.clone()),
                Event::Start(Tag::Image { dest_url, .. }) => {
                    *dest_url = image_data(document, dest_url, &mut budget)
                        .unwrap_or_default()
                        .into();
                }
                Event::Start(Tag::Link { dest_url, .. })
                    if !(dest_url.starts_with('#')
                        || web_link(dest_url).is_some()
                        || sibling(document, dest_url).is_some_and(|p| is_markdown(&p))) =>
                {
                    *dest_url = "".into();
                }
                _ => {}
            }
            event
        });
    let mut result = String::new();
    html::push_html(&mut result, events);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn renders_common_markdown() {
        let html = render(
            "\u{feff}# Title\n\n- [x] **done**\n\n|A|B|\n|-|-|\n|1|2|\n\n~~~rust\nx < 2\n~~~",
            Path::new("a.md"),
        );
        for part in [
            "<h1>Title</h1>",
            "<strong>done</strong>",
            "checkbox",
            "<table>",
            "x &lt; 2",
        ] {
            assert!(html.contains(part), "{html}");
        }
    }

    #[test]
    fn untrusted_content_stays_inert() {
        let html = render(
            "<script>alert(1)</script>\n\n[bad](javascript:alert) ![x](https://invalid.test/p.png) [ok](https://example.org)",
            Path::new("a.md"),
        );
        assert!(
            !html.contains("<script")
                && !html.contains("javascript:")
                && !html.contains("invalid.test")
        );
        assert!(html.contains("https://example.org"));
        assert!(web_link("file:///C:/test.txt").is_none());
    }

    #[test]
    fn local_images_and_links_are_scoped() {
        let root = std::env::temp_dir().join(format!("md-opener-test-{}", std::process::id()));
        fs::create_dir_all(root.join("docs")).unwrap();
        let path = root.join("docs/test.md");
        fs::write(root.join("docs/a b.png"), b"test").unwrap();
        fs::write(root.join("docs/next.MD"), b"# Hello").unwrap();
        fs::write(root.join("outside.png"), b"private").unwrap();
        let html = render(
            "![img](a%20b.png) [more](next.MD) ![bad](%2e%2e/outside.png)",
            &path,
        );
        assert!(html.contains("data:image/png;base64,dGVzdA=="));
        assert!(html.contains("href=\"next.MD\""));
        assert_eq!(html.matches("base64,").count(), 1);
        assert!(sibling(&path, "//example.org/file.md").is_none());
        fs::remove_dir_all(root).unwrap();
    }
}
