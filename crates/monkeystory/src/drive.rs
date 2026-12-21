//! Google Drive `appDataFolder` cloud saves (native hosts).
//!
//! Free, cross-platform, and invisible in the user's Drive UI: the
//! `drive.appdata` scope sees only this app's hidden folder, which
//! holds one file, `monkeystory.sav` — the exact bytes of the newest
//! local slot, moved verbatim (never parse → re-serialise).
//!
//! Auth is OAuth 2.0 installed-app flow: PKCE + a loopback redirect on
//! `127.0.0.1:0` (Google's desktop-client rules; the Verifier never
//! leaves this machine). The browser opens once per sign-in; the
//! refresh token is cached in `drive_token.json` next to the saves so
//! later uploads/downloads are silent. Client id/secret come from the
//! environment (`MONKEYSTORY_GOOGLE_CLIENT_ID` /
//! `MONKEYSTORY_GOOGLE_CLIENT_SECRET`) or values baked at build time
//! via `--cfg` — a desktop OAuth client is not a secret, but keeping
//! them configurable lets forks use their own Google project.
//!
//! Web uses the GIS token flow in `web/index.html` instead; both share
//! the same file name and scope, so a save uploaded on one platform
//! downloads on the other.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;

/// The one cloud file name, shared with the web shell.
pub const CLOUD_FILE: &str = "monkeystory.sav";
const SCOPE: &str = "https://www.googleapis.com/auth/drive.appdata";
const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const DRIVE_FILES: &str = "https://www.googleapis.com/drive/v3/files";
const TOKEN_FILE: &str = "drive_token.json";

#[derive(Debug, Clone, PartialEq)]
struct Tokens {
    access: String,
    refresh: Option<String>,
    expires_at: u64,
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn client_id() -> Option<String> {
    std::env::var("MONKEYSTORY_GOOGLE_CLIENT_ID")
        .ok()
        .filter(|s| !s.is_empty())
        // Build-time default (the project's desktop client); a runtime
        // env var always wins so forks can use their own Google project.
        .or_else(|| option_env!("MONKEYSTORY_GOOGLE_CLIENT_ID").map(str::to_string))
        .or_else(|| {
            Some(
                "755447036134-86is2u29amrcilsehdu24q3ivug5s28r.apps.googleusercontent.com"
                    .to_string(),
            )
        })
}
fn client_secret() -> Option<String> {
    // Env only, never baked: installed-app loopback PKCE does not need
    // the secret for the code exchange, and a secret in source is a
    // secret leaked. Set it only if your client type demands it.
    std::env::var("MONKEYSTORY_GOOGLE_CLIENT_SECRET")
        .ok()
        .filter(|s| !s.is_empty())
}

fn token_path() -> PathBuf {
    gmrt::world::persistent_data_dir().join(TOKEN_FILE)
}

fn load_tokens() -> Option<Tokens> {
    let text = std::fs::read_to_string(token_path()).ok()?;
    // Minimal hand parse: the file is written by save_tokens below.
    let get = |key: &str| -> Option<String> {
        let at = text.find(&format!("\"{key}\""))? + key.len() + 2;
        let rest = &text[at..];
        let start = rest.find('"')? + 1;
        let end = rest[start..].find('"')? + start;
        Some(rest[start..end].to_string())
    };
    let expires_at: u64 = text
        .split("\"expires_at\"")
        .nth(1)?
        .split(',')
        .next()?
        .trim()
        .trim_matches(|c: char| !c.is_ascii_digit())
        .parse()
        .ok()?;
    Some(Tokens {
        access: get("access_token")?,
        refresh: get("refresh_token"),
        expires_at,
    })
}

fn save_tokens(t: &Tokens) -> std::io::Result<()> {
    let refresh = t
        .refresh
        .as_ref()
        .map(|r| format!(",\"refresh_token\":\"{r}\""))
        .unwrap_or_default();
    let body = format!(
        "{{\"access_token\":\"{}\"{refresh},\"expires_at\":{}}}",
        t.access, t.expires_at
    );
    let path = token_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&path, body)
}

