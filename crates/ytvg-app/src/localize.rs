//! Translate selected text spans in UTF-8 exports into a new file.
use anyhow::{Context, Result, bail, ensure};
use regex::Regex;
use serde_json::Value;
use std::{fs, io::Write, ops::Range, path::Path, sync::LazyLock};
use ytvg_core::{Config, Keys};
use ytvg_llm::Router;

pub fn supported_extensions() -> &'static str {
    "*.json;*.csv;*.tsv;*.txt;*.po;*.srt;*.vtt;*.ass;*.ssa"
}

pub const MAX_TEXT_FILE_BYTES: u64 = 16 * 1024 * 1024;
pub const IGNORED_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "build",
    "cache",
    "caches",
    "logs",
    "screenshots",
    "saves",
    "save",
    "saved",
    "userconfig",
    "userdata",
    "backups",
    "backup",
];

pub fn supported_file(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "json" | "csv" | "tsv" | "txt" | "po" | "srt" | "vtt" | "ass" | "ssa"
            )
        })
}

fn parse(path: &Path, mode: &str) -> Result<(String, Vec<Span>, String)> {
    ensure!(supported_file(path), "Expected {}", supported_extensions());
    let ext = path
        .extension()
        .unwrap()
        .to_string_lossy()
        .to_ascii_lowercase();
    let matches = match mode {
        "auto" => true,
        "rpg" | "dictionary" => ext == "json",
        "subtitles" => matches!(ext.as_str(), "srt" | "vtt" | "ass" | "ssa"),
        "tables" => matches!(ext.as_str(), "csv" | "tsv" | "po"),
        "text" => matches!(ext.as_str(), "txt" | "po"),
        _ => false,
    };
    ensure!(matches, "File does not match scan mode: {mode}");
    ensure!(
        fs::metadata(path)?.len() <= MAX_TEXT_FILE_BYTES,
        "16 MiB limit"
    );
    let source = fs::read_to_string(path).context("UTF-8")?;
    ensure!(!source.contains('\0'), "Invalid UTF-8 text (NUL)");
    let spans = match ext.as_str() {
        "json" => dictionary(&source, mode == "rpg")?,
        "csv" | "tsv" => table(&source, if ext == "csv" { ',' } else { '\t' })?,
        "txt" => plain_text(&source),
        "po" => po_strings(&source)?,
        "srt" | "vtt" => subtitles(&source, ext == "vtt")?,
        "ass" | "ssa" => ass_subtitles(&source)?,
        _ => unreachable!(),
    };
    Ok((source, spans, ext))
}

pub fn inspect(path: &Path, mode: &str) -> Result<(String, usize, String)> {
    let (source, spans, _) = parse(path, mode)?;
    let preview = spans
        .first()
        .map(|v| v.original.chars().take(120).collect())
        .unwrap_or_default();
    Ok((source, spans.len(), preview))
}

pub async fn translate_file(
    input: &Path,
    output: &Path,
    cfg: &Config,
    keys: &Keys,
    router: &mut Router,
) -> Result<usize> {
    Ok(
        translate_file_mode(input, output, "auto", cfg, keys, router)
            .await?
            .count,
    )
}

#[derive(Default, serde::Serialize)]
pub struct Review {
    pub count: usize,
    unchanged: usize,
    longer: usize,
    samples: Vec<(String, String)>,
}

impl Review {
    fn record(&mut self, source: &str, target: &str) {
        self.count += 1;
        let long = target.chars().count() > source.chars().count() * 3 / 2;
        self.unchanged += usize::from(source == target);
        self.longer += usize::from(long);
        if self.samples.len() < 3 && (self.samples.is_empty() || long || source == target) {
            let clip = |s: &str| s.chars().take(160).collect::<String>();
            self.samples.push((clip(source), clip(target)));
        }
    }
}

pub async fn translate_file_mode(
    input: &Path,
    output: &Path,
    mode: &str,
    cfg: &Config,
    keys: &Keys,
    router: &mut Router,
) -> Result<Review> {
    translate_with_mode(input, output, mode, async |texts| {
        router.translate(cfg, keys, texts).await
    })
    .await
}

#[cfg(test)]
async fn translate_with(
    input: &Path,
    output: &Path,
    translate: impl AsyncFnMut(&[String]) -> Result<Vec<String>>,
) -> Result<usize> {
    Ok(translate_with_mode(input, output, "auto", translate)
        .await?
        .count)
}

