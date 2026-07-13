//! libreink-pi: drive a headless [pi](https://github.com/badlogic/pi-mono)
//! agent from an app.
//!
//! Transport only, by design. The agent's personality — the system prompt,
//! the standing-instructions file, which tools its extension offers — is
//! app policy and stays in the app; this crate spawns `pi --mode rpc`,
//! speaks its JSONL protocol (`Pi`), and hosts the unix socket the app's
//! extension calls back on (`ipc::IpcServer`).
//!
//! The pattern: pi runs headless for the app's whole life, loaded with the
//! app's TypeScript extension via `-e`. The app sends page images; pi
//! answers by CALLING TOOLS, which arrive on the tool socket — its plain
//! text output is surfaced only as log events. A fixed session dir +
//! `--continue` makes the whole app one conversation that survives
//! restarts.
//!
//! Per-app env knobs (via [`AppId`]): `{PREFIX}_PI_BIN` overrides the
//! binary (preview harnesses point it at a fake), `{PREFIX}_EXT` is a
//! colon-separated extension list (set by the launch script), and the tool
//! socket path is handed to the extension as `{PREFIX}_SOCK`.

pub mod ipc;

use libreink_core::app::AppId;
use libreink_core::png;
use serde_json::{json, Value};
use std::io::Write;
use std::os::unix::io::{AsRawFd, RawFd};
use std::process::{Child, ChildStdin, Command, Stdio};

/// Everything app-specific about a pi session, composed by the app.
pub struct PiConfig {
    pub app: AppId,
    /// pi's `--name` (shows up in its own UI/logs; keep it stable — it is
    /// part of the session's identity).
    pub name: &'static str,
    /// Where the timestamped session JSONL files live. A session found
    /// here is resumed with `--continue`.
    pub session_dir: String,
    /// The FULL composed system prompt: the app's personality, the
    /// standing-instructions preamble (see [`standing_instructions`]),
    /// everything. Passed via `--append-system-prompt`.
    pub system_prompt: String,
}

