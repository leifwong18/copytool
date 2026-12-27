use anyhow::{anyhow, bail, Result};
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

const OFFICE_CONVERT_TIMEOUT: Duration = Duration::from_secs(45);

/// Silently converts Microsoft Office / WPS Office files (.doc/.docx/.xls/.xlsx/.ppt/.pptx/.rtf/.wps/.et/.dps)
/// to PDF using local COM automation (zero popup window, with a 45s timeout guard so password-protected
/// or broken documents never hang the app).
pub fn convert_office_to_pdf(input: &Path, output_pdf: &Path) -> Result<()> {
    let ext = input
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let abs_in = std::fs::canonicalize(input).unwrap_or_else(|_| input.to_path_buf());
    let in_str = strip_unc_prefix(&abs_in.to_string_lossy());
    let out_str = strip_unc_prefix(&output_pdf.to_string_lossy());

    let ps_script = match ext.as_str() {
        "doc" | "docx" | "rtf" | "wps" => build_word_ps(&in_str, &out_str),
        "xls" | "xlsx" | "et" => build_excel_ps(&in_str, &out_str),
        "ppt" | "pptx" | "dps" => build_ppt_ps(&in_str, &out_str),
        _ => bail!("不支持的 Office 扩展名: .{}", ext),
    };

    let mut cmd = Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        &ps_script,
    ])
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd
        .spawn()
        .map_err(|e| anyhow!("启动 PowerShell COM 转换失败: {}", e))?;

    let mut stdout_pipe = child.stdout.take();
    let mut stderr_pipe = child.stderr.take();
    let stdout_handle = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(ref mut p) = stdout_pipe {
            let _ = p.read_to_string(&mut s);
        }
        s
    });
    let stderr_handle = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(ref mut p) = stderr_pipe {
            let _ = p.read_to_string(&mut s);
        }
        s
    });

    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if start.elapsed() >= OFFICE_CONVERT_TIMEOUT {
                    let _ = child.kill();
                    let _ = child.wait();
                    bail!("Office 转换超时（超过 45 秒），文档可能已加密保护、损坏或弹出交互对话框");
                }
                std::thread::sleep(Duration::from_millis(120));
            }
            Err(e) => {
                let _ = child.kill();
                bail!("等待 Office 转换进程失败: {}", e);
            }
        }
    };

    let stdout = stdout_handle.join().unwrap_or_default().trim().to_string();
    let stderr = stderr_handle.join().unwrap_or_default().trim().to_string();

    if !status.success() || !output_pdf.exists() {
        let detail = if !stderr.is_empty() { stderr } else { stdout };
        bail!(
            "请确认已安装 Microsoft Office 或 WPS Office ({})",
            if detail.is_empty() {
                "COM 组件不可用".to_string()
            } else {
                detail
            }
        );
    }

    Ok(())
}

fn strip_unc_prefix(s: &str) -> String {
    s.strip_prefix(r"\\?\").unwrap_or(s).to_string()
}

fn escape_ps(s: &str) -> String {
    s.replace('\'', "''")
}

fn build_word_ps(in_path: &str, out_path: &str) -> String {
    format!(
        r#"$ErrorActionPreference = 'Stop'
$inPath = '{in_p}'
$outPath = '{out_p}'
$app = $null
foreach ($progId in @('Word.Application', 'KWPS.Application')) {{
    try {{ $app = New-Object -ComObject $progId; break }} catch {{ }}
}}
if (-not $app) {{ throw '未检测到 Word 或 WPS 文字组件' }}
try {{
    $app.Visible = $false
    $app.DisplayAlerts = 0
    $doc = $app.Documents.Open($inPath, $false, $true)
    $doc.ExportAsFixedFormat($outPath, 17)
    $doc.Close($false)
}} finally {{
    try {{ $app.Quit() }} catch {{ }}
    [System.Runtime.InteropServices.Marshal]::ReleaseComObject($app) | Out-Null
}}"#,
        in_p = escape_ps(in_path),
        out_p = escape_ps(out_path)
    )
}

fn build_excel_ps(in_path: &str, out_path: &str) -> String {
    format!(
        r#"$ErrorActionPreference = 'Stop'
$inPath = '{in_p}'
$outPath = '{out_p}'
$app = $null
foreach ($progId in @('Excel.Application', 'KET.Application')) {{
    try {{ $app = New-Object -ComObject $progId; break }} catch {{ }}
}}
if (-not $app) {{ throw '未检测到 Excel 或 WPS 表格组件' }}
try {{
    $app.Visible = $false
    $app.DisplayAlerts = $false
    $wb = $app.Workbooks.Open($inPath, 0, $true)
    # Prevent wide Excel spreadsheets from splitting their last columns onto dozens of extra pages
    foreach ($ws in $wb.Worksheets) {{
        try {{
            $ws.PageSetup.Zoom = $false
            $ws.PageSetup.FitToPagesWide = 1
            $ws.PageSetup.FitToPagesTall = $false
        }} catch {{ }}
    }}
    $wb.ExportAsFixedFormat(0, $outPath)
    $wb.Close($false)
}} finally {{
    try {{ $app.Quit() }} catch {{ }}
    [System.Runtime.InteropServices.Marshal]::ReleaseComObject($app) | Out-Null
}}"#,
        in_p = escape_ps(in_path),
        out_p = escape_ps(out_path)
    )
}

fn build_ppt_ps(in_path: &str, out_path: &str) -> String {
    format!(
        r#"$ErrorActionPreference = 'Stop'
$inPath = '{in_p}'
$outPath = '{out_p}'
$app = $null
foreach ($progId in @('PowerPoint.Application', 'KWPP.Application')) {{
    try {{ $app = New-Object -ComObject $progId; break }} catch {{ }}
}}
if (-not $app) {{ throw '未检测到 PowerPoint 或 WPS 演示组件' }}
try {{
    $pres = $app.Presentations.Open($inPath, -1, 0, 0)
    $pres.SaveAs($outPath, 32)
    $pres.Close()
}} finally {{
    try {{ $app.Quit() }} catch {{ }}
    [System.Runtime.InteropServices.Marshal]::ReleaseComObject($app) | Out-Null
}}"#,
        in_p = escape_ps(in_path),
        out_p = escape_ps(out_path)
    )
}