async fn translate_with_mode(
    input: &Path,
    output: &Path,
    mode: &str,
    mut translate: impl AsyncFnMut(&[String]) -> Result<Vec<String>>,
) -> Result<Review> {
    let input = input.to_owned();
    let output = output.to_owned();
    let mode = mode.to_owned();
    let (source, spans, ext, output) = tokio::task::spawn_blocking(move || -> Result<_> {
        ensure!(
            !output.try_exists()?,
            "Output already exists: {}",
            output.display()
        );
        let (source, spans, ext) = parse(&input, &mode)?;
        Ok((source, spans, ext, output))
    })
    .await??;

    let mut result = String::with_capacity(source.len());
    let mut cursor = 0;
    let mut review = Review::default();
    for batch in spans.chunks(16) {
        let count = review.count;
        let texts: Vec<_> = batch.iter().map(|span| span.masked.clone()).collect();
        let replies = translate(&texts).await?;
        ensure!(
            replies.len() == batch.len(),
            "Translation batch length mismatch after {count} strings"
        );
        for (span, reply) in batch.iter().zip(replies) {
            let count = review.count + 1;
            let text = span
                .restore(&reply)
                .with_context(|| format!("Invalid translation for string {count}"))?;
            review.record(&span.original, &text);
            result.push_str(&source[cursor..span.range.start]);
            let raw = &source[span.range.clone()];
            if text == span.original && ext != "po" {
                result.push_str(raw);
            } else {
                match ext.as_str() {
                    "json" => result.push_str(&serde_json::to_string(&text)?),
                    "po" => {
                        result.push('"');
                        result.push_str(&po_escape(&text));
                        result.push('"');
                    }
                    "csv" | "tsv" => {
                        let delimiter = if ext == "csv" { ',' } else { '\t' };
                        if raw.starts_with('"') || text.contains([delimiter, '"', '\r', '\n']) {
                            result.push('"');
                            result.push_str(&text.replace('"', "\"\""));
                            result.push('"');
                        } else {
                            result.push_str(&text);
                        }
                    }
                    "srt" | "vtt" => {
                        ensure!(
                            !text.contains("-->"),
                            "Unexpected cue timing in string {count}"
                        );
                        result.push_str(&text);
                    }
                    _ => result.push_str(&text),
                }
            }
            cursor = span.range.end;
        }
    }
    result.push_str(&source[cursor..]);
    tokio::task::spawn_blocking(move || -> Result<()> {
        // Recheck atomically at creation, even if the destination appeared during translation.
        let mut file = fs::File::create_new(&output)
            .with_context(|| format!("Cannot create new file {}", output.display()))?;
        file.write_all(result.as_bytes())?;
        file.sync_all()?;
        Ok(())
    })
    .await??;
    Ok(review)
}

// Common game format fields, printf, rich text, entities, RPG escapes and line breaks.
static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"\{\{[^{}\r\n]*\}\}|\$?\{[^{}\r\n]*\}|\$\w+(?:\.\w+)*|%\w{2,}%|",
        r"%(?:%|(?:\d+\$)?[-+0#']*(?:\d+|\*)?(?:\.(?:\d+|\*))?",
        r"(?:hh|ll|[hljztL])?[diuoxXfFeEgGaAcspn@]|\d+)|",
        r#"</?[\w#!](?:[^<>"'\r\n]|"[^"\r\n]*"|'[^'\r\n]*')*>|"#,
        r"&(?:#\d+|#x[\da-fA-F]+|\w+);|\[/?[\w.:-]+(?:[=!][^\]\r\n]*)?\]|",
        r"\\(?:[A-Za-z]+\[[^\]\r\n]*\]|[nrtNhGg\\.!|^<>${}])|[\\{}\r\n\t⟦⟧]"
    ))
    .unwrap()
});

struct Span {
    range: Range<usize>,
    original: String,
    masked: String,
}

impl Span {
    fn collect(spans: &mut Vec<Self>, range: Range<usize>, original: String) {
        let text = original.trim();
        if TOKEN.replace_all(text, "").trim().is_empty() {
            return;
        }
        let mut index = 0;
        let masked = TOKEN
            .replace_all(text, |_: &regex::Captures<'_>| {
                index += 1;
                format!("⟦{index}⟧")
            })
            .into_owned();
        spans.push(Self {
            range,
            original,
            masked,
        });
    }

    fn restore(&self, reply: &str) -> Result<String> {
        ensure!(!reply.contains('\0'), "Unexpected NUL in translation");
        let mut rest = reply.trim();
        ensure!(!rest.is_empty(), "Empty translation");
        let text = self.original.trim();
        let mut restored =
            self.original[..self.original.len() - self.original.trim_start().len()].to_owned();
        for (i, token) in TOKEN.find_iter(text).enumerate() {
            let (before, after) = rest
                .split_once(&format!("⟦{}⟧", i + 1))
                .context("Missing placeholder or tag")?;
            ensure!(
                !before.contains(['⟦', '⟧']),
                "Unexpected or reordered placeholder"
            );
            restored.push_str(before);
            restored.push_str(token.as_str());
            rest = after;
        }
        ensure!(!rest.contains(['⟦', '⟧']), "Unexpected placeholder");
        restored.push_str(rest);
        restored.push_str(&self.original[self.original.trim_end().len()..]);
        // Check the finished text too, including tokens formed at a replacement boundary.
        let tokens = |s| TOKEN.find_iter(s).map(|m| m.as_str());
        ensure!(
            tokens(&self.original).eq(tokens(&restored)),
            "Changed placeholders, tags or line breaks"
        );
        ensure!(
            !TOKEN.replace_all(&restored, "").trim().is_empty(),
            "Missing translated text"
        );
        Ok(restored)
    }
}

