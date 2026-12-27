use chrono::Utc;
use serde::Serialize;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio::time::timeout;

const MAX_UPLOAD_BYTES: usize = 64 * 1024 * 1024; // 64 MB
const HEADER_READ_TIMEOUT: Duration = Duration::from_secs(15);
const BODY_READ_TIMEOUT: Duration = Duration::from_secs(120);
const WRITE_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanReceivedEntry {
    pub file_name: String,
    pub path: String,
    pub size_bytes: u64,
    pub received_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanTransferStatus {
    pub running: bool,
    pub url: Option<String>,
    pub ip: Option<String>,
    pub port: Option<u16>,
    pub received: Vec<LanReceivedEntry>,
}

struct RunningServer {
    url: String,
    ip: String,
    port: u16,
    shutdown_tx: Option<oneshot::Sender<()>>,
}

pub struct LanTransferServer {
    inner: Mutex<Option<RunningServer>>,
    received: Arc<Mutex<Vec<LanReceivedEntry>>>,
}

impl LanTransferServer {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(None),
            received: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn status(&self) -> LanTransferStatus {
        let guard = self.inner.lock().unwrap();
        let rec = self.received.lock().unwrap().clone();
        match guard.as_ref() {
            Some(s) => LanTransferStatus {
                running: true,
                url: Some(s.url.clone()),
                ip: Some(s.ip.clone()),
                port: Some(s.port),
                received: rec,
            },
            None => LanTransferStatus {
                running: false,
                url: None,
                ip: None,
                port: None,
                received: rec,
            },
        }
    }

    pub async fn start(&self, app: AppHandle) -> Result<LanTransferStatus, String> {
        {
            let guard = self.inner.lock().unwrap();
            if guard.is_some() {
                return Ok(self.status_locked(guard.as_ref()));
            }
        }

        // Prefer fixed memorable port 18421, fallback to any free OS port
        let listener = match TcpListener::bind(("0.0.0.0", 18421)).await {
            Ok(l) => l,
            Err(_) => TcpListener::bind(("0.0.0.0", 0))
                .await
                .map_err(|e| format!("启动局域网接收服务失败: {}", e))?,
        };

        let port = listener
            .local_addr()
            .map_err(|e| format!("无法获取监听端口: {}", e))?
            .port();
        let ip = detect_lan_ipv4().to_string();
        let url = format!("http://{}:{}", ip, port);

        let (tx, mut rx) = oneshot::channel::<()>();
        let received_ref = Arc::clone(&self.received);
        let save_dir = std::env::temp_dir().join("copytool_lan");
        let _ = std::fs::create_dir_all(&save_dir);
        cleanup_old_lan_files(&save_dir, Duration::from_secs(24 * 3600));

        tauri::async_runtime::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut rx => {
                        break;
                    }
                    accept_res = listener.accept() => {
                        if let Ok((stream, _peer)) = accept_res {
                            let app_c = app.clone();
                            let rec_c = Arc::clone(&received_ref);
                            let dir_c = save_dir.clone();
                            tauri::async_runtime::spawn(async move {
                                let _ = handle_connection(stream, app_c, rec_c, dir_c).await;
                            });
                        }
                    }
                }
            }
        });

        let mut guard = self.inner.lock().unwrap();
        *guard = Some(RunningServer {
            url,
            ip,
            port,
            shutdown_tx: Some(tx),
        });
        Ok(self.status_locked(guard.as_ref()))
    }

    pub fn stop(&self) -> LanTransferStatus {
        let mut guard = self.inner.lock().unwrap();
        if let Some(mut srv) = guard.take() {
            if let Some(tx) = srv.shutdown_tx.take() {
                let _ = tx.send(());
            }
        }
        self.status_locked(None)
    }

    fn status_locked(&self, srv: Option<&RunningServer>) -> LanTransferStatus {
        let rec = self.received.lock().unwrap().clone();
        match srv {
            Some(s) => LanTransferStatus {
                running: true,
                url: Some(s.url.clone()),
                ip: Some(s.ip.clone()),
                port: Some(s.port),
                received: rec,
            },
            None => LanTransferStatus {
                running: false,
                url: None,
                ip: None,
                port: None,
                received: rec,
            },
        }
    }
}

