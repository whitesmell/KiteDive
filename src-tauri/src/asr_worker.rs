use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

const MAX_PCM_BYTES: usize = 16_000 * 20 * 2;
const FAILURE_MSG: &str = "离线识别失败，请检查本机模型文件。";

struct DaemonProcess {
    binary: PathBuf,
    model_dir: PathBuf,
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
}

impl DaemonProcess {
    fn spawn(binary: &Path, model_dir: &Path) -> Result<Self, String> {
        let mut child = Command::new(binary)
            .arg("--daemon")
            .arg(model_dir.join("model.int8.onnx"))
            .arg(model_dir.join("tokens.txt"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| FAILURE_MSG.to_owned())?;

        let stdin = child.stdin.take().ok_or_else(|| FAILURE_MSG.to_owned())?;
        let stdout = child.stdout.take().ok_or_else(|| FAILURE_MSG.to_owned())?;

        Ok(Self {
            binary: binary.to_path_buf(),
            model_dir: model_dir.to_path_buf(),
            child,
            stdin: Some(stdin),
            stdout: BufReader::new(stdout),
        })
    }

    fn matches(&self, binary: &Path, model_dir: &Path) -> bool {
        self.binary == binary && self.model_dir == model_dir
    }

    fn is_exited(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(Some(_)) | Err(_))
    }

    fn transcribe_once(&mut self, pcm: &[u8]) -> Result<String, ()> {
        if self.is_exited() {
            return Err(());
        }
        let len_bytes = u32::try_from(pcm.len()).map_err(|_| ())?.to_le_bytes();
        let stdin = self.stdin.as_mut().ok_or(())?;
        stdin.write_all(&len_bytes).map_err(|_| ())?;
        stdin.write_all(pcm).map_err(|_| ())?;
        stdin.flush().map_err(|_| ())?;

        let mut line = String::new();
        let n = self.stdout.read_line(&mut line).map_err(|_| ())?;
        if n == 0 {
            return Err(());
        }
        Ok(line.trim().to_owned())
    }

    fn shutdown(mut self) {
        self.terminate();
    }

