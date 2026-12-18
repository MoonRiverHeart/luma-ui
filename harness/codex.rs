use serde_json::Value;
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, RecvTimeoutError, SyncSender},
    },
    thread,
    time::Duration,
};

#[derive(Default)]
struct Turn {
    answer: String,
    error: String,
    diagnostic: String,
}

impl Turn {
    fn event(&mut self, line: &[u8], step: &mut dyn FnMut(&str, &str)) {
        let Ok(event) = serde_json::from_slice::<Value>(line) else {
            return;
        };
        let item = &event["item"];
        let kind = event["type"].as_str().unwrap_or_default();
        let item_type = item["type"].as_str().unwrap_or_default();
        if !self.answer.is_empty()
            && (kind == "item.started"
                || (kind == "item.completed" && item_type == "agent_message"))
        {
            step("进展", &self.answer);
            self.answer.clear();
        }
        match (kind, item_type) {
            ("turn.started", _) => step("开始分析", "Codex 已接收任务"),
            ("item.started", "command_execution") => {
                step("执行命令", item["command"].as_str().unwrap_or_default());
            }
            ("item.started", "mcp_tool_call") => {
                step("调用工具", item["tool"].as_str().unwrap_or_default());
            }
            ("item.completed", "agent_message") => {
                self.answer = item["text"].as_str().unwrap_or_default().to_owned();
            }
            ("error", _) => {
                self.diagnostic = event["message"].as_str().unwrap_or_default().to_owned();
                step("运行提示", &self.diagnostic);
            }
            ("turn.failed", _) => {
                self.error = event["error"]["message"]
                    .as_str()
                    .unwrap_or("Codex 执行失败")
                    .to_owned();
            }
            _ => {}
        }
    }

    fn finish(self, success: bool) -> Result<String, String> {
        if !self.error.is_empty() {
            Err(self.error)
        } else if success && !self.answer.trim().is_empty() {
            Ok(self.answer)
        } else if !self.diagnostic.is_empty() {
            Err(self.diagnostic)
        } else {
            Err("Codex 未返回结果，请检查 CLI 版本和登录状态。".into())
        }
    }
}

// Drain both pipes independently. A blocked read must never delay cancellation.
type Line = Result<(bool, Vec<u8>), String>;

fn drain(stream: impl Read + Send + 'static, stderr: bool, tx: SyncSender<Line>) {
    thread::spawn(move || {
        let mut reader = BufReader::new(stream).take(8 * 1024 * 1024 + 1);
        for line in (&mut reader).split(b'\n') {
            let line = line
                .map(|v| (stderr, v))
                .map_err(|e| format!("读取 Codex 输出失败，{e}"));
            if tx.send(line).is_err() {
                return;
            }
        }
        if reader.limit() == 0 {
            let _ = tx.send(Err("Codex 输出已超过 8 MiB 限制。".into()));
        }
    });
}

// A CLI launcher may have spawned a second process that owns the pipes.
fn terminate(child: &mut Child) {
    #[cfg(unix)]
    let _ = Command::new("/bin/kill")
        .args(["-KILL", "--", &format!("-{}", child.id())])
        .stderr(Stdio::null())
        .status();
    #[cfg(windows)]
    let _ = Command::new("taskkill.exe")
        .args(["/F", "/T", "/PID", &child.id().to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let _ = child.kill();
    let _ = child.wait();
}

pub(super) fn run(
    root: &Path,
    prompt: &str,
    stop: &AtomicBool,
    step: &mut dyn FnMut(&str, &str),
) -> Result<String, String> {
    if stop.load(Ordering::Relaxed) {
        return Err("任务已停止".into());
    }
    let mut command = Command::new("codex");
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let mut child = command
        .current_dir(root)
        .args([
            "--ask-for-approval",
            "never",
            "exec",
            "--sandbox",
            "read-only",
            "--json",
            "--ephemeral",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("无法启动 Codex，请确认已安装 CLI 并可通过 PATH 找到它。\n{e}"))?;
    let (tx, rx) = mpsc::sync_channel(16);
    drain(child.stdout.take().unwrap(), false, tx.clone());
    drain(child.stderr.take().unwrap(), true, tx);
    let mut stdin = child.stdin.take().unwrap();
    let prompt = prompt.to_owned();
    thread::spawn(move || stdin.write_all(prompt.as_bytes()));

    let mut turn = Turn::default();
    let mut steps = 0;
    let mut report = |title: &str, detail: &str| {
        if steps < 128 {
            step(title, &detail.chars().take(300).collect::<String>());
            steps += 1;
        }
    };
    let tick = Duration::from_millis(40);
    let error = loop {
        if stop.load(Ordering::Relaxed) {
            break "任务已停止".to_owned();
        }
        match rx.recv_timeout(tick) {
            Ok(Ok((false, line))) => turn.event(&line, &mut report),
            Ok(Ok((true, line))) => {
                let line = String::from_utf8_lossy(&line);
                if !line.trim().is_empty() {
                    turn.diagnostic = line.trim().chars().take(1000).collect();
                }
            }
            Ok(Err(e)) => break e,
            // The process may exit before the reader delivers its last JSON line.
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => match child.try_wait() {
                Ok(Some(status)) => return turn.finish(status.success()),
                Ok(None) => thread::sleep(tick),
                Err(e) => break format!("无法确认 Codex 运行状态，{e}"),
            },
        }
    };
    drop(rx);
    terminate(&mut child);
    Err(error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separates_progress_and_final_answer() {
        let mut turn = Turn::default();
        let mut steps = Vec::new();
        for line in [
            r#"{"type":"item.started","item":{"type":"command_execution","command":"ls"}}"#,
            r#"{"type":"item.completed","item":{"type":"agent_message","text":"查看文件"}}"#,
            r#"{"type":"item.completed","item":{"type":"agent_message","text":"最终结果"}}"#,
            r#"{"type":"turn.completed"}"#,
        ] {
            turn.event(line.as_bytes(), &mut |_, s| steps.push(s.to_owned()));
        }
        assert_eq!(steps, ["ls", "查看文件"]);
        assert_eq!(turn.finish(true).unwrap(), "最终结果");
    }

    #[test]
    fn failure_takes_precedence_over_partial_message() {
        let mut turn = Turn::default();
        turn.event(
            br#"{"type":"item.completed","item":{"type":"agent_message","text":"partial"}}"#,
            &mut |_, _| {},
        );
        turn.event(
            br#"{"type":"turn.failed","error":{"message":"offline"}}"#,
            &mut |_, _| {},
        );
        assert_eq!(turn.finish(false).unwrap_err(), "offline");
    }
}