fn is_virtual_or_vpn_ip(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    // Loopback, unspecified, link-local APIPA
    if ip.is_loopback() || ip.is_unspecified() || ip.is_link_local() {
        return true;
    }
    // RFC 2544 benchmark / Clash & Mihomo TUN virtual subnet (198.18.0.0/15)
    if o[0] == 198 && (o[1] == 18 || o[1] == 19) {
        return true;
    }
    // CGNAT / Tailscale / WireGuard virtual range (100.64.0.0/10)
    if o[0] == 100 && (o[1] & 0b1100_0000) == 64 {
        return true;
    }
    false
}

fn is_rfc1918_lan(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    (o[0] == 192 && o[1] == 168)
        || o[0] == 10
        || (o[0] == 172 && (16..=31).contains(&o[1]))
}

#[cfg(windows)]
fn detect_windows_physical_lan_ipv4() -> Option<Ipv4Addr> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let output = std::process::Command::new("ipconfig")
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);

    let mut best: Option<(i32, Ipv4Addr)> = None;
    let mut section_header = String::new();

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        // Adapter header lines have no leading whitespace and end with ':'
        if !line.starts_with(' ') && !line.starts_with('\t') && trimmed.ends_with(':') {
            section_header = trimmed.to_lowercase();
            continue;
        }

        // Match any IPv4 token on lines containing "IPv4" or "IP Address"
        let lower_line = trimmed.to_lowercase();
        if !lower_line.contains("ipv4") && !lower_line.contains("ip address") {
            continue;
        }

        let Some(rhs) = trimmed.rsplit(':').next() else {
            continue;
        };
        let ip_token = rhs
            .trim()
            .split(|c: char| !c.is_ascii_digit() && c != '.')
            .find(|tok| !tok.is_empty())?;
        let Ok(ip) = ip_token.parse::<Ipv4Addr>() else {
            continue;
        };

        if is_virtual_or_vpn_ip(ip) {
            continue;
        }

        let mut score = if is_rfc1918_lan(ip) { 50 } else { 10 };
        // Prefer 192.168.x.x (most home/office Wi-Fi & routers)
        if ip.octets()[0] == 192 && ip.octets()[1] == 168 {
            score += 20;
        }
        // Boost physical Wi-Fi / Ethernet adapters
        if section_header.contains("wlan")
            || section_header.contains("wi-fi")
            || section_header.contains("wifi")
            || section_header.contains("wireless")
            || section_header.contains("无线")
        {
            score += 40;
        } else if section_header.contains("ethernet") || section_header.contains("以太网") {
            score += 30;
        }
        // Penalize virtual adapters (VMware, VirtualBox, WSL, Hyper-V, VPN, Clash, Docker)
        for bad in [
            "clash",
            "mihomo",
            "meta",
            "tun",
            "tap",
            "vpn",
            "vmware",
            "virtualbox",
            "vethernet",
            "wsl",
            "hyper-v",
            "docker",
            "zerotier",
            "tailscale",
            "radmin",
            "bluetooth",
            "蓝牙",
            "loopback",
        ] {
            if section_header.contains(bad) {
                score -= 100;
            }
        }

        if best.map(|(s, _)| score > s).unwrap_or(true) {
            best = Some((score, ip));
        }
    }

    best.filter(|(score, _)| *score > 0).map(|(_, ip)| ip)
}

fn detect_lan_ipv4() -> Ipv4Addr {
    #[cfg(windows)]
    if let Some(ip) = detect_windows_physical_lan_ipv4() {
        return ip;
    }

    // Fallback UDP route probe, preferring non-VPN RFC1918 addresses
    for target in [
        SocketAddr::from(([192, 168, 1, 1], 80)),
        SocketAddr::from(([192, 168, 0, 1], 80)),
        SocketAddr::from(([10, 0, 0, 1], 80)),
        SocketAddr::from(([223, 5, 5, 5], 53)),
        SocketAddr::from(([8, 8, 8, 8], 80)),
    ] {
        if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
            if sock.connect(target).is_ok() {
                if let Ok(SocketAddr::V4(v4)) = sock.local_addr() {
                    let ip = *v4.ip();
                    if !is_virtual_or_vpn_ip(ip) {
                        return ip;
                    }
                }
            }
        }
    }
    if let IpAddr::V4(v4) = IpAddr::V4(Ipv4Addr::LOCALHOST) {
        return v4;
    }
    Ipv4Addr::LOCALHOST
}