fn dictionary(source: &str, force_events: bool) -> Result<Vec<Span>> {
    let body = source.strip_prefix('\u{feff}').unwrap_or(source);
    let root: Value = serde_json::from_str(body)?;
    let events = event_data(&root);
    ensure!(
        !force_events || events,
        "Expected an RPG Maker event export"
    );
    let mode = if events {
        JsonMode::Events
    } else if root.is_object()
        || root
            .as_array()
            .is_some_and(|a| !a.is_empty() && a.iter().all(Value::is_string))
    {
        JsonMode::Dictionary
    } else {
        bail!("Expected a JSON dictionary, string array or RPG Maker event export");
    };
    let strings = Regex::new(r#""(?:[^"\\]|\\.)*""#)?;
    let mut literals = strings.find_iter(source);
    let mut spans = Vec::new();
    json_spans(root, mode, &mut literals, &mut spans)?;
    ensure!(
        literals.next().is_none(),
        "Ambiguous or duplicate JSON keys"
    );
    Ok(spans)
}

// Classify the whole export first. Never fall back to dictionary mode for a
// map or event list with no translatable commands (e.g. only plugin calls).
fn event_data(value: &Value) -> bool {
    match value {
        Value::Object(obj) => {
            (obj.contains_key("code") && obj.contains_key("parameters"))
                || obj.get("events").is_some_and(|a| {
                    a.as_array()
                        .is_some_and(|items| items.iter().all(|v| v.is_null() || v.is_object()))
                })
                || obj.values().any(event_data)
        }
        Value::Array(items) => items.iter().any(event_data),
        _ => false,
    }
}

#[derive(Clone, Copy)]
enum JsonMode {
    Dictionary,
    Events,
    Parameters(u64),
    Choices,
    Text,
    Skip,
}

// Consume the validated tree in source order, not serde_json's map order.
// This keeps original byte ranges even for repeated text, escapes and keys
// that occur after their values' command parameters.
fn json_spans(
    value: Value,
    mode: JsonMode,
    literals: &mut regex::Matches<'_, '_>,
    spans: &mut Vec<Span>,
) -> Result<()> {
    use JsonMode::*;
    match value {
        Value::Object(mut obj) => {
            let code = obj.get("code").and_then(Value::as_u64);
            while !obj.is_empty() {
                let key = literals.next().context("Missing JSON key")?;
                let key: String = serde_json::from_str(key.as_str())?;
                let child = obj
                    .remove(&key)
                    .context("Ambiguous or duplicate JSON key")?;
                let next = match mode {
                    Dictionary => Dictionary,
                    Events if key == "parameters" => code.map_or(Skip, Parameters),
                    Events if code.is_none() => Events,
                    _ => Skip,
                };
                json_spans(child, next, literals, spans)?;
            }
        }
        Value::Array(items) => {
            for (i, child) in items.into_iter().enumerate() {
                let next = match (mode, i) {
                    (Dictionary | Events, _) => mode,
                    (Parameters(401 | 405), 0) | (Parameters(101), 4) | (Choices, _) => Text,
                    (Parameters(102), 0) => Choices,
                    _ => Skip,
                };
                json_spans(child, next, literals, spans)?;
            }
        }
        Value::String(text) => {
            let literal = literals.next().context("Missing JSON string")?;
            if matches!(mode, Dictionary | Text) {
                Span::collect(spans, literal.range(), text);
            }
        }
        _ => {}
    }
    Ok(())
}

fn lines(source: &str) -> impl Iterator<Item = (usize, &str)> {
    static LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\r\n]+").unwrap());
    let body = source.strip_prefix('\u{feff}').unwrap_or(source);
    LINE.find_iter(body)
        .map(move |m| (source.len() - body.len() + m.start(), m.as_str()))
}

