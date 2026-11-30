use anyhow::{Context, Result, ensure};
use cli_command_kit::{Mode, clap::ArgMatches};
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

pub fn json(value: &impl Serialize, pretty: bool) -> Result<String> {
    Ok(if pretty {
        serde_json::to_string_pretty(value)?
    } else {
        serde_json::to_string(value)?
    })
}

pub fn emit(args: &ArgMatches, text: &str, output: &mut impl Write) -> Result<()> {
    match args.get_one::<PathBuf>("output") {
        Some(path) if !path.as_os_str().is_empty() => save(path, text),
        _ => Ok(writeln!(output, "{text}")?),
    }
}

/// Replaces a regular file atomically. New files get the permissions any
/// created file would; existing files keep theirs.
fn save(path: &Path, text: &str) -> Result<()> {
    let existing = fs::metadata(path).ok();
    if existing
        .as_ref()
        .is_some_and(|metadata| !metadata.is_file() && !metadata.is_dir())
    {
        // Devices and pipes are written to, never replaced.
        return fs::write(path, text).with_context(|| format!("writing output {}", path.display()));
    }
    // Follow symbolic links to the file they name.
    let target = match existing {
        Some(_) => fs::canonicalize(path)
            .with_context(|| format!("resolving output {}", path.display()))?,
        None => path.to_owned(),
    };
    let parent = target
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    #[cfg(not(unix))]
    let builder = tempfile::Builder::new();
    #[cfg(unix)]
    let builder = {
        use std::os::unix::fs::PermissionsExt;
        let mut builder = tempfile::Builder::new();
        builder.permissions(fs::Permissions::from_mode(0o666));
        builder
    };
    let mut file = builder
        .tempfile_in(parent)
        .with_context(|| format!("creating output in {}", parent.display()))?;
    file.write_all(text.as_bytes())?;
    if let Some(metadata) = existing.filter(fs::Metadata::is_file) {
        file.as_file().set_permissions(metadata.permissions())?;
    }
    file.as_file().sync_all()?;
    file.persist(&target)
        .with_context(|| format!("saving output {}", path.display()))?;
    Ok(())
}

/// Several formats print the document. One prints the first content returned,
/// in a fixed order that does not depend on the format's name, or the metadata.
pub fn document(
    doc: &Value,
    several: bool,
    as_json: bool,
    human: bool,
    pretty: bool,
) -> Result<String> {
    if as_json || several {
        return json(doc, pretty || as_json && human);
    }
    let markdown = field(doc, "markdown");
    if !markdown.is_empty() {
        return Ok(markdown.into());
    }
    if let Some(extracted) = doc.get("json").filter(|value| !value.is_null()) {
        return json(extracted, human);
    }
    for name in ["html", "rawHtml"] {
        let content = field(doc, name);
        if !content.is_empty() {
            return Ok(content.into());
        }
    }
    json(doc.get("metadata").unwrap_or(&Value::Null), human)
}

/// Reduces a map response to its links, as objects, and its warning.
pub fn map_data(response: &Value) -> Result<Value> {
    let data = response.get("data").unwrap_or(response);
    let links = match data.get("links") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(links)) => links
            .iter()
            .map(|link| match link {
                Value::String(url) => json!({"url": url}),
                link => link.clone(),
            })
            .collect(),
        Some(_) => anyhow::bail!("map response links are not a list"),
    };
    let mut result = Map::from_iter([("links".to_owned(), Value::Array(links))]);
    if let Some(warning) = response.get("warning").filter(|value| !value.is_null()) {
        result.insert("warning".into(), warning.clone());
    }
    Ok(Value::Object(result))
}

fn field<'a>(value: &'a Value, name: &str) -> &'a str {
    value.get(name).and_then(Value::as_str).unwrap_or_default()
}

fn items<'a>(data: &'a Value, name: &str) -> &'a [Value] {
    data.get(name)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

