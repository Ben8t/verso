use crate::document::Draft;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SourceFile {
    pub path: PathBuf,
    fingerprint: String,
    layout: FileLayout,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct FileLayout {
    markdown_title: bool,
    heading_separator: String,
    crlf: bool,
    bom: bool,
}

fn fingerprint(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn markdown(path: &Path) -> bool {
    path.extension().and_then(|s| s.to_str()).is_some_and(|s| {
        ["md", "markdown", "mdown", "mkd"]
            .iter()
            .any(|ext| s.eq_ignore_ascii_case(ext))
    })
}
fn canonical_target(path: &Path) -> Result<PathBuf, String> {
    if path.exists() {
        return fs::canonicalize(path).map_err(|e| e.to_string());
    }
    let parent = path.parent().ok_or("Choose a folder for the file")?;
    Ok(fs::canonicalize(parent)
        .map_err(|e| e.to_string())?
        .join(path.file_name().ok_or("Choose a file name")?))
}

impl SourceFile {
    pub fn is_markdown(&self) -> bool {
        markdown(&self.path)
    }
    fn contents(&self, draft: &Draft) -> String {
        let text = draft.text.replace("\r\n", "\n");
        let mut contents = if self.layout.markdown_title {
            let separator = if self.layout.heading_separator.is_empty() && !text.is_empty() {
                "\n\n"
            } else {
                &self.layout.heading_separator
            };
            format!("# {}{separator}{text}", draft.title)
        } else {
            text
        };
        if self.layout.crlf {
            contents = contents.replace('\n', "\r\n");
        }
        if self.layout.bom {
            contents.insert(0, '\u{feff}');
        }
        contents
    }
    pub fn is_dirty(&self, draft: &Draft) -> bool {
        fingerprint(self.contents(draft).as_bytes()) != self.fingerprint
    }
    pub fn name(&self) -> String {
        self.path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }
}

pub fn open(path: &Path) -> Result<Draft, String> {
    let path = fs::canonicalize(path).map_err(|e| e.to_string())?;
    let metadata = fs::metadata(&path).map_err(|e| e.to_string())?;
    if !metadata.is_file() || metadata.len() > 2_000_000 {
        return Err("Choose a text file smaller than 2 MB".into());
    }
    let raw = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    if raw.len() > 2_000_000 {
        return Err("Choose a text file smaller than 2 MB".into());
    }
    let mut draft = Draft::new(
        path.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Untitled"),
    );
    let normalized = raw.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let mut layout = FileLayout {
        markdown_title: false,
        heading_separator: String::new(),
        crlf: raw.contains("\r\n"),
        bom: raw.starts_with('\u{feff}'),
    };
    if let Some(heading) = normalized.strip_prefix("# ").filter(|_| markdown(&path)) {
        layout.markdown_title = true;
        if let Some((title, rest)) = heading.split_once('\n') {
            draft.title = title.into();
            let body = rest.trim_start_matches('\n');
            layout.heading_separator = format!("\n{}", &rest[..rest.len() - body.len()]);
            draft.text = body.into();
        } else {
            draft.title = heading.into();
        }
    } else {
        draft.text = normalized;
    }
    draft.source_file = Some(SourceFile {
        path,
        fingerprint: fingerprint(raw.as_bytes()),
        layout,
    });
    Ok(draft)
}

fn write_atomic(path: &Path, contents: &[u8], expected: Option<&str>) -> Result<(), String> {
    let permissions = if path.exists() {
        let metadata = fs::metadata(path).map_err(|e| e.to_string())?;
        if metadata.permissions().readonly() {
            return Err("The file is read-only. Use Save As to choose another location.".into());
        }
        Some(metadata.permissions())
    } else {
        None
    };
    let temporary = path.with_file_name(format!(".verso-{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|e| e.to_string())?;
        file.write_all(contents)
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
        if let Some(permissions) = permissions {
            fs::set_permissions(&temporary, permissions).map_err(|e| e.to_string())?;
        }
        if let Some(expected) = expected {
            let existing = fs::read(path).map_err(|_| {
                "The original file was moved or removed. Use Save As to choose a location."
                    .to_string()
            })?;
            if fingerprint(&existing) != expected {
                return Err(
                    "The file changed outside Verso. Use Save As to keep both versions.".into(),
                );
            }
        }
        fs::rename(&temporary, path).map_err(|e| e.to_string())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}

pub fn save(draft: &Draft) -> Result<SourceFile, String> {
    let mut source = draft
        .source_file
        .clone()
        .ok_or("Choose Save As to select a location")?;
    let contents = source.contents(draft);
    write_atomic(&source.path, contents.as_bytes(), Some(&source.fingerprint))?;
    source.fingerprint = fingerprint(contents.as_bytes());
    Ok(source)
}

pub fn save_as(draft: &Draft, path: &Path) -> Result<SourceFile, String> {
    let path = canonical_target(path)?;
    let layout = if let Some(source) = &draft.source_file {
        if markdown(&path) == markdown(&source.path) {
            source.layout.clone()
        } else {
            FileLayout {
                markdown_title: markdown(&path),
                heading_separator: "\n\n".into(),
                crlf: false,
                bom: false,
            }
        }
    } else {
        FileLayout {
            markdown_title: markdown(&path),
            heading_separator: "\n\n".into(),
            crlf: false,
            bom: false,
        }
    };
    let mut source = SourceFile {
        path,
        fingerprint: String::new(),
        layout,
    };
    let contents = source.contents(draft);
    write_atomic(&source.path, contents.as_bytes(), None)?;
    source.fingerprint = fingerprint(contents.as_bytes());
    Ok(source)
}

pub fn export_markdown(draft: &Draft, path: &Path) -> Result<(), String> {
    write_atomic(
        &canonical_target(path)?,
        format!("# {}\n\n{}\n", draft.title, draft.text).as_bytes(),
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Folder(PathBuf);
    impl Folder {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!("verso-files-{}", uuid::Uuid::new_v4()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn markdown_saves_in_place_preserving_heading_bom_and_line_endings() {
        let dir = Folder::new();
        let path = dir.0.join("A draft.md");
        let contents = "\u{feff}# A title\r\n\r\n\r\nCafé 🪴.\r\n";
        fs::write(&path, contents).unwrap();
        let mut draft = open(&path).unwrap();
        assert_eq!(draft.title, "A title");
        assert_eq!(draft.text, "Café 🪴.\n");
        assert!(!draft.source_file.as_ref().unwrap().is_dirty(&draft));
        draft.source_file = Some(save(&draft).unwrap());
        assert_eq!(fs::read_to_string(&path).unwrap(), contents);
        draft.text = "A quieter café.\n".into();
        assert!(draft.source_file.as_ref().unwrap().is_dirty(&draft));
        draft.source_file = Some(save(&draft).unwrap());
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "\u{feff}# A title\r\n\r\n\r\nA quieter café.\r\n"
        );
        assert!(!draft.source_file.as_ref().unwrap().is_dirty(&draft));
        let restored: Draft = serde_json::from_slice(&serde_json::to_vec(&draft).unwrap()).unwrap();
        assert_eq!(
            restored.source_file.unwrap().path,
            fs::canonicalize(path).unwrap()
        );
    }
    #[test]
    fn plain_text_and_markdown_without_a_heading_do_not_gain_one() {
        let dir = Folder::new();
        for name in ["plain.txt", "without-heading.md"] {
            let path = dir.0.join(name);
            fs::write(&path, "A thought.\n").unwrap();
            let mut draft = open(&path).unwrap();
            draft.title = "A renamed label".into();
            draft.text = "A better thought.\n".into();
            save(&draft).unwrap();
            assert_eq!(fs::read_to_string(path).unwrap(), "A better thought.\n");
        }
    }
    #[test]
    fn external_changes_are_preserved_and_save_as_keeps_both_versions() {
        let dir = Folder::new();
        let path = dir.0.join("original.md");
        fs::write(&path, "# Title\n\nOriginal.").unwrap();
        let mut draft = open(&path).unwrap();
        draft.text = "My edits.".into();
        fs::write(&path, "An external edit.").unwrap();
        assert!(save(&draft).unwrap_err().contains("changed outside"));
        assert_eq!(fs::read_to_string(&path).unwrap(), "An external edit.");
        let copy = dir.0.join("copy.md");
        draft.source_file = Some(save_as(&draft, &copy).unwrap());
        assert_eq!(fs::read_to_string(copy).unwrap(), "# Title\n\nMy edits.");
        assert!(!draft.source_file.as_ref().unwrap().is_dirty(&draft));
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 2);
    }
}