    fn terminate(&mut self) {
        if let Some(mut stdin) = self.stdin.take() {
            let _ = stdin.write_all(&0u32.to_le_bytes());
            let _ = stdin.flush();
            drop(stdin);
        }
        let deadline = Instant::now() + Duration::from_millis(200);
        loop {
            match self.child.try_wait() {
                Ok(Some(_)) | Err(_) => return,
                Ok(None) if Instant::now() >= deadline => break,
                Ok(None) => thread::sleep(Duration::from_millis(5)),
            }
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for DaemonProcess {
    fn drop(&mut self) {
        self.terminate();
    }
}

static DAEMON: Mutex<Option<DaemonProcess>> = Mutex::new(None);

pub fn transcribe_pcm(binary: &Path, model_dir: &Path, pcm: &[u8]) -> Result<String, String> {
    if pcm.is_empty() || pcm.len() > MAX_PCM_BYTES || pcm.len() % 2 != 0 {
        return Err("音频长度无效".into());
    }

    let mut guard = DAEMON.lock().unwrap_or_else(|e| e.into_inner());

    if let Some(existing) = guard.as_ref() {
        if !existing.matches(binary, model_dir) {
            if let Some(old) = guard.take() {
                old.shutdown();
            }
        }
    }

    // Attempt 0: use existing daemon or spawn a fresh one.
    // Attempt 1 (restart once): if pipe broke or daemon crashed, drop dead process and retry once.
    for attempt in 0..2 {
        if guard.is_none() {
            match DaemonProcess::spawn(binary, model_dir) {
                Ok(proc) => *guard = Some(proc),
                Err(_) => return Err(FAILURE_MSG.into()),
            }
        }

        if let Some(proc) = guard.as_mut() {
            if let Ok(text) = proc.transcribe_once(pcm) {
                return Ok(text);
            }
        }

        // Cleanly drop and reap dead process before retrying once or failing.
        if let Some(dead) = guard.take() {
            dead.shutdown();
        }
        if attempt == 1 {
            break;
        }
    }

    Err(FAILURE_MSG.into())
}

pub fn shutdown_daemon() {
    let mut guard = DAEMON.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(proc) = guard.take() {
        proc.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_LOCK: Mutex<()> = Mutex::new(());
    static NEXT_ID: AtomicU64 = AtomicU64::new(1);

    fn write_mock_daemon(script_body: &str) -> PathBuf {
        let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "kitedive-mock-asr-{}-{id}.py",
            std::process::id()
        ));
        let content = format!("#!/usr/bin/env python3\n{script_body}");
        fs::write(&path, content).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    #[test]
    fn rejects_invalid_pcm_lengths() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dummy = Path::new("/nonexistent/KiteDiveASR");
        let model_dir = Path::new("/nonexistent/sensevoice");

        assert!(transcribe_pcm(dummy, model_dir, &[]).is_err());
        assert!(transcribe_pcm(dummy, model_dir, &[0u8; 3]).is_err());
        let too_large = vec![0u8; MAX_PCM_BYTES + 2];
        assert!(transcribe_pcm(dummy, model_dir, &too_large).is_err());
    }

    #[test]
    fn reuses_single_daemon_pid_across_multiple_utterances() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        shutdown_daemon();

        let script = write_mock_daemon(
            r#"import os, struct, sys
assert len(sys.argv) == 4 and sys.argv[1] == "--daemon", sys.argv
stdin = sys.stdin.buffer
while True:
    hdr = stdin.read(4)
    if len(hdr) < 4:
        break
    (n,) = struct.unpack("<I", hdr)
    if n == 0:
        break
    data = stdin.read(n)
    if len(data) < n:
        break
    sys.stdout.write(f"pid={os.getpid()} len={n}\n")
    sys.stdout.flush()
"#,
        );
        let model_dir = std::env::temp_dir();

        let out1 = transcribe_pcm(&script, &model_dir, &[1u8, 2, 3, 4]).unwrap();
        let out2 = transcribe_pcm(&script, &model_dir, &[5u8, 6, 7, 8, 9, 10]).unwrap();

        let pid1 = out1.split_whitespace().next().unwrap();
        let pid2 = out2.split_whitespace().next().unwrap();
        assert_eq!(pid1, pid2, "expected single persistent PID, got {out1} vs {out2}");
        assert!(out1.contains("len=4"), "{out1}");
        assert!(out2.contains("len=6"), "{out2}");

        shutdown_daemon();
        let _ = fs::remove_file(&script);
    }

    #[test]
    fn recovers_once_when_daemon_crashes_unexpectedly() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        shutdown_daemon();

        let marker = std::env::temp_dir().join(format!(
            "kitedive-mock-asr-crash-{}-{}.flag",
            std::process::id(),
            NEXT_ID.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_file(&marker);

        // First spawned daemon answers utterance 1, then crashes immediately on utterance 2.
        // Second spawned daemon answers normally.
        let script = write_mock_daemon(&format!(
            r#"import os, struct, sys
marker = {marker:?}
first_run = not os.path.exists(marker)
if first_run:
    with open(marker, "w") as f:
        f.write("1")
stdin = sys.stdin.buffer
count = 0
while True:
    hdr = stdin.read(4)
    if len(hdr) < 4:
        break
    (n,) = struct.unpack("<I", hdr)
    if n == 0:
        break
    data = stdin.read(n)
    if len(data) < n:
        break
    count += 1
    if first_run and count == 2:
        os._exit(1)
    sys.stdout.write(f"pid={{os.getpid()}} count={{count}}\n")
    sys.stdout.flush()
"#,
            marker = marker.to_string_lossy()
        ));
        let model_dir = std::env::temp_dir();

        let out1 = transcribe_pcm(&script, &model_dir, &[0u8; 4]).unwrap();
        let out2 = transcribe_pcm(&script, &model_dir, &[0u8; 4]).unwrap();

        let pid1 = out1.split_whitespace().next().unwrap();
        let pid2 = out2.split_whitespace().next().unwrap();
        assert_ne!(pid1, pid2, "expected fresh daemon PID after crash recovery: {out1} vs {out2}");
        assert!(out2.contains("count=1"), "expected restarted daemon to handle utterance: {out2}");

        shutdown_daemon();
        let _ = fs::remove_file(&script);
        let _ = fs::remove_file(&marker);
    }

    #[test]
    fn hard_failure_returns_err_without_cloud_escalation() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        shutdown_daemon();

        let script = write_mock_daemon(
            r#"import sys
sys.exit(2)
"#,
        );
        let model_dir = std::env::temp_dir();

        let err = transcribe_pcm(&script, &model_dir, &[0u8; 4]).unwrap_err();
        assert_eq!(err, FAILURE_MSG);

        shutdown_daemon();
        let _ = fs::remove_file(&script);
    }
}
