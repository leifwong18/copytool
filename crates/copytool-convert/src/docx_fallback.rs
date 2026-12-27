use anyhow::{anyhow, Result};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use zip::ZipArchive;

/// Pure-Rust fallback extractor for `.docx` files when neither Microsoft Office nor WPS is installed.
pub fn extract_docx_text(path: &Path) -> Result<String> {
    let file = File::open(path)?;
    let mut archive = ZipArchive::new(file)?;
    let mut xml_file = archive
        .by_name("word/document.xml")
        .map_err(|_| anyhow!("无效的 DOCX 结构"))?;
    let mut xml = String::new();
    xml_file.read_to_string(&mut xml)?;

    let mut reader = Reader::from_str(&xml);
    let mut output = String::new();
    let mut buf = Vec::new();
    let mut in_text = false;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let name = e.name();
                let local = name.local_name();
                if local.as_ref() == b"t" {
                    in_text = true;
                } else if local.as_ref() == b"tab" {
                    output.push('\t');
                }
            }
            Ok(Event::Empty(e)) => {
                let name = e.name();
                let local = name.local_name();
                if local.as_ref() == b"br" || local.as_ref() == b"cr" {
                    output.push('\n');
                } else if local.as_ref() == b"tab" {
                    output.push('\t');
                }
            }
            Ok(Event::Text(e)) if in_text => {
                if let Ok(txt) = e.unescape() {
                    output.push_str(&txt);
                }
            }
            Ok(Event::End(e)) => {
                let name = e.name();
                let local = name.local_name();
                if local.as_ref() == b"t" {
                    in_text = false;
                } else if local.as_ref() == b"p" {
                    output.push('\n');
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(anyhow!("解析 DOCX XML 失败: {}", e)),
            _ => {}
        }
        buf.clear();
    }

    Ok(output.trim_end().to_string())
}
