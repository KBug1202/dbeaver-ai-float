use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const CTL_FILE: &str = "float-ctl.json";

#[derive(Debug, Serialize, Deserialize)]
struct CtlInfo {
    port: u16,
    token: String,
}

/// If an existing instance is running, send `CMD <mode> <token>` and return true.
pub fn try_send_command(base_dir: &Path, mode: &str) -> bool {
    let path = base_dir.join(CTL_FILE);
    let Ok(raw) = fs::read_to_string(&path) else {
        return false;
    };
    let Ok(info) = serde_json::from_str::<CtlInfo>(&raw) else {
        return false;
    };
    let addr = format!("127.0.0.1:{}", info.port);
    let Ok(mut stream) = TcpStream::connect_timeout(
        &addr.parse().unwrap(),
        Duration::from_millis(350),
    ) else {
        return false;
    };
    let _ = stream.set_write_timeout(Some(Duration::from_millis(350)));
    let _ = writeln!(stream, "CMD {} {}", mode, info.token);
    let _ = stream.flush();
    true
}

/// Start a tiny loopback listener so `agy-float --toggle` / `--ghost` wakes/switches this instance.
pub fn start_ctl_listener<F>(base_dir: &Path, on_cmd: F)
where
    F: Fn(String) + Send + 'static,
{
    let Ok(listener) = TcpListener::bind("127.0.0.1:0") else {
        return;
    };
    let Ok(addr) = listener.local_addr() else {
        return;
    };
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let token = format!("{}-{}", std::process::id(), nanos);
    let info = CtlInfo {
        port: addr.port(),
        token: token.clone(),
    };
    let _ = fs::create_dir_all(base_dir);
    if let Ok(json) = serde_json::to_string(&info) {
        let _ = fs::write(base_dir.join(CTL_FILE), json);
    }

    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream);
            let mut line = String::new();
            if reader.read_line(&mut line).is_ok() {
                let parts: Vec<&str> = line.trim().split_whitespace().collect();
                if parts.len() == 3 && parts[0] == "CMD" && parts[2] == token {
                    on_cmd(parts[1].to_string());
                }
            }
        }
    });
}