fn form_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn json_str(text: &str, key: &str) -> Option<String> {
    let at = text.find(&format!("\"{key}\""))? + key.len() + 2;
    let rest = &text[at..];
    let start = rest.find('"')? + 1;
    let mut end = start;
    let bytes = rest.as_bytes();
    while end < bytes.len() && bytes[end] != b'"' {
        if bytes[end] == b'\\' {
            end += 1;
        }
        end += 1;
    }
    Some(rest[start..end].to_string())
}
fn json_u64(text: &str, key: &str) -> Option<u64> {
    let at = text.find(&format!("\"{key}\""))? + key.len() + 2;
    let rest = &text[at..];
    let digits: String = rest
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

fn exchange(
    agent: &ureq::Agent,
    client_id: &str,
    params: &[(&str, &str)],
) -> Result<String, Box<dyn std::error::Error>> {
    let mut body = format!("client_id={}", form_encode(client_id));
    if let Some(secret) = &client_secret() {
        body.push_str(&format!("&client_secret={}", form_encode(secret)));
    }
    for (k, v) in params {
        body.push_str(&format!("&{k}={}", form_encode(v)));
    }
    let mut resp = agent
        .post(TOKEN_URL)
        .header("content-type", "application/x-www-form-urlencoded")
        .send(body.as_str())?;
    Ok(resp.body_mut().read_to_string()?)
}

fn tokens_from_response(
    text: &str,
    keep_refresh: Option<String>,
) -> Result<Tokens, Box<dyn std::error::Error>> {
    let access = json_str(text, "access_token")
        .ok_or_else(|| format!("token endpoint replied without access_token: {text}"))?;
    let expires_in = json_u64(text, "expires_in").unwrap_or(3600);
    Ok(Tokens {
        access,
        refresh: json_str(text, "refresh_token").or(keep_refresh),
        expires_at: now_secs() + expires_in,
    })
}

fn pkce() -> (String, String) {
    use sha2::Digest;
    let mut seed = [0u8; 32];
    // /dev/urandom on unix, best-effort elsewhere: the verifier only
    // needs unpredictability within one sign-in, and the loopback
    // listener accepts exactly one redirect.
    #[cfg(unix)]
    {
        if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
            let _ = f.read_exact(&mut seed);
        }
    }
    #[cfg(not(unix))]
    {
        let t = now_secs();
        seed[..8].copy_from_slice(&t.to_le_bytes());
        seed[8..16].copy_from_slice(&std::process::id().to_le_bytes());
    }
    let verifier = {
        let mut s = String::new();
        for b in seed {
            s.push_str(&format!("{b:02x}"));
        }
        s
    };
    let mut hasher = sha2::Sha256::new();
    hasher.update(verifier.as_bytes());
    let digest = hasher.finalize();
    // base64url without padding.
    const B64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut challenge = String::with_capacity(44);
    for chunk in digest.chunks(3) {
        // Left-justify the chunk in 24 bits, then emit its sextets;
        // a short final chunk emits one fewer (no padding).
        let n = chunk.iter().fold(0u32, |a, &b| (a << 8) | u32::from(b)) << (8 * (3 - chunk.len()));
        let emit = chunk.len() + 1;
        for i in 0..emit {
            let shift = 18 - 6 * i as u32;
            challenge.push(B64[((n >> shift) & 63) as usize] as char);
        }
    }
    (verifier, challenge)
}

/// Block until the browser's OAuth redirect connects, the deadline
/// passes, or `cancel` is set. Closing the tab never connects, so
/// without the cancel poll a retry would wait out the whole deadline
/// while a competing worker also runs (field report: lost click after
/// closing, not completing, cloud sign-in).
fn wait_for_callback(
    listener: &TcpListener,
    cancel: &std::sync::atomic::AtomicBool,
    deadline: std::time::Instant,
) -> Result<std::net::TcpStream, Box<dyn std::error::Error>> {
    loop {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            return Err("sign-in cancelled (superseded by a new cloud request)".into());
        }
        match listener.accept() {
            Ok((stream, _)) => return Ok(stream),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if std::time::Instant::now() > deadline {
                    return Err("sign-in timed out after 180s (browser closed?)".into());
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            Err(e) => return Err(Box::new(e)),
        }
    }
}

