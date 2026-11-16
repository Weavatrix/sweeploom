//! `curl` to api.osv.dev. The product does not link an HTTP client.

use std::io::{Read, Write};
use std::process::{Command, Stdio};

const MISSING: &str = "curl is not available, so SweepLoom cannot reach api.osv.dev";

pub(crate) fn post_json(url: &str, body: &str) -> Result<String, String> {
    exchange(
        &[
            "-fsS",
            "--max-time",
            "40",
            "-H",
            "Content-Type: application/json",
            "--data-binary",
            "@-",
            url,
        ],
        Some(body),
    )
}

pub(crate) fn get(url: &str) -> Result<String, String> {
    exchange(&["-fsS", "--max-time", "20", url], None)
}

fn exchange(args: &[&str], body: Option<&str>) -> Result<String, String> {
    let mut command = Command::new(curl_bin());
    command
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if body.is_some() {
        command.stdin(Stdio::piped());
    }
    let mut child = command.spawn().map_err(|_| MISSING.to_owned())?;
    if let Some(body) = body {
        let mut stdin = child.stdin.take().ok_or_else(|| MISSING.to_owned())?;
        stdin
            .write_all(body.as_bytes())
            .map_err(|error| error.to_string())?;
    }
    let mut stdout = child.stdout.take().ok_or_else(|| MISSING.to_owned())?;
    let mut stderr = child.stderr.take().ok_or_else(|| MISSING.to_owned())?;
    let out = std::thread::spawn(move || read_all(&mut stdout));
    let err = std::thread::spawn(move || read_all(&mut stderr));
    let status = child.wait().map_err(|error| error.to_string())?;
    let stdout = String::from_utf8_lossy(&out.join().unwrap_or_default()).into_owned();
    let stderr = String::from_utf8_lossy(&err.join().unwrap_or_default()).into_owned();
    if status.success() {
        Ok(stdout)
    } else {
        Err(stderr
            .lines()
            .next()
            .filter(|line| !line.is_empty())
            .unwrap_or("OSV request failed")
            .to_owned())
    }
}

fn read_all(reader: &mut impl Read) -> Vec<u8> {
    let mut buf = Vec::new();
    let _ = reader.read_to_end(&mut buf);
    buf
}

fn curl_bin() -> &'static str {
    if std::path::Path::new("/usr/bin/curl").is_file() {
        "/usr/bin/curl"
    } else {
        "curl"
    }
}