fn plain_text(source: &str) -> Vec<Span> {
    let mut spans = Vec::new();
    for (start, line) in lines(source) {
        Span::collect(&mut spans, start..start + line.len(), line.to_owned());
    }
    spans
}

fn po_decode(value: &str) -> Result<String> {
    let value = value.trim();
    ensure!(
        value.len() >= 2 && value.starts_with('"') && value.ends_with('"'),
        "Invalid PO string"
    );
    let mut out = String::new();
    let mut chars = value[1..value.len() - 1].chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            ensure!(ch != '"', "Unescaped PO quote");
            out.push(ch);
            continue;
        }
        let escaped = chars.next().context("Incomplete PO escape")?;
        out.push(match escaped {
            'a' => '\x07',
            'b' => '\x08',
            'f' => '\x0c',
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'v' => '\x0b',
            '\\' => '\\',
            '"' => '"',
            other => bail!("Unsupported PO escape \\{other}"),
        });
    }
    Ok(out)
}

fn po_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\x07' => out.push_str("\\a"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\x0b' => out.push_str("\\v"),
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            other => out.push(other),
        }
    }
    out
}

fn po_strings(source: &str) -> Result<Vec<Span>> {
    let line_re = Regex::new(r"[^\r\n]*(?:\r\n?|\n|$)")?;
    let mut spans = Vec::new();
    let mut entry = Vec::new();
    for line in line_re.find_iter(source) {
        let raw = line.as_str().trim_end_matches(['\r', '\n']);
        if raw.trim().is_empty() {
            po_entry(source, &entry, &mut spans)?;
            entry.clear();
        } else {
            entry.push((line.start(), raw));
        }
    }
    po_entry(source, &entry, &mut spans)?;
    Ok(spans)
}

fn po_entry(source: &str, lines: &[(usize, &str)], spans: &mut Vec<Span>) -> Result<()> {
    let mut active: Option<&str> = None;
    let mut msgid = String::new();
    let mut msgstr = String::new();
    let mut msgstr_range = None;
    let mut has_msgid = false;
    let mut has_msgstr = false;
    let mut plural = false;
    for &(start, line) in lines {
        let trimmed = line.trim_start_matches('\u{feff}').trim_start();
        if trimmed
            .strip_prefix("#,")
            .is_some_and(|flags| flags.split(',').any(|s| s.trim() == "fuzzy"))
        {
            return Ok(());
        }
        let directives = ["msgid_plural", "msgid", "msgstr[", "msgstr", "msgctxt"];
        if let Some(directive) = directives.iter().find(|d| trimmed.starts_with(**d)) {
            let rest = trimmed[directive.len()..].trim_start();
            if *directive == "msgid_plural" || directive.starts_with("msgstr[") {
                plural = true;
                active = None;
                continue;
            }
            let is_id = *directive == "msgid";
            if *directive == "msgctxt" {
                active = None;
                continue;
            }
            let decoded = po_decode(rest)?;
            if is_id {
                ensure!(
                    !has_msgid && !has_msgstr,
                    "Separate PO entries with a blank line"
                );
                has_msgid = true;
                msgid.push_str(&decoded);
                active = Some("msgid");
            } else {
                ensure!(has_msgid && !has_msgstr, "Unexpected PO msgstr");
                has_msgstr = true;
                msgstr.push_str(&decoded);
                let leading = line.len() - trimmed.len();
                let quote_start =
                    start + leading + line[leading..].find('"').context("PO string")?;
                let quote_end = start + line.trim_end().len();
                msgstr_range = Some(quote_start..quote_end);
                active = Some("msgstr");
            }
        } else if trimmed.starts_with('"') {
            let decoded = po_decode(trimmed)?;
            match active {
                Some("msgid") => msgid.push_str(&decoded),
                Some("msgstr") => {
                    msgstr.push_str(&decoded);
                    if let Some(range) = &mut msgstr_range {
                        range.end = start + line.trim_end().len();
                    }
                }
                _ => {}
            }
        } else {
            active = None;
        }
    }
    if !has_msgid || !has_msgstr || plural || msgid.is_empty() || !msgstr.is_empty() {
        return Ok(());
    }
    let range = msgstr_range.context("Empty PO msgstr must be a single quoted string")?;
    ensure!(
        source[range.clone()].starts_with('"') && source[range.clone()].ends_with('"'),
        "Invalid msgstr span"
    );
    Span::collect(spans, range, msgid);
    Ok(())
}

