//! Native Messaging host. One process per browser session, binary framed stdio only.
#![windows_subsystem = "windows"]
mod storage;

use anyhow::{Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{Read, Write};
use ytvg_core::{Config, Keys};

const ORIGIN: &str = "chrome-extension://ophchffimhhpbgkkaohdnmlkmcgdjcil/";
const MAX_FRAME: usize = 960_000;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]
enum Request {
    Status,
    Start {
        desktop: Option<[String; 3]>,
    },
    Translate {
        lines: Vec<String>,
    },
    Crop {
        width: i32,
        height: i32,
        pixels: String,
    },
}

fn read_frame(input: &mut impl Read) -> Result<Vec<u8>> {
    let mut len = [0; 4];
    input.read_exact(&mut len)?;
    let len = u32::from_le_bytes(len) as usize;
    ensure!((1..=MAX_FRAME).contains(&len), "Invalid message length");
    let mut bytes = vec![0; len];
    input.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn write_frame(output: &mut impl Write, value: Value) -> Result<()> {
    let mut bytes = serde_json::to_vec(&value)?;
    if bytes.len() > MAX_FRAME {
        bytes = br#"{"error":"limit"}"#.to_vec();
    }
    output.write_all(&(bytes.len() as u32).to_le_bytes())?;
    output.write_all(&bytes)?;
    output.flush()?;
    Ok(())
}

fn profile(cfg: &Config) -> [&str; 3] {
    [&cfg.provider, &cfg.source, &cfg.target]
}

fn valid(lines: &[String]) -> bool {
    (1..=8).contains(&lines.len())
        && lines
            .iter()
            .all(|s| s.len() <= 16384 && !s.trim().is_empty())
}

struct Session {
    cfg: Config,
    keys: Keys,
    router: ytvg_llm::Router,
}

impl Session {
    fn start(desktop: Option<[String; 3]>) -> Result<Self> {
        let dir = storage::dir(false)?;
        let (mut cfg, keys) = if let Some(expected) = desktop {
            let cfg = storage::config(&dir)?;
            ensure!(profile(&cfg) == expected, "Profile changed");
            let keys = if cfg.provider == "opus" {
                Keys::new()
            } else {
                storage::keys(&dir)?
            };
            (cfg, keys)
        } else {
            (
                Config {
                    provider: "opus".into(),
                    source: "en".into(),
                    target: "vi".into(),
                    ..Config::default()
                },
                Keys::new(),
            )
        };
        cfg.persistent_cache = false;
        cfg.fallbacks.clear();
        let mut router = ytvg_llm::Router::new(&dir);
        router.prepare_live(&cfg)?;
        Ok(Self { cfg, keys, router })
    }

    async fn translate(&mut self, lines: Vec<String>) -> Value {
        if !valid(&lines) {
            return json!({"error":"limit"});
        }
        match self.router.translate(&self.cfg, &self.keys, &lines).await {
            Ok(out) => json!({"lines":out}),
            Err(_) => json!({"error":"translate"}),
        }
    }
}

async fn handle(active: &mut Option<Session>, req: Request) -> Value {
    match req {
        Request::Status => {
            let cfg = storage::dir(false)
                .and_then(|dir| storage::config(&dir))
                .ok();
            let offline = std::env::current_exe()
                .is_ok_and(|p| p.with_file_name("engine").join("python.txt").is_file());
            json!({"desktop":cfg.as_ref().map(profile),"offline":offline,"version":env!("CARGO_PKG_VERSION")})
        }
        Request::Start { desktop } if active.is_none() => match Session::start(desktop) {
            Ok(s) => {
                *active = Some(s);
                json!({"ready":true})
            }
            Err(_) => json!({"error":"profile"}),
        },
        Request::Translate { lines } if let Some(s) = active => s.translate(lines).await,
        Request::Crop {
            width,
            height,
            pixels,
        } if let Some(s) = active => {
            match ytvg_ocr::movie_crop(width, height, &pixels, &s.cfg.source) {
                Ok(line) if line.trim().is_empty() => json!({"text":"","lines":[]}),
                Ok(line) => {
                    let mut reply = s.translate(vec![line.clone()]).await;
                    reply["text"] = json!(line);
                    reply
                }
                Err(_) => json!({"error":"ocr"}),
            }
        }
        _ => json!({"error":"invalid"}),
    }
}

fn main() -> Result<()> {
    ensure!(
        std::env::args_os().nth(1).is_some_and(|s| s == ORIGIN),
        "Invalid origin"
    );
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let mut session = None;
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    while let Ok(bytes) = read_frame(&mut input) {
        let reply = match serde_json::from_slice(&bytes) {
            Ok(req) => rt.block_on(handle(&mut session, req)),
            Err(_) => json!({"error":"invalid"}),
        };
        write_frame(&mut output, reply)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_protocol() {
        let mut stream = Vec::new();
        write_frame(&mut stream, json!({"op":"translate","lines":["Đợi đã"]})).unwrap();
        let data = read_frame(&mut stream.as_slice()).unwrap();
        let Request::Translate { lines } = serde_json::from_slice(&data).unwrap() else {
            panic!()
        };
        assert_eq!(lines, ["Đợi đã"]);
        assert!(read_frame(&mut &u32::MAX.to_le_bytes()[..]).is_err());
        assert!(read_frame(&mut &[4, 0, 0, 0, 1][..]).is_err());
        assert!(!valid(&vec!["a".into(); 9]));
        assert!(serde_json::from_str::<Request>(r#"{"op":"start","endpoint":"x"}"#).is_err());
    }
}