/// Read the user's standing-instructions file (AGENT.md), creating it with
/// `seed` on first launch, truncated to ~6 KB for prompt sanity. The app
/// weaves the result into its system prompt; pi maintains the file with
/// its own shell tools from the user's feedback.
pub fn standing_instructions(path: &str, seed: &str) -> String {
    if let Some(parent) = std::path::Path::new(path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if !std::path::Path::new(path).exists() {
        let _ = std::fs::write(path, seed);
    }
    let mut standing = std::fs::read_to_string(path).unwrap_or_default();
    if standing.len() > 6000 {
        standing.truncate(6000);
        standing.push_str("\n[truncated - keep this file shorter]");
    }
    standing
}

pub enum PiEvent {
    /// A chunk of assistant text — logged, not rendered (the tools draw).
    Delta(String),
    Start,
    End,
    /// A one-line notice for the log (tool runs, retries, errors).
    Notice(String),
    Died(String),
}

pub struct Pi {
    child: Child,
    stdin: ChildStdin,
    stdout_fd: RawFd,
    buf: Vec<u8>,
}

impl Pi {
    /// Spawn pi in RPC mode. `sock` is the tool socket path, handed to the
    /// extension via `{PREFIX}_SOCK`.
    pub fn spawn(cfg: &PiConfig, sock: &str) -> std::io::Result<Pi> {
        let bin = cfg.app.env("PI_BIN").unwrap_or_else(|| "/home/root/bin/pi".into());
        let home = std::env::var("HOME").unwrap_or_else(|_| "/home/root".into());
        let _ = std::fs::create_dir_all(&cfg.session_dir);
        /* a session that has grown huge (page images accumulate) would be
         * loaded WHOLE into node's heap by --continue — the 55MB session
         * that OOM-looped pi on the tablet was exactly this. Archive any
         * oversized session and start fresh: standing-instruction files
         * carry the durable memory, the transcript is expendable. */
        const SESSION_CAP: u64 = 15 * 1024 * 1024;
        if let Ok(rd) = std::fs::read_dir(&cfg.session_dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().is_some_and(|x| x == "jsonl")
                    && e.metadata().map(|m| m.len()).unwrap_or(0) > SESSION_CAP
                {
                    let mut arch = p.clone();
                    arch.set_extension("jsonl.archived");
                    let _ = std::fs::rename(&p, &arch);
                    println!(
                        "{}: session {} outgrew {}MB; archived (fresh session)",
                        cfg.app.name,
                        p.file_name().and_then(|n| n.to_str()).unwrap_or("?"),
                        SESSION_CAP / (1024 * 1024),
                    );
                }
            }
        }
        let resumed = std::fs::read_dir(&cfg.session_dir)
            .map(|rd| {
                rd.flatten()
                    .any(|e| e.path().extension().is_some_and(|x| x == "jsonl"))
            })
            .unwrap_or(false);

        let mut args = vec![
            "--mode".to_string(),
            "rpc".into(),
            "--session-dir".into(),
            cfg.session_dir.clone(),
            "--name".into(),
            cfg.name.into(),
            "--append-system-prompt".into(),
            cfg.system_prompt.clone(),
        ];
        if let Some(ext) = cfg.app.env("EXT") {
            // colon-separated list of extension paths (canvas tools, metrics, ...)
            for p in ext.split(':').filter(|p| !p.is_empty()) {
                args.push("-e".into());
                args.push(p.to_string());
            }
        }
        if resumed {
            args.push("--continue".into());
        }

        let mut child = Command::new(&bin)
            .args(&args)
            .current_dir(&home)
            .env(cfg.app.env_name("SOCK"), sock)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit()) /* -> journal / log file */
            .spawn()?;
        let stdin = child.stdin.take().unwrap();
        let stdout_fd = child.stdout.as_ref().unwrap().as_raw_fd();
        unsafe {
            let fl = libc::fcntl(stdout_fd, libc::F_GETFL, 0);
            libc::fcntl(stdout_fd, libc::F_SETFL, fl | libc::O_NONBLOCK);
        }
        println!(
            "{}: spawned {bin} (session-dir {}, {})",
            cfg.app.name,
            cfg.session_dir,
            if resumed { "continued" } else { "fresh" }
        );
        Ok(Pi { child, stdin, stdout_fd, buf: Vec::new() })
    }

    /// Kill a wedged child (the watchdog respawns with --continue).
    pub fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    pub fn raw_fd(&self) -> RawFd {
        self.stdout_fd
    }

    fn send(&mut self, v: &Value) -> std::io::Result<()> {
        let mut line = serde_json::to_vec(v)?;
        line.push(b'\n');
        self.stdin.write_all(&line)
    }

    /// An image+text prompt — the "user paused, here is the page" message.
    /// The app formats `msg` (page number, measured layout, its own rules).
    pub fn send_image_message(
        &mut self,
        gray: &[u8],
        w: u32,
        h: u32,
        msg: &str,
        streaming: bool,
    ) -> std::io::Result<()> {
        let png = png::encode_gray(w, h, gray);
        let mut cmd = json!({
            "type": "prompt",
            "message": msg,
            "images": [{
                "type": "image",
                "data": png::base64(&png),
                "mimeType": "image/png",
            }],
        });
        if streaming {
            cmd["streamingBehavior"] = json!("followUp");
        }
        self.send(&cmd)
    }

    /// Auto-dismiss extension dialogs so a headless question can't wedge
    /// the agent (there is no keyboard to answer with).
    fn dismiss_dialog(&mut self, id: &Value) {
        let _ = self.send(&json!({
            "type": "extension_ui_response", "id": id, "cancelled": true,
        }));
    }

    /// Drain whatever pi has written and distill it into UI events.
    pub fn drain(&mut self) -> Vec<PiEvent> {
        let mut out = Vec::new();
        loop {
            let mut chunk = [0u8; 16384];
            let n = unsafe {
                libc::read(self.stdout_fd, chunk.as_mut_ptr() as *mut libc::c_void, chunk.len())
            };
            if n > 0 {
                self.buf.extend_from_slice(&chunk[..n as usize]);
                continue;
            }
            if n == 0 {
                let status = self
                    .child
                    .try_wait()
                    .ok()
                    .flatten()
                    .map(|s| format!("exit {}", s.code().unwrap_or(-1)))
                    .unwrap_or_else(|| "stdout closed".into());
                out.push(PiEvent::Died(status));
            }
            break;
        }

        while let Some(pos) = self.buf.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.buf.drain(..=pos).collect();
            let line = &line[..line.len() - 1];
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            if line.is_empty() {
                continue;
            }
            match serde_json::from_slice::<Value>(line) {
                Ok(v) => self.translate(&v, &mut out),
                Err(e) => out.push(PiEvent::Notice(format!("bad rpc json: {e}"))),
            }
        }
        out
    }

    fn translate(&mut self, v: &Value, out: &mut Vec<PiEvent>) {
        match v["type"].as_str().unwrap_or("") {
            "agent_start" => out.push(PiEvent::Start),
            "agent_end" => out.push(PiEvent::End),
            "message_update" => {
                let ev = &v["assistantMessageEvent"];
                if ev["type"] == "text_delta" {
                    if let Some(d) = ev["delta"].as_str() {
                        out.push(PiEvent::Delta(d.to_string()));
                    }
                }
            }
            "tool_execution_start" => {
                let name = v["toolName"].as_str().unwrap_or("tool");
                let arg = ["command", "path", "file_path", "pattern", "phrase", "id"]
                    .iter()
                    .find_map(|k| {
                        let a = &v["args"][k];
                        a.as_str().map(String::from).or_else(|| a.as_u64().map(|n| n.to_string()))
                    })
                    .unwrap_or_default();
                let mut line = format!("[{name}] {arg}");
                line.truncate(120);
                out.push(PiEvent::Notice(line));
            }
            "auto_retry_start" => {
                out.push(PiEvent::Notice("[retrying after transient error]".into()));
            }
            "extension_error" => {
                let e = v["error"].as_str().unwrap_or("?");
                out.push(PiEvent::Notice(format!("[extension error: {e}]")));
            }
            "extension_ui_request" => {
                let method = v["method"].as_str().unwrap_or("");
                if matches!(method, "select" | "confirm" | "input" | "editor") {
                    self.dismiss_dialog(&v["id"]);
                    let title = v["title"].as_str().unwrap_or(method);
                    out.push(PiEvent::Notice(format!("[dismissed dialog: {title}]")));
                } else if method == "notify" {
                    let m = v["message"].as_str().unwrap_or("");
                    out.push(PiEvent::Notice(format!("[{m}]")));
                }
            }
            "response" => {
                if v["success"] == false {
                    let e = v["error"].as_str().unwrap_or("unknown error");
                    out.push(PiEvent::Notice(format!("[pi error: {e}]")));
                }
            }
            _ => {} /* turn_*, message_start/end, queue_update, compaction_* */
        }
    }
}

impl Drop for Pi {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