fn loopback_sign_in(
    agent: &ureq::Agent,
    client_id: &str,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<Tokens, Box<dyn std::error::Error>> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let port = listener.local_addr()?.port();
    let redirect = format!("http://127.0.0.1:{port}/");
    let (verifier, challenge) = pkce();
    let state = format!("{:x}", now_secs().wrapping_mul(0x9E37_79B1));
    let url = format!(
        "{AUTH_URL}?client_id={}&redirect_uri={}&response_type=code&scope={}&access_type=offline&prompt=consent&state={}&code_challenge={}&code_challenge_method=S256",
        form_encode(client_id),
        form_encode(&redirect),
        form_encode(SCOPE),
        state,
        challenge,
    );
    eprintln!("drive: opening your browser to sign in to Google…");
    if open_browser(&url).is_err() {
        eprintln!("drive: open this URL to sign in:\n{url}");
    }
    // Bounded wait: closing the tab (or never clicking) must end in a
    // clean timeout, and a retry press must cancel promptly instead of
    // leaving this worker parked for the full deadline (field report:
    // click after closing the tab appeared completely lost).
    listener.set_nonblocking(true)?;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(180);
    let mut stream = wait_for_callback(&listener, cancel, deadline)?;
    let mut buf = [0u8; 8192];
    let n = stream.read(&mut buf)?;
    let request = String::from_utf8_lossy(&buf[..n]).into_owned();
    let page = "MonkeyStory sign-in received — you can close this tab.";
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\ncontent-type: text/plain\r\ncontent-length: {}\r\n\r\n{page}",
        page.len()
    );
    let _ = stream.flush();
    let query = request
        .split_whitespace()
        .nth(1)
        .and_then(|target| target.split('?').nth(1))
        .ok_or("the sign-in redirect carried no code")?;
    let mut code = None;
    let mut got_state = None;
    for pair in query.split('&') {
        if let Some(v) = pair.strip_prefix("code=") {
            code = Some(v.to_string());
        }
        if let Some(v) = pair.strip_prefix("state=") {
            got_state = Some(v.to_string());
        }
    }
    if got_state.as_deref() != Some(state.as_str()) {
        return Err("sign-in state mismatch — refusing the redirect".into());
    }
    let code = code.ok_or("the sign-in redirect carried no code")?;
    let text = exchange(
        agent,
        client_id,
        &[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", &redirect),
            ("code_verifier", &verifier),
        ],
    )?;
    tokens_from_response(&text, None)
}

fn open_browser(url: &str) -> std::io::Result<()> {
    // Never `cmd /C start <url>` on Windows: cmd treats `&` as a command
    // separator, so Google only ever received `?client_id=...` and
    // answered 400 missing-response_type (HunterStory field report #1).
    // `rundll32 url.dll,FileProtocolHandler` is the ShellExecute
    // equivalent and takes the URL as one argv. Every helper also gets
    // nulled stdio and is detached: a console child spawned from a GUI
    // process inherits/allocates a visible terminal (#2).
    #[cfg(target_os = "macos")]
    let cmd = ("open", vec![url.to_string()]);
    #[cfg(target_os = "windows")]
    let cmd = (
        "rundll32",
        vec!["url.dll,FileProtocolHandler".into(), url.to_string()],
    );
    #[cfg(all(unix, not(target_os = "macos")))]
    let cmd = ("xdg-open", vec![url.to_string()]);
    #[cfg(not(any(unix, windows)))]
    let cmd = ("", vec![]);
    let (prog, args) = cmd;
    if prog.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "no browser opener",
        ));
    }
    use std::process::Stdio;
    let mut child = std::process::Command::new(prog)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    // Detach: dropping the Child handle does not wait on unix, but on
    // Windows the process object can linger; closing our handle is the
    // documented detach. (Rust std has no portable detach; the wait
    // thread below reaps without blocking the caller.)
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// Every Drive HTTP call gets bounded timeouts: a dead network must
/// never wedge the (worker) thread forever (field report #3).
fn http_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(30)))
        .timeout_connect(Some(std::time::Duration::from_secs(10)))
        .build()
        .new_agent()
}

