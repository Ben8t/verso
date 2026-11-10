use serde_json::Value;
use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver},
};

pub struct Agent {
    child: Child,
    input: ChildStdin,
    pub events: Receiver<Value>,
}
impl Agent {
    pub fn start() -> Result<Self, String> {
        let executable = std::env::current_exe().map_err(|e| e.to_string())?;
        let resources = executable.parent().unwrap().join("../Resources");
        let root = if resources.join("agent/main.ts").exists() {
            resources
        } else {
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        };
        let node = std::env::var_os("VERSO_NODE")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                let bundled = root.join("runtime/bin/node");
                if bundled.is_file() {
                    return bundled;
                }
                ["/opt/homebrew/bin/node", "/usr/local/bin/node"]
                    .into_iter()
                    .find(|p| std::path::Path::new(p).exists())
                    .unwrap_or("node")
                    .into()
            });
        let mut child = Command::new(node)
            .arg("--experimental-strip-types")
            .arg(root.join("agent/main.ts"))
            .current_dir(root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| format!("Could not start the writing partner: {e}"))?;
        let input = child.stdin.take().unwrap();
        let output = child.stdout.take().unwrap();
        let (send, events) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines() {
                match line {
                    Ok(line) => {
                        if let Ok(event) = serde_json::from_str(&line) {
                            if send.send(event).is_err() {
                                return;
                            }
                        }
                    }
                    Err(_) => break,
                }
            }
            let _ = send.send(serde_json::json!({"event":"disconnected"}));
        });
        Ok(Self {
            child,
            input,
            events,
        })
    }
    pub fn send(&mut self, value: Value) -> Result<(), String> {
        writeln!(self.input, "{value}")
            .and_then(|_| self.input.flush())
            .map_err(|e| e.to_string())
    }
}
impl Drop for Agent {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