// Keep cell ranges, including quotes. Quoted fields may contain newlines,
// delimiters and doubled quotes. Reject ambiguous rows before translation.
fn table(source: &str, delimiter: char) -> Result<Vec<Span>> {
    let mut spans = Vec::new();
    let mut header = None;
    let mut start = if source.starts_with('\u{feff}') { 3 } else { 0 };
    while start < source.len() {
        if source[start..].starts_with(['\r', '\n']) {
            start += 1;
            continue;
        }
        let mut fields = Vec::new();
        loop {
            let mut end = start;
            if source[start..].starts_with('"') {
                end += 1;
                loop {
                    end += source[end..].find('"').context("Unclosed quoted field")? + 1;
                    if !source[end..].starts_with('"') {
                        break;
                    }
                    end += 1;
                }
            } else {
                end = source[start..]
                    .find([delimiter, '\r', '\n', '"'])
                    .map_or(source.len(), |n| start + n);
            }
            fields.push(start..end);
            start = end;
            if !source[end..].starts_with(delimiter) {
                ensure!(
                    end == source.len() || source[end..].starts_with(['\r', '\n']),
                    "Invalid field near byte {end}"
                );
                break;
            }
            start += 1;
        }
        let decode = |range: &Range<usize>| {
            let raw = &source[range.clone()];
            if raw.starts_with('"') {
                raw[1..raw.len() - 1].replace("\"\"", "\"")
            } else {
                raw.to_owned()
            }
        };
        if let Some((width, column)) = header {
            ensure!(
                width == fields.len(),
                "Inconsistent column count near byte {start}"
            );
            let range: &Range<usize> = &fields[column];
            Span::collect(&mut spans, range.clone(), decode(range));
        } else {
            let mut columns = fields
                .iter()
                .map(decode)
                .enumerate()
                .filter_map(|(i, name)| {
                    matches!(
                        name.trim().to_ascii_lowercase().as_str(),
                        "text" | "dialogue" | "value" | "source" | "sourcestring" | "source text"
                    )
                    .then_some(i)
                });
            let column = columns.next().context(
                "Expected a text, dialogue, value, source, SourceString or Source Text column",
            )?;
            ensure!(columns.next().is_none(), "Ambiguous text columns");
            header = Some((fields.len(), column));
        }
    }
    ensure!(header.is_some(), "Missing table header");
    Ok(spans)
}

fn ass_subtitles(source: &str) -> Result<Vec<Span>> {
    static DRAWING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\\p\s*[1-9]").unwrap());
    let mut events = false;
    let mut columns = None;
    let mut dialogue = false;
    let mut spans = Vec::new();
    for (start, line) in lines(source) {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            events = trimmed.eq_ignore_ascii_case("[Events]");
            columns = None;
            continue;
        }
        if !events {
            continue;
        }
        let Some((kind, data)) = line.split_once(':') else {
            continue;
        };
        if kind.trim().eq_ignore_ascii_case("Format") {
            let fields: Vec<_> = data.split(',').map(str::trim).collect();
            ensure!(
                fields.len() >= 3
                    && fields
                        .last()
                        .is_some_and(|s| s.eq_ignore_ascii_case("Text"))
                    && ["Start", "End"]
                        .iter()
                        .all(|field| fields.iter().any(|s| s.eq_ignore_ascii_case(field))),
                "Expected Start, End and a final Text field in subtitle Format"
            );
            columns = Some(fields.len());
        } else if kind.trim().eq_ignore_ascii_case("Dialogue") {
            let n = columns.context("Missing subtitle Events Format")?;
            let text = data
                .splitn(n, ',')
                .nth(n - 1)
                .context("Incomplete Dialogue event")?;
            dialogue = true;
            if !DRAWING.is_match(text) {
                let end = start + line.len();
                Span::collect(&mut spans, end - text.len()..end, text.to_owned());
            }
        }
    }
    ensure!(dialogue, "No subtitle Dialogue events");
    Ok(spans)
}