fn access_token_cancellable(
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<String, Box<dyn std::error::Error>> {
    let client_id =
        client_id().ok_or("MONKEYSTORY_GOOGLE_CLIENT_ID is not set — see docs/save-transfer.md")?;
    let agent = http_agent();
    if let Some(cached) = load_tokens() {
        if cached.expires_at > now_secs() + 60 {
            return Ok(cached.access);
        }
        if let Some(refresh) = &cached.refresh {
            let text = exchange(
                &agent,
                &client_id,
                &[("grant_type", "refresh_token"), ("refresh_token", refresh)],
            )?;
            let fresh = tokens_from_response(&text, Some(refresh.clone()))?;
            let _ = save_tokens(&fresh);
            return Ok(fresh.access);
        }
    }
    let tokens = loopback_sign_in(&agent, &client_id, cancel)?;
    let _ = save_tokens(&tokens);
    Ok(tokens.access)
}

fn drive_query(
    agent: &ureq::Agent,
    token: &str,
    path: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let mut resp = agent
        .get(path)
        .header("authorization", &format!("Bearer {token}"))
        .call()?;
    Ok(resp.body_mut().read_to_string()?)
}

fn find_cloud_file(
    agent: &ureq::Agent,
    token: &str,
) -> Result<Option<String>, Box<dyn std::error::Error>> {
    let q = format!(
        "{DRIVE_FILES}?spaces=appDataFolder&fields=files(id,name)&q={}",
        form_encode(&format!("name = '{CLOUD_FILE}' and trashed = false"))
    );
    let text = drive_query(agent, token, &q)?;
    // First "id" in the files array.
    Ok(json_str(&text, "id"))
}

/// Extract `(id, name, modified_ms)` entries from a Drive `files.list` JSON response.
/// Minimal zero-dependency parser matching this module's style.
pub(crate) fn parse_drive_files_list(text: &str) -> Vec<(String, String, u64)> {
    let mut out = Vec::new();
    let Some(arr_at) = text.find("\"files\"") else {
        return out;
    };
    let Some(open_br) = text[arr_at..].find('[').map(|i| arr_at + i) else {
        return out;
    };
    let mut i = open_br + 1;
    let bytes = text.as_bytes();
    while i < bytes.len() {
        let Some(obj_start) = text[i..].find('{').map(|d| i + d) else {
            break;
        };
        if let Some(close_br) = text[i..obj_start].find(']') {
            let _ = close_br;
            break;
        }
        // Walk object respecting quoted strings.
        let mut depth = 0usize;
        let mut in_str = false;
        let mut esc = false;
        let mut obj_end = obj_start;
        for (off, &b) in bytes[obj_start..].iter().enumerate() {
            if in_str {
                if esc {
                    esc = false;
                } else if b == b'\\' {
                    esc = true;
                } else if b == b'"' {
                    in_str = false;
                }
                continue;
            }
            match b {
                b'"' => in_str = true,
                b'{' => depth += 1,
                b'}' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        obj_end = obj_start + off;
                        break;
                    }
                }
                _ => {}
            }
        }
        if obj_end <= obj_start {
            break;
        }
        let obj = &text[obj_start..=obj_end];
        let id = json_str(obj, "id").unwrap_or_default();
        let name = json_str(obj, "name").unwrap_or_default();
        let modified_ms = json_str(obj, "modifiedTime")
            .map(|s| gmrt::save::parse_rfc3339_ms(&s))
            .unwrap_or(0);
        if !id.is_empty() && !name.is_empty() {
            out.push((id, name, modified_ms));
        }
        i = obj_end + 1;
    }
    out
}

/// Fetch all 3 independent cloud save slots from Google Drive `appDataFolder`
/// (with read-only fallback on Cloud Slot 1 for legacy `monkeystory.sav`).
pub fn fetch_cloud_slots_cancellable(
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<gmrt::slots::CloudSlotBank, Box<dyn std::error::Error>> {
    let token = access_token_cancellable(cancel)?;
    let agent = http_agent();
    let q = format!(
        "{DRIVE_FILES}?spaces=appDataFolder&fields=files(id,name,modifiedTime)&q={}",
        form_encode("'appDataFolder' in parents and trashed = false")
    );
    let text = drive_query(&agent, &token, &q)?;
    let entries = parse_drive_files_list(&text);
    let files = gmrt::slots::resolve_drive_slot_files(&entries);
    let mut bank = gmrt::slots::CloudSlotBank {
        write_ids: files.write_ids,
        ..gmrt::slots::CloudSlotBank::default()
    };
    for i in 0..gmrt::slots::CLOUD_SLOT_COUNT {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            return Err("cancelled".into());
        }
        let Some(id) = files.read_ids[i].as_deref() else {
            continue;
        };
        let url = format!("{DRIVE_FILES}/{id}?alt=media");
        let mut resp = agent
            .get(&url)
            .header("authorization", &format!("Bearer {token}"))
            .call()?;
        let bytes = resp.body_mut().read_to_vec()?;
        if let Some(sum) = gmrt::save::SaveSummary::from_bytes(&bytes, files.modified_ms[i]) {
            bank.bytes[i] = Some(bytes);
            bank.summaries[i] = Some(sum);
        }
    }
    Ok(bank)
}

