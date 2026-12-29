use dircpy::copy_dir;
use pulldown_cmark::html::push_html;
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::{fs, io};

pub mod renderer;

pub fn walk() -> HashMap<String, Vec<String>> {
    let mut map: HashMap<String, Vec<String>> = HashMap::new();
    let pages = Path::new(env!("CARGO_MANIFEST_DIR")).join("pages");

    let Ok(paths) = list_files_recursively(&pages) else {
        return map;
    };

    for path in paths {
        let Ok(relative) = path.strip_prefix(&pages) else {
            continue;
        };

        let Some(folder) = relative.parent() else {
            continue;
        };

        let folder = if folder.as_os_str().is_empty() {
            "index".to_string()
        } else {
            folder.to_string_lossy().into_owned()
        };

        map.entry(folder)
            .or_default()
            .push(path.to_string_lossy().into_owned());
    }

    map
}

pub fn copy_assets_to_dist() -> io::Result<()> {
    let src_root = Path::new("assets");
    let dst_root = Path::new("dist");

    for entry in fs::read_dir(src_root)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            copy_dir(entry.path(), dst_root.join(entry.file_name()))?;
        }
    }

    Ok(())
}

pub fn init_dist() -> io::Result<()> {
    let project_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dist = project_dir.join("dist");

    if dist.exists() {
        fs::remove_dir_all(&dist)?;
    }

    fs::create_dir(dist)?;
    copy_assets_to_dist()?;

    Ok(())
}

pub fn init_folder(src_folder: &str) -> io::Result<()> {
    let project_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dist = project_dir.join("dist");

    let target_dir = dist.join(src_folder);

    fs::create_dir_all(&target_dir)?;

    Ok(())
}

fn list_files_recursively(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut res = Vec::new();
    let mut work = vec![dir.to_path_buf()];
    while let Some(dir) = work.pop() {
        for entry in dir.read_dir()? {
            let entry = entry?;
            let file_type = entry.file_type()?;
            if file_type.is_dir() {
                work.push(entry.path())
            } else if file_type.is_file() {
                res.push(entry.path())
            }
        }
    }
    Ok(res)
}

/// Returns `Some((frontmatter_with_fences, markdown_body))` if valid frontmatter exists.
fn split_frontmatter(markdown: &str) -> Option<(&str, &str)> {
    let after_open = markdown
        .strip_prefix("---\n")
        .or_else(|| markdown.strip_prefix("---\r\n"))?;

    let end = after_open.find("\n---")?;
    let close_end = end + 4; // index right after "\n---"
    let after_close = &after_open[close_end..];

    // Ensure "---" is at EOF or followed by a newline, and strip that newline from the body
    let body = if after_close.is_empty() {
        after_close
    } else if let Some(rest) = after_close.strip_prefix("\r\n") {
        rest
    } else {
        after_close
            .strip_prefix("\r\n")
            .or_else(|| after_close.strip_prefix('\n'))?
    };

    // Include opening and closing "---" so `gray_matter` recognizes it
    let total_frontmatter_len = (markdown.len() - after_open.len()) + close_end;
    let frontmatter_block = &markdown[..total_frontmatter_len];

    Some((frontmatter_block, body))
}

pub fn parse_markdown(path: &str) -> io::Result<(String, Option<String>)> {
    let input =
        fs::read_to_string(path).inspect_err(|e| eprintln!("Failed to read {path}: {e}"))?;

    let (frontmatter, body) = match split_frontmatter(&input) {
        Some((raw_fm, body)) => (Some(String::from(raw_fm)), body),
        None => (None, input.as_str()),
    };

    let mut options = Options::empty();
    options.insert(Options::ENABLE_FOOTNOTES);
    options.insert(Options::ENABLE_TABLES);

    let (mut text, mut notes) = (Vec::new(), Vec::new());
    let mut in_note = false;

    for event in Parser::new_ext(body, options) {
        if matches!(event, Event::Start(Tag::FootnoteDefinition(_))) {
            in_note = true;
        }
        let ends_note = matches!(event, Event::End(TagEnd::FootnoteDefinition));

        if in_note {
            notes.push(event);
        } else {
            text.push(event);
        }
        if ends_note {
            in_note = false;
        }
    }

    if !notes.is_empty() {
        text.push(Event::Html("<h2>Footnotes</h2>\n".into()));
        text.append(&mut notes);
    }

    let mut output = String::new();
    push_html(&mut output, text.into_iter());

    Ok((output, frontmatter))
}