fn cleanup_old_lan_files(dir: &PathBuf, max_age: Duration) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            if let Ok(modified) = meta.modified() {
                if let Ok(age) = now.duration_since(modified) {
                    if age > max_age {
                        let _ = std::fs::remove_file(&p);
                    }
                }
            }
        }
    }
}

async fn handle_connection(
    mut stream: TcpStream,
    app: AppHandle,
    received: Arc<Mutex<Vec<LanReceivedEntry>>>,
    save_dir: PathBuf,
) -> std::io::Result<()> {
    // Read HTTP headers (up to 32 KB) with timeout so half-open mobile sockets never leak tasks
    let mut header_buf = Vec::with_capacity(4096);
    let mut temp = [0u8; 2048];
    let header_end = match timeout(HEADER_READ_TIMEOUT, async {
        loop {
            let n = stream.read(&mut temp).await?;
            if n == 0 {
                return Ok::<Option<usize>, std::io::Error>(None);
            }
            header_buf.extend_from_slice(&temp[..n]);
            if let Some(pos) = find_header_end(&header_buf) {
                return Ok(Some(pos));
            }
            if header_buf.len() > 32 * 1024 {
                write_response(
                    &mut stream,
                    "431 Request Header Fields Too Large",
                    "text/plain",
                    b"Header too large",
                )
                .await?;
                return Ok(None);
            }
        }
    })
    .await
    {
        Ok(Ok(Some(pos))) => pos,
        _ => return Ok(()),
    };

    let header_str = String::from_utf8_lossy(&header_buf[..header_end]);
    let mut lines = header_str.lines();
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_target = parts.next().unwrap_or("/");

    let mut content_length: usize = 0;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                content_length = v.trim().parse().unwrap_or(0);
            }
        }
    }

    if method == "OPTIONS" {
        write_response(&mut stream, "204 No Content", "text/plain", b"").await?;
        return Ok(());
    }

    if method == "GET" && (raw_target == "/" || raw_target.starts_with("/?")) {
        write_response(
            &mut stream,
            "200 OK",
            "text/html; charset=utf-8",
            MOBILE_UPLOAD_HTML.as_bytes(),
        )
        .await?;
        return Ok(());
    }

    if method == "POST" && raw_target.starts_with("/upload") {
        if content_length == 0 || content_length > MAX_UPLOAD_BYTES {
            write_response(
                &mut stream,
                "400 Bad Request",
                "application/json; charset=utf-8",
                r#"{"ok":false,"error":"文件大小需在 1B ~ 64MB 之间"}"#.as_bytes(),
            )
            .await?;
            return Ok(());
        }

        let mut body = Vec::with_capacity(content_length);
        let already = &header_buf[(header_end + 4)..];
        body.extend_from_slice(already);
        let read_body_res = timeout(BODY_READ_TIMEOUT, async {
            while body.len() < content_length {
                let need = (content_length - body.len()).min(65536);
                let mut chunk = vec![0u8; need];
                let n = stream.read(&mut chunk).await?;
                if n == 0 {
                    break;
                }
                body.extend_from_slice(&chunk[..n]);
            }
            Ok::<(), std::io::Error>(())
        })
        .await;
        if read_body_res.is_err() {
            let _ = write_response(
                &mut stream,
                "408 Request Timeout",
                "application/json; charset=utf-8",
                r#"{"ok":false,"error":"上传超时，请检查 Wi-Fi 后重试"}"#.as_bytes(),
            )
            .await;
            return Ok(());
        }
        body.truncate(content_length);

        let raw_name = extract_query_param(raw_target, "name")
            .map(|s| percent_decode(&s))
            .unwrap_or_else(|| format!("手机上传_{}.bin", Utc::now().format("%H%M%S")));
        let safe_name = sanitize_filename(&raw_name);
        let stamped = format!("{}_{}", Utc::now().format("%H%M%S"), safe_name);
        let dest_path = save_dir.join(&stamped);

        if let Err(e) = std::fs::write(&dest_path, &body) {
            let err_json = format!(r#"{{"ok":false,"error":"保存失败: {}"}}"#, e);
            write_response(
                &mut stream,
                "500 Internal Server Error",
                "application/json; charset=utf-8",
                err_json.as_bytes(),
            )
            .await?;
            return Ok(());
        }

        let path_str = dest_path.to_string_lossy().into_owned();
        let entry = LanReceivedEntry {
            file_name: safe_name.clone(),
            path: path_str.clone(),
            size_bytes: body.len() as u64,
            received_at: Utc::now().to_rfc3339(),
        };
        {
            let mut list = received.lock().unwrap();
            list.insert(0, entry.clone());
            list.truncate(20);
        }

        let _ = app.emit("incoming-files", vec![path_str]);
        let _ = app.emit("lan-file-received", entry);

        write_response(
            &mut stream,
            "200 OK",
            "application/json; charset=utf-8",
            r#"{"ok":true,"message":"已发送至 CopyTool 打印队列"}"#.as_bytes(),
        )
        .await?;
        return Ok(());
    }

    write_response(&mut stream, "404 Not Found", "text/plain", b"Not Found").await?;
    Ok(())
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

fn extract_query_param(target: &str, key: &str) -> Option<String> {
    let (_, query) = target.split_once('?')?;
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return Some(v.to_string());
            }
        }
    }
    None
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn sanitize_filename(name: &str) -> String {
    let base = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("手机文件")
        .trim();
    let cleaned: String = base
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    if cleaned.is_empty() {
        "手机文件.png".to_string()
    } else {
        cleaned
    }
}