pub fn map(data: &Value, detailed: bool) -> String {
    let links = items(data, "links");
    if links.is_empty() {
        return "No URLs discovered.".into();
    }
    let lines = links.iter().map(|link| {
        let mut line = field(link, "url").to_owned();
        if detailed {
            let (title, description) = (field(link, "title"), field(link, "description"));
            if !title.is_empty() {
                line.push_str(&format!(" (Title: {title})"));
            }
            if !description.is_empty() {
                line.push_str(&format!(" - {description}"));
            }
        }
        line
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// Reduces a search response to its result lists, keeping every result field,
/// plus the job ID, credits, and notices when the server sent them.
pub fn search_data(response: &Value) -> Result<Value> {
    let mut data = match response.get("data") {
        Some(Value::Object(data)) => data.clone(),
        Some(_) => anyhow::bail!("search response has no result object"),
        None => {
            let mut data = response.as_object().cloned().unwrap_or_default();
            data.remove("success");
            data
        }
    };
    for name in ["id", "creditsUsed", "warning", "warnings"] {
        if let Some(value) = response.get(name).filter(|value| !value.is_null()) {
            data.insert(name.into(), value.clone());
        }
    }
    let data = Value::Object(data);
    for name in ["web", "news", "images"] {
        let list = data.get(name).unwrap_or(&Value::Null);
        ensure!(
            list.is_null() || list.is_array(),
            "search response {name} results are not a list"
        );
    }
    Ok(data)
}

pub fn search(data: &Value) -> String {
    let mut text = String::new();
    for (name, heading) in [("web", "Web"), ("news", "News"), ("images", "Image")] {
        let items = items(data, name);
        if items.is_empty() {
            continue;
        }
        text.push_str(&format!("=== {heading} Results ===\n\n"));
        for (index, item) in items.iter().enumerate() {
            text.push_str(&format!("[{}] {}\n", index + 1, field(item, "title")));
            text.push_str(&format!("    URL: {}\n", field(item, "url")));
            let snippet = match field(item, "description") {
                "" => field(item, "snippet"),
                description => description,
            };
            if !snippet.is_empty() {
                text.push_str(&format!("    Snippet: {snippet}\n"));
            }
            let markdown = field(item, "markdown");
            if !markdown.is_empty() {
                text.push_str(&format!(
                    "    Markdown Length: {} characters\n",
                    markdown.len()
                ));
            }
            text.push('\n');
        }
    }
    if text.is_empty() {
        "No search results found.".into()
    } else {
        text
    }
}

pub fn agent(status: &Value, as_json: bool, human: bool) -> Result<String> {
    if as_json {
        return json(status, human);
    }
    let success = status.get("success") == Some(&Value::Bool(true));
    let mut text = format!(
        "=== Agent Execution Results ===\nStatus:       {}\nSuccess:      {success}\n",
        field(status, "status")
    );
    let model = field(status, "model");
    if !model.is_empty() {
        text.push_str(&format!("Model Used:   {model}\n"));
    }
    if let Some(credits) = status.get("creditsUsed").filter(|value| !value.is_null()) {
        text.push_str(&format!("Credits Used: {credits}\n"));
    }
    let error = field(status, "error");
    if !error.is_empty() {
        text.push_str(&format!("Error Details: {error}\n"));
    }
    if let Some(data) = status.get("data").filter(|value| !value.is_null()) {
        text.push_str("\nExtracted Data:\n");
        text.push_str(&json(data, human)?);
    }
    Ok(text)
}

pub fn warning(value: Option<&str>, diagnostics: &mut impl Write, mode: Mode) -> Result<()> {
    if let Some(message) = value.filter(|value| !value.is_empty()) {
        writeln!(
            diagnostics,
            "{} {}",
            if mode == Mode::Agent {
                "WARN:"
            } else {
                "[WARN]"
            },
            cli_command_kit::display_message(message)
        )?;
    }
    Ok(())
}
