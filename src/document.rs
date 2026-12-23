use crate::markdown;
use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
};

const LIMIT: u64 = 8 * 1024 * 1024;
const TOO_BIG: &str = "This file exceeds the 8 MiB limit.";

pub fn read(path: &Path) -> Result<String, String> {
    if !markdown::is_markdown(path) {
        return Err("Choose a Markdown file (.md, .markdown, .mdown or .mkd).".into());
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(LIMIT + 1).read_to_end(&mut bytes))
        .map_err(|e| format!("Could not read {}\n{e}", path.display()))?;
    if bytes.len() as u64 > LIMIT {
        return Err(TOO_BIG.into());
    }
    String::from_utf8(bytes).map_err(|_| "Save this Markdown file as UTF-8 and try again.".into())
}

// Textarea values use LF. Restore the file's original BOM and newline convention.
pub fn save(path: &Path, original: &str, edited: &str) -> Result<String, String> {
    let mut text = edited.replace("\r\n", "\n");
    if original.contains("\r\n") {
        text = text.replace('\n', "\r\n");
    }
    if original.starts_with('\u{feff}') {
        text.insert(0, '\u{feff}');
    }
    if text.len() as u64 > LIMIT {
        return Err(TOO_BIG.into());
    }
    let target = path.canonicalize().map_err(|e| e.to_string())?;
    let folder = target.parent().ok_or("Missing document folder")?;
    let mut temporary = tempfile::NamedTempFile::new_in(folder).map_err(|e| e.to_string())?;
    temporary
        .write_all(text.as_bytes())
        .and_then(|_| temporary.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    if read(&target)? != original {
        return Err("This file changed on disk. Your edits are still here. Copy them before reloading to avoid losing them.".into());
    }
    temporary
        .persist(&target)
        .map_err(|e| format!("Could not save {}\n{e}", path.display()))?;
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn preserves_encoding_and_line_endings() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("notes.md");
        for (original, expected) in [
            ("\u{feff}one\r\n", "\u{feff}two\r\n三"),
            ("one\n", "two\n三"),
        ] {
            fs::write(&file, original).unwrap();
            save(&file, original, "two\n三").unwrap();
            assert_eq!(read(&file).unwrap(), expected);
        }
    }

    #[test]
    fn keeps_external_changes() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("notes.md");
        fs::write(&file, "another edit").unwrap();
        assert!(save(&file, "old", "local edit").is_err());
        assert_eq!(read(&file).unwrap(), "another edit");
    }
}