async fn write_response(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
) -> std::io::Result<()> {
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = timeout(WRITE_TIMEOUT, async {
        stream.write_all(header.as_bytes()).await?;
        stream.write_all(body).await?;
        stream.flush().await
    })
    .await;
    Ok(())
}

const MOBILE_UPLOAD_HTML: &str = r#"<!doctype html>
<html lang="zh-CN">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width,initial-scale=1,maximum-scale=1,user-scalable=no" />
<title>CopyTool · 手机扫码传文件打印</title>
<style>
  * { box-sizing: border-box; -webkit-tap-highlight-color: transparent; }
  body {
    margin: 0; min-height: 100vh; padding: 20px 16px 32px;
    font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", "PingFang SC", sans-serif;
    background: linear-gradient(160deg, #eef5ff 0%, #f4f1ff 50%, #edfbf4 100%);
    color: #1d1d1f;
  }
  .card {
    max-width: 440px; margin: 0 auto;
    background: rgba(255,255,255,0.82); backdrop-filter: blur(20px);
    border: 1px solid rgba(255,255,255,0.92); border-radius: 26px;
    padding: 24px 20px; box-shadow: 0 18px 44px rgba(15,23,42,0.1);
  }
  .brand { display: flex; align-items: center; gap: 12px; margin-bottom: 18px; }
  .logo {
    width: 44px; height: 44px; border-radius: 14px;
    background: linear-gradient(155deg, #389bff, #007aff);
    color: #fff; display: flex; align-items: center; justify-content: center;
    font-size: 22px; box-shadow: 0 6px 16px rgba(0,122,255,0.3);
  }
  h1 { margin: 0; font-size: 19px; font-weight: 700; }
  .sub { font-size: 12.5px; color: #6e6e73; margin-top: 2px; }
  .btn {
    width: 100%; height: 50px; border-radius: 999px; border: 0; cursor: pointer;
    font-size: 15.5px; font-weight: 600; display: flex; align-items: center;
    justify-content: center; gap: 8px; margin-top: 12px;
  }
  .btn-primary {
    background: linear-gradient(180deg, #1a8cff, #007aff); color: #fff;
    box-shadow: 0 6px 18px rgba(0,122,255,0.34);
  }
  .btn-green {
    background: linear-gradient(180deg, #3cd364, #2ec255); color: #fff;
    box-shadow: 0 6px 18px rgba(52,199,89,0.32);
  }
  .btn-soft {
    background: rgba(0,0,0,0.06); color: #1d1d1f; height: 44px; font-size: 14px;
  }
  textarea {
    width: 100%; min-height: 90px; border-radius: 16px; border: 1px solid rgba(0,0,0,0.1);
    background: rgba(255,255,255,0.9); padding: 12px; font-size: 14px; outline: none;
    margin-top: 16px; resize: vertical;
  }
  .status {
    margin-top: 16px; padding: 12px 14px; border-radius: 14px; font-size: 13px;
    background: rgba(0,122,255,0.08); color: #0066d6; display: none; line-height: 1.5;
  }
  .status.ok { background: rgba(52,199,89,0.14); color: #17692e; }
  .status.err { background: rgba(255,59,48,0.12); color: #c62828; }
  input[type=file] { display: none; }
</style>
</head>
<body>
  <div class="card">
    <div class="brand">
      <div class="logo">🖨</div>
      <div>
        <h1>CopyTool 隔空打印</h1>
        <div class="sub">同一 Wi-Fi 免数据线 · 传完电脑立即预览出纸</div>
      </div>
    </div>

    <input id="fileInput" type="file" multiple accept=".pdf,.jpg,.jpeg,.png,.webp,.bmp,.doc,.docx,.xls,.xlsx,.ppt,.pptx,.txt,.md" />
    <input id="camInput" type="file" accept="image/*" capture="environment" />

    <button class="btn btn-primary" onclick="document.getElementById('fileInput').click()">📁 选择手机文件 / 相册照片</button>
    <button class="btn btn-green" onclick="document.getElementById('camInput').click()">📷 立即拍照打印（电脑可去灰底）</button>

    <textarea id="txtBox" placeholder="或者在这里粘贴一段文字直接发送到电脑打印..."></textarea>
    <button class="btn btn-soft" onclick="sendText()">📝 发送文字去打印</button>

    <div id="status" class="status"></div>
  </div>
<script>
const statusEl = document.getElementById('status');
function showStatus(msg, cls) {
  statusEl.style.display = 'block';
  statusEl.className = 'status ' + (cls || '');
  statusEl.textContent = msg;
}
async function uploadFiles(files) {
  if (!files || !files.length) return;
  let okCount = 0;
  for (let i = 0; i < files.length; i++) {
    const f = files[i];
    showStatus('正在发送 (' + (i + 1) + '/' + files.length + ')：' + f.name + ' ...');
    try {
      const resp = await fetch('/upload?name=' + encodeURIComponent(f.name), {
        method: 'POST',
        body: f
      });
      const data = await resp.json();
      if (!resp.ok || !data.ok) throw new Error(data.error || '上传失败');
      okCount++;
    } catch (e) {
      showStatus('发送失败：' + e.message, 'err');
      return;
    }
  }
  showStatus('✅ 已成功发送 ' + okCount + ' 个文件到电脑 CopyTool！', 'ok');
}
document.getElementById('fileInput').addEventListener('change', (e) => {
  uploadFiles(e.target.files);
  e.target.value = '';
});
document.getElementById('camInput').addEventListener('change', (e) => {
  uploadFiles(e.target.files);
  e.target.value = '';
});
async function sendText() {
  const txt = document.getElementById('txtBox').value.trim();
  if (!txt) { showStatus('请先输入要打印的文字', 'err'); return; }
  showStatus('正在发送文字...');
  try {
    const blob = new Blob([txt], { type: 'text/plain;charset=utf-8' });
    const resp = await fetch('/upload?name=' + encodeURIComponent('手机文本.txt'), { method: 'POST', body: blob });
    const data = await resp.json();
    if (!resp.ok || !data.ok) throw new Error(data.error || '发送失败');
    document.getElementById('txtBox').value = '';
    showStatus('✅ 文字已发送到电脑 CopyTool 预览！', 'ok');
  } catch (e) {
    showStatus('发送失败：' + e.message, 'err');
  }
}
</script>
</body>
</html>"#;
