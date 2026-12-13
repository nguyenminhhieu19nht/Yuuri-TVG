//! Keep layout and game variables local. Equivalent templates can share a translation.
use anyhow::Result;
use std::{collections::HashMap, fmt::Write};
use ytvg_core::Config;

pub(crate) enum Part<'a> {
    Literal(&'a str),
    Template {
        source: String,
        fields: Vec<&'a str>,
    },
}

impl<'a> Part<'a> {
    pub fn split(input: &'a str, cfg: &'a Config, limit: usize) -> Vec<Self> {
        let mut parts = Vec::new();
        // Keep tabs, CRLF, empty lines and leading/trailing whitespace byte-for-byte.
        for line in input.split_inclusive(['\r', '\n', '\t', '\u{2028}', '\u{2029}']) {
            let mut rest = line.trim_start();
            parts.push(Self::Literal(&line[..line.len() - rest.len()]));
            while !rest.is_empty() {
                let trimmed = rest.trim_end();
                if let Some(term) = cfg.glossary.get(trimmed).filter(|t| valid(trimmed, t)) {
                    parts.push(Self::Literal(term));
                    parts.push(Self::Literal(&rest[trimmed.len()..]));
                    break;
                }
                // Prefer a word boundary, but never split a placeholder or UTF-8 character.
                let mut end = 0;
                let mut boundary = 0;
                let mut size = 0;
                for (unit, field) in units(trimmed) {
                    let cost = if field { 12 } else { unit.len() };
                    if size + cost > limit {
                        break;
                    }
                    size += cost;
                    end += unit.len();
                    if !field
                        && (unit.starts_with(char::is_whitespace)
                            || matches!(unit, "。" | "！" | "？"))
                    {
                        boundary = end;
                    }
                }
                if end < trimmed.len() && boundary > end / 2 {
                    end = boundary;
                }
                let chunk = trimmed[..end].trim_end();
                let mut source = String::new();
                let mut fields = Vec::new();
                let mut translate = false;
                for (unit, field) in units(chunk) {
                    if field {
                        fields.push(unit);
                        write!(source, "⟦{}⟧", fields.len()).unwrap();
                    } else {
                        translate |= unit.starts_with(char::is_alphabetic);
                        source.push_str(unit);
                    }
                }
                if translate {
                    parts.push(Self::Template { source, fields });
                } else {
                    parts.push(Self::Literal(chunk));
                }
                rest = &rest[chunk.len()..];
                let tail = rest.trim_start();
                parts.push(Self::Literal(&rest[..rest.len() - tail.len()]));
                rest = tail;
            }
        }
        parts
    }

    pub fn render(parts: &[Self], results: &HashMap<&str, String>) -> Result<String> {
        let mut output = String::new();
        for part in parts {
            match part {
                Self::Literal(text) => output.push_str(text),
                Self::Template { source, fields } => {
                    let mut translated = results[source.as_str()].as_str();
                    for (i, field) in fields.iter().enumerate() {
                        let Some((before, after)) = translated.split_once(&format!("⟦{}⟧", i + 1))
                        else {
                            anyhow::bail!("missing game placeholder");
                        };
                        output.push_str(before);
                        output.push_str(field);
                        translated = after;
                    }
                    output.push_str(translated);
                }
            }
        }
        Ok(output)
    }
}

pub(crate) fn valid(source: &str, translated: &str) -> bool {
    let fields = |s| units(s).filter_map(|(unit, field)| field.then_some(unit));
    !translated.trim().is_empty()
        && translated.len() <= source.len().saturating_mul(12).saturating_add(256)
        && !translated.contains(['\u{fffd}', '\u{2028}', '\u{2029}'])
        && !translated.chars().any(char::is_control)
        && fields(source).eq(fields(translated))
        && units(translated).any(|(unit, field)| !field && !unit.trim().is_empty())
}

fn units(mut text: &str) -> impl Iterator<Item = (&str, bool)> {
    std::iter::from_fn(move || {
        let first = text.chars().next()?;
        let field = token_len(text);
        let (unit, rest) = text.split_at(field.unwrap_or(first.len_utf8()));
        text = rest;
        Some((unit, field.is_some()))
    })
}

fn token_len(s: &str) -> Option<usize> {
    // Bound lookahead even for OCR noise consisting of many unmatched opening brackets.
    let enclosed = |close: &str| {
        s[..s.floor_char_boundary(1024)]
            .find(close)
            .map(|n| n + close.len())
    };
    match s.as_bytes()[0] {
        b'{' if s.starts_with("{{") => enclosed("}}"),
        b'{' => enclosed("}"),
        b'$' if s.starts_with("${") => enclosed("}"),
        b'<' if s[1..].starts_with(|c: char| c.is_alphabetic() || matches!(c, '/' | '#' | '!')) => {
            enclosed(">")
        }
        b'[' => {
            let end = enclosed("]")?;
            let name = &s[1..end - 1];
            (!name.is_empty() && !name.contains(char::is_whitespace)).then_some(end)
        }
        b'$' if s[1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') => {
            let mut end = 1;
            loop {
                end += s[end..]
                    .bytes()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == b'_')
                    .count();
                if !s[end..].strip_prefix('.').is_some_and(|tail| {
                    tail.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                }) {
                    break;
                }
                end += 1;
            }
            Some(end)
        }
        b'\\' => {
            let command = s[1..].bytes().take_while(u8::is_ascii_alphabetic).count();
            if command > 0 && s[1 + command..].starts_with('[') {
                enclosed("]")
            } else {
                s[1..]
                    .starts_with(['n', 'r', 't', 'N', '\\', '.', '!', '|', '^', '<', '>', '$'])
                    .then_some(2)
            }
        }
        b'%' => {
            let arg = &s[1..];
            let name = arg
                .bytes()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == b'_')
                .count();
            if arg[name..].starts_with('%') {
                return Some(name + 2);
            }
            let width = arg
                .bytes()
                .take_while(|c| b"0123456789$-+#.*hljztL".contains(c))
                .count();
            if arg
                .as_bytes()
                .get(width)
                .is_some_and(|c| b"diuoxXfFeEgGaAcspn@".contains(c))
            {
                Some(2 + width)
            } else {
                let digits = arg.bytes().take_while(u8::is_ascii_digit).count();
                (digits > 0).then_some(1 + digits)
            }
        }
        _ if s.starts_with('⟦') => enclosed("⟧").or(Some('⟦'.len_utf8())),
        _ if s.starts_with('⟧') => Some('⟧'.len_utf8()),
        _ => None,
    }
}