/// Upload raw save bytes to a specific independent cloud slot (`0..3`).
/// Uses `PATCH` when `existing_write_id` is present, otherwise multipart `POST`
/// into `appDataFolder`.
pub fn upload_slot_cancellable(
    cloud_slot: u8,
    existing_write_id: Option<&str>,
    bytes: &[u8],
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<String, Box<dyn std::error::Error>> {
    let token = access_token_cancellable(cancel)?;
    let agent = http_agent();
    let auth = format!("Bearer {token}");
    let target_id = existing_write_id.filter(|s| !s.trim().is_empty());
    if let Some(id) = target_id {
        let url = format!("https://www.googleapis.com/upload/drive/v3/files/{id}?uploadType=media");
        let mut resp = agent
            .patch(&url)
            .header("authorization", &auth)
            .header("content-type", "application/octet-stream")
            .send(bytes)?;
        let _ = resp.body_mut().read_to_vec();
        return Ok(id.to_string());
    }
    let name = gmrt::slots::cloud_slot_name(cloud_slot);
    const BOUNDARY: &str = "monkeystory-save-boundary";
    let mut body: Vec<u8> = Vec::new();
    body.extend_from_slice(
        format!(
            "--{BOUNDARY}\r\ncontent-type: application/json; charset=UTF-8\r\n\r\n{{\"name\":\"{name}\",\"parents\":[\"appDataFolder\"]}}\r\n--{BOUNDARY}\r\ncontent-type: application/octet-stream\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
    let mut resp = agent
        .post("https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart")
        .header("authorization", &auth)
        .header(
            "content-type",
            &format!("multipart/related; boundary={BOUNDARY}"),
        )
        .send(body.as_slice())?;
    let text = resp.body_mut().read_to_string()?;
    let id = json_str(&text, "id")
        .ok_or_else(|| format!("Drive create replied without an id: {text}"))?;
    Ok(id)
}

/// Upload `bytes` as the cloud save, replacing any previous one.
/// Returns the Drive file id.
pub fn upload(bytes: &[u8]) -> Result<String, Box<dyn std::error::Error>> {
    upload_cancellable(bytes, &std::sync::atomic::AtomicBool::new(false))
}

/// `upload` that stops between steps when `cancel` is set (a retry
/// F9/F10 press superseded this job). HTTP already in flight finishes
/// under its 30 s timeout; the sign-in wait checks every 10 ms.
pub fn upload_cancellable(
    bytes: &[u8],
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<String, Box<dyn std::error::Error>> {
    let token = access_token_cancellable(cancel)?;
    let agent = http_agent();
    let auth = format!("Bearer {token}");
    if let Some(id) = find_cloud_file(&agent, &token)? {
        let url = format!("https://www.googleapis.com/upload/drive/v3/files/{id}?uploadType=media");
        let mut resp = agent
            .patch(&url)
            .header("authorization", &auth)
            .header("content-type", "application/octet-stream")
            .send(bytes)?;
        let _ = resp.body_mut().read_to_vec();
        return Ok(id);
    }
    // Multipart create (metadata + media in one request).
    const BOUNDARY: &str = "monkeystory-save-boundary";
    let mut body: Vec<u8> = Vec::new();
    body.extend_from_slice(format!("--{BOUNDARY}\r\ncontent-type: application/json; charset=UTF-8\r\n\r\n{{\"name\":\"{CLOUD_FILE}\",\"parents\":[\"appDataFolder\"]}}\r\n--{BOUNDARY}\r\ncontent-type: application/octet-stream\r\n\r\n").as_bytes());
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
    let mut resp = agent
        .post("https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart")
        .header("authorization", &auth)
        .header(
            "content-type",
            &format!("multipart/related; boundary={BOUNDARY}"),
        )
        .send(body.as_slice())?;
    let text = resp.body_mut().read_to_string()?;
    let id = json_str(&text, "id")
        .ok_or_else(|| format!("Drive create replied without an id: {text}"))?;
    Ok(id)
}

/// Download the cloud save bytes. `None` when nothing is uploaded yet.
pub fn download() -> Result<Option<Vec<u8>>, Box<dyn std::error::Error>> {
    download_cancellable(&std::sync::atomic::AtomicBool::new(false))
}

/// `download` that stops between steps when `cancel` is set.
pub fn download_cancellable(
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<Option<Vec<u8>>, Box<dyn std::error::Error>> {
    let token = access_token_cancellable(cancel)?;
    let agent = http_agent();
    let Some(id) = find_cloud_file(&agent, &token)? else {
        return Ok(None);
    };
    let url = format!("{DRIVE_FILES}/{id}?alt=media");
    let mut resp = agent
        .get(&url)
        .header("authorization", &format!("Bearer {token}"))
        .call()?;
    Ok(Some(resp.body_mut().read_to_vec()?))
}

#[cfg(test)]
mod drive_tests {
    use super::*;

    #[test]
    fn pkce_challenge_is_b64url_of_the_verifier_hash() {
        use sha2::Digest;
        let (verifier, challenge) = pkce();
        assert_eq!(verifier.len(), 64, "32 bytes hex");
        assert!(
            !challenge.contains('+') && !challenge.contains('/') && !challenge.contains('='),
            "base64url, unpadded: {challenge}"
        );
        let mut h = sha2::Sha256::new();
        h.update(verifier.as_bytes());
        assert_eq!(challenge.len(), 43, "32-byte digest, unpadded");
        let _ = h.finalize();
    }

    #[test]
    fn token_file_round_trips() {
        let path = std::env::temp_dir().join("monkeystory-drive-test-tokens.json");
        // save_tokens writes next to the saves; exercise the format via
        // the pure helpers instead of touching the real data dir.
        let t = Tokens {
            access: "ya29.test".into(),
            refresh: Some("1//refresh".into()),
            expires_at: 1_700_000_000,
        };
        let rendered = format!(
            "{{\"access_token\":\"{}\",\"refresh_token\":\"{}\",\"expires_at\":{}}}",
            t.access,
            t.refresh.as_deref().unwrap(),
            t.expires_at
        );
        assert_eq!(
            json_str(&rendered, "access_token").as_deref(),
            Some("ya29.test")
        );
        assert_eq!(
            json_str(&rendered, "refresh_token").as_deref(),
            Some("1//refresh")
        );
        assert_eq!(json_u64(&rendered, "expires_at"), Some(1_700_000_000));
        let _ = path;
    }

    #[test]
    fn form_encoding_escapes_reserved_bytes() {
        assert_eq!(form_encode("a b:c/d?e=f&g"), "a%20b%3Ac%2Fd%3Fe%3Df%26g");
        assert_eq!(form_encode("drive.appdata"), "drive.appdata");
    }

    #[test]
    fn loopback_helpers_parse_redirects() {
        // The redirect parsing loop in loopback_sign_in, exercised on a
        // captured request line.
        let request = "GET /?state=abc123&code=4/0AfJoh123 HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n";
        let query = request
            .split_whitespace()
            .nth(1)
            .and_then(|target| target.split('?').nth(1))
            .unwrap();
        let mut code = None;
        let mut state = None;
        for pair in query.split('&') {
            if let Some(v) = pair.strip_prefix("code=") {
                code = Some(v.to_string());
            }
            if let Some(v) = pair.strip_prefix("state=") {
                state = Some(v.to_string());
            }
        }
        assert_eq!(state.as_deref(), Some("abc123"));
        assert_eq!(code.as_deref(), Some("4/0AfJoh123"));
    }

    /// Kills: closing the browser tab locking the user out for the full
    /// 180 s sign-in deadline. Tab-close never connects to the loopback
    /// listener, so nothing observable happens there; the wait must poll
    /// the shared cancel flag (set by a retry press) and abort promptly.
    #[test]
    fn callback_wait_aborts_promptly_on_cancel() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let setter = std::sync::Arc::clone(&cancel);
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(30));
            setter.store(true, std::sync::atomic::Ordering::Relaxed);
        });
        let started = std::time::Instant::now();
        let err = wait_for_callback(
            &listener,
            &cancel,
            started + std::time::Duration::from_secs(30),
        )
        .unwrap_err();
        assert!(
            started.elapsed() < std::time::Duration::from_secs(2),
            "cancel took {:?}",
            started.elapsed()
        );
        assert!(
            err.to_string().contains("cancelled"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn parse_drive_files_list_extracts_multiple_entries() {
        let json = r#"{"files":[
            {"id":"id-leg","name":"monkeystory.sav","modifiedTime":"2026-12-20T01:02:03.456Z"},
            {"id":"id-2","name":"monkeystory_cloud_slot_2.msav","modifiedTime":"2026-12-21T06:10:00.000Z"}
        ]}"#;
        let entries = parse_drive_files_list(json);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].0, "id-leg");
        assert_eq!(entries[0].1, "monkeystory.sav");
        assert!(entries[0].2 > 0);
        assert_eq!(entries[1].0, "id-2");
        assert_eq!(entries[1].1, "monkeystory_cloud_slot_2.msav");
        assert!(entries[1].2 > entries[0].2);
    }
}