fn subtitles(source: &str, vtt: bool) -> Result<Vec<Span>> {
    let lines = Regex::new(r"[^\r\n]*(?:\r\n?|\n|$)")?;
    let timing = Regex::new(
        r"^(?:\d+:)?\d{2}:\d{2}[.,]\d{3}\s*-->\s*(?:\d+:)?\d{2}:\d{2}[.,]\d{3}(?:\s.*)?$",
    )?;
    let mut spans = Vec::new();
    let mut header = vtt;
    let mut cue = false;
    let mut block = Vec::new();
    let rows = lines
        .find_iter(source)
        .map(|line| (line.end(), line.as_str()));
    for (end, line) in rows.chain(std::iter::once((source.len(), ""))) {
        let trimmed = line.trim_start_matches('\u{feff}').trim_start();
        let text = trimmed.trim_end();
        if !text.is_empty() {
            block.push((end - trimmed.len(), text));
            continue;
        }
        if block.is_empty() {
            continue;
        }
        let first = block[0].1.split_whitespace().next().unwrap();
        if header {
            ensure!(
                first == "WEBVTT" && !block.iter().any(|(_, s)| s.contains("-->")),
                "Invalid WEBVTT header"
            );
            header = false;
        } else if !(vtt && matches!(first, "NOTE" | "STYLE" | "REGION")) {
            let index = block
                .iter()
                .take(2)
                .position(|(_, s)| timing.is_match(s))
                .with_context(|| format!("Missing cue timing near byte {}", block[0].0))?;
            cue = true;
            for &(offset, text) in &block[index + 1..] {
                ensure!(
                    !text.contains("-->"),
                    "Unexpected cue timing near byte {offset}"
                );
                Span::collect(&mut spans, offset..offset + text.len(), text.to_owned());
            }
        }
        block.clear();
    }
    ensure!(cue || (vtt && !header), "No subtitle cues or WEBVTT header");
    Ok(spans)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
    };

    struct Fixture {
        input: PathBuf,
        output: PathBuf,
    }

    impl Fixture {
        fn new(name: &str, source: &str) -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let dir = std::env::temp_dir().join(format!(
                "ytvg-localize-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&dir).unwrap();
            let input = dir.join(name);
            fs::write(&input, source).unwrap();
            Self {
                input,
                output: dir.join("translated"),
            }
        }

        async fn check(&self, count: usize, expected: &str) {
            let translated = translate_with(&self.input, &self.output, async |texts| {
                Ok(texts
                    .iter()
                    .map(|t| t.replace("Hello", "Xin chào").replace("Bye", "Tạm biệt"))
                    .collect())
            })
            .await
            .unwrap();
            assert_eq!(translated, count);
            assert_eq!(fs::read_to_string(&self.output).unwrap(), expected);
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(self.input.parent().unwrap());
        }
    }

    #[tokio::test]
    async fn nested_json_preserves_keys_types_escapes_and_bom() {
        let source = concat!(
            "\u{feff}{\r\n",
            r#" "Hello\"": {"nested": [" Hello \"{name}\"\nBye ", 1.0, null, true, "<b></b>", ""]}, "a": "Bye"}"#
        );
        let fixture = Fixture::new("game.JSON", source);
        fixture
            .check(
                2,
                &source
                    .replace(" Hello ", " Xin chào ")
                    .replace("Bye", "Tạm biệt"),
            )
            .await;
        assert_eq!(fs::read_to_string(&fixture.input).unwrap(), source);
    }

    #[tokio::test]
    async fn rpg_map_only_sends_displayed_strings() {
        let source = r#"{"displayName":"Hello","events":[null,{"name":"Hello","pages":[{"list":[
            {"code":101,"parameters":["Hello",0,0,2,"Bye"]},
            {"parameters":["Hello \\V[1]\\.\\G\\{!\\}"],"code":401},
            {"code":102,"parameters":[["Bye","Bye {name}"],-1,0,2,0]},
            {"code":402,"parameters":[0,"Hello"]},
            {"code":355,"parameters":["Hello"]},
            {"code":405,"parameters":["Bye"]},
            {"code":357,"parameters":["Hello",{"code":401,"parameters":["Hello"]}]}
        ]}]}]}"#;
        let f = Fixture::new("Map001.json", source);
        let count = translate_with(&f.input, &f.output, async |texts| {
            assert_eq!(
                texts,
                ["Bye", "Hello ⟦1⟧⟦2⟧⟦3⟧⟦4⟧!⟦5⟧", "Bye", "Bye ⟦1⟧", "Bye"]
            );
            Ok(texts
                .iter()
                .map(|s| s.replace("Hello", "Xin chào").replace("Bye", "Tạm biệt"))
                .collect())
        })
        .await
        .unwrap();
        assert_eq!(count, 5);
        assert_eq!(
            fs::read_to_string(&f.output).unwrap(),
            source
                .replace("Hello ", "Xin chào ")
                .replace("Bye", "Tạm biệt")
        );
        assert!(
            dictionary(r#"{"events":[null],"note":"Hello"}"#, false)
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn common_events_string_arrays_and_plain_text() {
        let common = r#"[null,{"name":"ID","list":[{"code":401,"parameters":["Hello"]},{"code":108,"parameters":["ID"]}]}]"#;
        Fixture::new("CommonEvents.json", common)
            .check(1, &common.replace("Hello", "Xin chào"))
            .await;
        let array = r#"["Hello", "\u3042", "{0}"]"#;
        Fixture::new("strings.json", array)
            .check(2, &array.replace("Hello", "Xin chào"))
            .await;
        let plain = "\u{feff}  Hello {name} \r\n\r\n\t\\C[4]\rBye\n";
        Fixture::new("scene.txt", plain)
            .check(
                2,
                &plain
                    .replace("Hello", "Xin chào")
                    .replace("Bye", "Tạm biệt"),
            )
            .await;
    }

    #[tokio::test]
    async fn table_preserves_metadata_and_escapes_translated_fields() {
        let csv = "\u{feff}Key,\"SourceString\",Comment\r\nHello,\"Hello, \"\"{name}\"\"\r\nBye\",Hello\r\n\r\n2,,Hello";
        Fixture::new("unreal.csv", csv)
            .check(
                1,
                &csv.replace("\"Hello,", "\"Xin chào,")
                    .replace("Bye", "Tạm biệt"),
            )
            .await;
        let tsv = "key\ttext\tid\nHello\tBye\t1\n";
        Fixture::new("lines.tsv", tsv)
            .check(1, &tsv.replace("Bye", "Tạm biệt"))
            .await;
        let f = Fixture::new("lines.csv", "key,text\n1,Hello");
        translate_with(&f.input, &f.output, async |_| {
            Ok(vec!["Hi, \"friend\"".into()])
        })
        .await
        .unwrap();
        assert_eq!(
            fs::read_to_string(&f.output).unwrap(),
            "key,text\n1,\"Hi, \"\"friend\"\"\""
        );
    }

    #[tokio::test]
    async fn ass_and_ssa_only_translate_event_text() {
        let source = concat!(
            "\u{feff}[Script Info]\r\nTitle: Hello\r\n[Events]\r\n",
            "Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\r\n",
            "Comment: 0,0:00:00.00,0:00:01.00,Hello,,0,0,0,,Hello\r\n",
            "Dialogue: 0,0:00:01.00,0:00:02.00,Hello,Hello,0,0,0,,{\\i1}Hello,\\NBye\\h!{\\i0}\r\n",
            "Dialogue: 0,0:00:02.00,0:00:03.00,Hello,,0,0,0,,{\\p1}m 0 0 l 1 1{\\p0}"
        );
        for name in ["scene.ass", "scene.ssa"] {
            Fixture::new(name, source)
                .check(
                    1,
                    &source
                        .replace("}Hello,", "}Xin chào,")
                        .replace("Bye", "Tạm biệt"),
                )
                .await;
        }
    }

    #[tokio::test]
    async fn invalid_translations_leave_no_output() {
        for bad in ["Hi", "Hi ⟦1⟧\\G", "Hi ⟦1⟧\nextra", "Hi ⟦1⟧ -->", "Hi ⟦1⟧\0"] {
            let f = Fixture::new(
                "story.srt",
                "1\n00:00:01,000 --> 00:00:02,000\nHello {name}",
            );
            assert!(
                translate_with(&f.input, &f.output, async |_| Ok(vec![bad.into()]))
                    .await
                    .is_err()
            );
            assert!(!f.output.exists());
        }
    }

    #[tokio::test]
    async fn subtitle_lines_preserve_timing_ids_settings_comments_and_whitespace() {
        let srt = "\u{feff}1\r\n00:00:01,000 --> 00:00:03,000\r\n  <i>Hello</i>  \r\nBye\r\n\r\n2\r\n00:00:05,000 --> 00:00:09,000\r\nHello";
        Fixture::new("test.srt", srt)
            .check(
                3,
                &srt.replace("Hello", "Xin chào").replace("Bye", "Tạm biệt"),
            )
            .await;
        let vtt = "WEBVTT Hello\nLanguage: en\n\nNOTE Hello\nHello\n\nSTYLE\n::cue {color: red}\n\nREGION\nid:Hello\n\nHello\n01:02.000 --> 01:03.000 align:start\n<v Hello>Bye &amp; <b>Bye</b>\n";
        Fixture::new("test.vtt", vtt)
            .check(1, &vtt.replace("Bye", "Tạm biệt"))
            .await;
    }

    #[test]
    fn adjacent_format_fields_and_percentages() {
        let text = "100% complete %s%d %player% $name.";
        let mut spans = Vec::new();
        Span::collect(&mut spans, 0..text.len(), text.into());
        assert_eq!(spans[0].masked, "100% complete ⟦1⟧⟦2⟧ ⟦3⟧ ⟦4⟧.");
    }

    #[test]
    fn format_tokens_are_hidden_and_checked_in_order() {
        let text =
            r#"Hello <color="red">{name}</color> %1$04d %s {{n}} ${id} [b]$coin[/b] \V[2] &amp;"#;
        let mut spans = Vec::new();
        Span::collect(&mut spans, 0..text.len(), text.into());
        let span = &spans[0];
        assert_eq!(
            span.masked,
            "Hello ⟦1⟧⟦2⟧⟦3⟧ ⟦4⟧ ⟦5⟧ ⟦6⟧ ⟦7⟧ ⟦8⟧⟦9⟧⟦10⟧ ⟦11⟧ ⟦12⟧"
        );
        assert_eq!(span.restore(&span.masked).unwrap(), text);
        for bad in ["", "⟦2⟧⟦1⟧", "⟦1⟧⟦1⟧", "<i>⟦1⟧", "\n⟦1⟧"] {
            assert!(span.restore(&span.masked.replace("⟦1⟧", bad)).is_err());
        }
    }

    #[tokio::test]
    async fn failed_late_batch_leaves_no_output() {
        let source = serde_json::json!({"items": vec!["Hello {name}"; 20]}).to_string();
        let f = Fixture::new("batch.json", &source);
        let mut calls = 0;
        let result = translate_with(&f.input, &f.output, async |texts| {
            calls += 1;
            if calls == 1 {
                Ok(texts.to_vec())
            } else {
                Ok(Vec::new())
            }
        })
        .await;
        assert_eq!(calls, 2);
        assert!(result.is_err());
        assert!(!f.output.exists());
    }

    #[tokio::test]
    async fn refuses_input_and_existing_or_racing_output() {
        let source = r#"{"a":"Hello"}"#;
        let f = Fixture::new("source.json", source);
        assert!(
            translate_with(&f.input, &f.input, async |_| unreachable!())
                .await
                .is_err()
        );
        let result = translate_with(&f.input, &f.output, async |texts| {
            fs::write(&f.output, "keep")?;
            Ok(texts.to_vec())
        })
        .await;
        assert!(result.is_err());
        assert!(
            translate_with(&f.input, &f.output, async |_| unreachable!())
                .await
                .is_err()
        );
        assert_eq!(fs::read_to_string(&f.output).unwrap(), "keep");
        assert_eq!(fs::read_to_string(&f.input).unwrap(), source);
    }

    #[test]
    fn invalid_documents_are_rejected() {
        assert!(dictionary("[]", false).is_err());
        assert!(dictionary("{bad}", false).is_err());
        assert!(dictionary(r#"{"id":"a","id":"b"}"#, false).is_err());
        assert!(dictionary(r#"[null,{"file":"Hello"}]"#, false).is_err());
        for bad in [
            "key,id\nA,B",
            "text,source\nA,B",
            "key,text\nA",
            "key,text\nA,\"B",
            "key,text\nA,\"B\"C",
        ] {
            assert!(table(bad, ',').is_err());
        }
        assert!(ass_subtitles("[Events]\nDialogue: 0,Hello").is_err());
        assert!(ass_subtitles("[Events]\nFormat: Start,End,Text\nDialogue: 0,Hello").is_err());
        assert!(subtitles("WEBVTT\n\ninvalid", true).is_err());
        assert!(subtitles("1\nHello", false).is_err());
    }

    #[tokio::test]
    async fn review_counts_unicode_and_restored_placeholders() {
        let files = Fixture::new("menu.txt", "Hello {0}\nBye\nOK");
        let report = translate_with_mode(&files.input, &files.output, "text", async |lines| {
            Ok(lines
                .iter()
                .map(|s| s.replace("Hello", "Chào").replace("Bye", "Tạm biệt"))
                .collect())
        })
        .await
        .unwrap();
        assert_eq!((report.count, report.longer, report.unchanged), (3, 1, 1));
        assert_eq!(report.samples[0].1, "Chào {0}");
    }

    #[tokio::test]
    async fn po_fills_empty_singular_only() {
        let input = "\u{feff}msgid \"\"\r\n\"Hello \"\r\n\"{name}\"\r\nmsgstr \"\"\r\n\r\nmsgid \"Bye\"\nmsgstr \"Existing\"\n\n#, fuzzy\nmsgid \"Bye\"\nmsgstr \"\"\n\nmsgid \"One\"\nmsgid_plural \"Many\"\nmsgstr[0] \"\"";
        Fixture::new("menu.po", input)
            .check(
                1,
                &input.replacen("msgstr \"\"", "msgstr \"Xin chào {name}\"", 1),
            )
            .await;
        assert!(po_decode("\"").is_err());
        assert!(po_strings("msgid \"x\"\nmsgstr \"\"\nmsgid \"y\"\nmsgstr \"\"").is_err());
    }
}
