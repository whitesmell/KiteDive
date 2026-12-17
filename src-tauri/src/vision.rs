//! Vision may keep returning E5RT errors until its process exits. Keep the
//! model warm across reads but discard that process on timeout or OCR failure.
use serde_json::{json, Value};
use std::{
    io::{self, BufRead, BufReader, Write},
    process::{Child, Command, Stdio},
    sync::{mpsc, Mutex},
    time::{Duration, Instant},
};

// Never dispatch an operation supplied on stdin. This mode does no capture,
// application startup, or input posting.
pub fn worker() {
    for line in io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(mut frame) = serde_json::from_str::<Value>(&line) else { break };
        if !frame["image"].is_string() { break }
        frame["op"] = json!("recognizeFrame");
        let answer = crate::platform::call(frame)
            .unwrap_or_else(|reason| json!({"ocrError":reason}));
        if writeln!(io::stdout(), "{answer}").is_err() { break }
    }
}

struct Reader {
    child: Child,
    requests: mpsc::Sender<Value>,
    replies: mpsc::Receiver<Value>,
}
impl Drop for Reader {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Reader {
    fn start() -> io::Result<Self> {
        let mut child = Command::new(std::env::current_exe()?)
            .arg("--music-vision")
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null())
            .spawn()?;
        let mut input = child.stdin.take().unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let (requests, rx) = mpsc::channel::<Value>();
        let (tx, replies) = mpsc::channel::<Value>();
        std::thread::spawn(move || {
            for frame in rx {
                let mut line = String::new();
                if writeln!(input, "{frame}").is_err() || output.read_line(&mut line).is_err() {
                    break;
                }
                let Ok(answer) = serde_json::from_str(&line) else { break };
                if tx.send(answer).is_err() { break }
            }
        });
        Ok(Self { child, requests, replies })
    }
}

static READER: Mutex<Option<Reader>> = Mutex::new(None);

pub fn recognize(request: Value) -> Result<Value, String> {
    let epoch = request["epoch"].as_u64().ok_or("缺少任务编号")?;
    let mut slot = READER.lock().map_err(|_| "识别服务不可用")?;
    crate::valid(epoch)?;
    let start = Instant::now();
    let frame = crate::platform::call(request)?;
    crate::valid(epoch)?;
    if slot.is_none() {
        *slot = Some(Reader::start().map_err(|_| "无法启动本机识别服务")?);
    }
    let reader = slot.as_ref().unwrap();
    if reader.requests.send(frame).is_ok() {
        while start.elapsed() < Duration::from_secs(50) && crate::od_live(epoch) {
            match reader.replies.recv_timeout(Duration::from_millis(100)) {
                Ok(answer) => {
                    crate::valid(epoch)?;
                    if answer.get("ocrError").is_some() {
                        *slot = None;
                    } else if start.elapsed() > Duration::from_secs(3) {
                        // Model initialization can be slow. The next observation
                        // must use a fresh frame even if this one matched.
                        return Ok(json!({"stale":true}));
                    }
                    return Ok(answer);
                }
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => break,
            }
        }
    }
    *slot = None;
    crate::valid(epoch)?;
    Ok(json!({"ocrError":"识别进程中断或超时"}))
}
