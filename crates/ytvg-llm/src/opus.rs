use anyhow::{Context, Result, ensure};
use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, Command, Stdio},
};

pub struct Worker(Child);
impl Worker {
    pub fn start() -> Result<Self> {
        let folder = std::env::current_exe()?.with_file_name("engine");
        let exe = std::fs::read_to_string(folder.join("python.txt"))
            .context("Run scripts/setup-offline.py first")?;
        let mut command = Command::new(exe.trim());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let child = command
            .current_dir(folder)
            .args(["-I", "-S", "-u", "-c", include_str!("opus.py")])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .context("OPUS Python runtime missing")?;
        Ok(Self(child))
    }
    pub fn translate(&mut self, lines: &[&str], fast: bool) -> Result<Vec<String>> {
        let input = self.0.stdin.as_mut().context("Missing worker input")?;
        serde_json::to_writer(&mut *input, &(lines, fast))?;
        input.write_all(b"\n")?;
        input.flush()?;
        let mut reply = String::new();
        let output = self.0.stdout.as_mut().context("Missing worker output")?;
        ensure!(
            BufReader::new(output).read_line(&mut reply)? > 0,
            "OPUS stopped. Check Python and the en-vi model."
        );
        Ok(serde_json::from_str(&reply)?)
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
