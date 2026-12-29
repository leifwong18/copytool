use anyhow::{anyhow, Result};
use copytool_core::{PaperSizeInfo, PrinterInfo, PrinterMarginsMm, PrinterSeverity};
use std::ffi::OsString;
use std::os::windows::ffi::{OsStrExt, OsStringExt};

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{
    CreateDCW, DeleteDC, GetDeviceCaps, HORZRES, LOGPIXELSX, LOGPIXELSY, PHYSICALHEIGHT,
    PHYSICALOFFSETX, PHYSICALOFFSETY, PHYSICALWIDTH, VERTRES,
};
use windows::Win32::Graphics::Printing::{
    EnumPrintersW, GetDefaultPrinterW, PRINTER_ATTRIBUTE_WORK_OFFLINE, PRINTER_ENUM_CONNECTIONS,
    PRINTER_ENUM_LOCAL, PRINTER_INFO_2W, PRINTER_STATUS_BUSY, PRINTER_STATUS_DOOR_OPEN,
    PRINTER_STATUS_DRIVER_UPDATE_NEEDED, PRINTER_STATUS_ERROR, PRINTER_STATUS_NOT_AVAILABLE,
    PRINTER_STATUS_NO_TONER, PRINTER_STATUS_OFFLINE, PRINTER_STATUS_OUTPUT_BIN_FULL,
    PRINTER_STATUS_OUT_OF_MEMORY, PRINTER_STATUS_PAPER_JAM, PRINTER_STATUS_PAPER_OUT,
    PRINTER_STATUS_PAPER_PROBLEM, PRINTER_STATUS_PAUSED, PRINTER_STATUS_PENDING_DELETION,
    PRINTER_STATUS_PRINTING, PRINTER_STATUS_PROCESSING, PRINTER_STATUS_TONER_LOW,
    PRINTER_STATUS_USER_INTERVENTION, PRINTER_STATUS_WARMING_UP,
};
use windows::Win32::Storage::Xps::{
    DeviceCapabilitiesW, DC_COLORDEVICE, DC_COPIES, DC_DUPLEX, DC_PAPERNAMES, DC_PAPERS,
    DC_PAPERSIZE,
};

pub fn to_wide_null(s: &str) -> Vec<u16> {
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Converts a null-terminated Win32 UTF-16 `PWSTR` into a Rust `String`.
///
/// # Safety
/// `ptr` must either be null or point to a valid null-terminated UTF-16 string.
pub unsafe fn pwstr_to_string(ptr: PWSTR) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while *ptr.0.add(len) != 0 {
        len += 1;
    }
    let slice = std::slice::from_raw_parts(ptr.0, len);
    OsString::from_wide(slice).to_string_lossy().into_owned()
}

/// Translate Win32 printer status bitmask & attributes into clear, friendly Chinese status text.
pub fn translate_printer_status(status: u32, attributes: u32) -> (PrinterSeverity, String) {
    if (attributes & PRINTER_ATTRIBUTE_WORK_OFFLINE) != 0
        || (status & PRINTER_STATUS_OFFLINE) != 0
    {
        return (
            PrinterSeverity::Offline,
            "打印机已脱机，请检查电源或网络连接".to_string(),
        );
    }
    if (status & PRINTER_STATUS_PAPER_JAM) != 0 {
        return (
            PrinterSeverity::Error,
            "打印机卡纸，请清理纸道后继续".to_string(),
        );
    }
    if (status & PRINTER_STATUS_PAPER_OUT) != 0 {
        return (
            PrinterSeverity::Error,
            "打印机缺纸，请放入纸张".to_string(),
        );
    }
    if (status & PRINTER_STATUS_PAPER_PROBLEM) != 0 {
        return (
            PrinterSeverity::Error,
            "进纸异常，请检查纸盒".to_string(),
        );
    }
    if (status & PRINTER_STATUS_DOOR_OPEN) != 0 {
        return (
            PrinterSeverity::Error,
            "打印机机盖未合紧，请关闭机盖".to_string(),
        );
    }
    if (status & PRINTER_STATUS_NO_TONER) != 0 {
        return (
            PrinterSeverity::Error,
            "墨盒或碳粉已用尽，请更换耗材".to_string(),
        );
    }
    if (status & PRINTER_STATUS_OUTPUT_BIN_FULL) != 0 {
        return (
            PrinterSeverity::Warning,
            "出纸口已满，请先取走已打印纸张".to_string(),
        );
    }
    if (status & PRINTER_STATUS_OUT_OF_MEMORY) != 0 {
        return (
            PrinterSeverity::Error,
            "打印机内存不足，请尝试降低分辨率或分批打印".to_string(),
        );
    }
    if (status & PRINTER_STATUS_USER_INTERVENTION) != 0 {
        return (
            PrinterSeverity::Warning,
            "打印机需要人工确认，请查看设备面板".to_string(),
        );
    }
    if (status & PRINTER_STATUS_ERROR) != 0 || (status & PRINTER_STATUS_NOT_AVAILABLE) != 0 {
        return (
            PrinterSeverity::Error,
            "打印机状态异常，请检查连接或重启设备".to_string(),
        );
    }
    if (status & PRINTER_STATUS_PAUSED) != 0 {
        return (
            PrinterSeverity::Warning,
            "打印队列已暂停".to_string(),
        );
    }
    if (status & PRINTER_STATUS_DRIVER_UPDATE_NEEDED) != 0 {
        return (
            PrinterSeverity::Warning,
            "打印机驱动需要更新".to_string(),
        );
    }
    if (status & PRINTER_STATUS_PENDING_DELETION) != 0 {
        return (
            PrinterSeverity::Offline,
            "打印机正在被移除".to_string(),
        );
    }
    if (status & PRINTER_STATUS_TONER_LOW) != 0 {
        return (
            PrinterSeverity::Warning,
            "就绪（墨量/碳粉偏低）".to_string(),
        );
    }
    if (status & PRINTER_STATUS_PRINTING) != 0
        || (status & PRINTER_STATUS_PROCESSING) != 0
        || (status & PRINTER_STATUS_BUSY) != 0
    {
        return (PrinterSeverity::Busy, "正在打印中...".to_string());
    }
    if (status & PRINTER_STATUS_WARMING_UP) != 0 {
        return (PrinterSeverity::Busy, "打印机预热中...".to_string());
    }

    (PrinterSeverity::Ready, "就绪".to_string())
}

fn is_virtual_printer(name: &str, driver: &str, port: &str) -> bool {
    let joined = format!("{} {} {}", name, driver, port).to_ascii_lowercase();
    joined.contains("print to pdf")
        || joined.contains("xps document writer")
        || joined.contains("onenote")
        || joined.contains("fax")
        || joined.contains("pdfcreator")
        || joined.contains("foxit")
        || joined.contains("adobe pdf")
        || joined.contains("wps pdf")
        || joined.contains("portprompt:")
}

fn get_default_printer_name() -> Option<String> {
    unsafe {
        let mut needed: u32 = 0;
        let _ = GetDefaultPrinterW(PWSTR::null(), &mut needed);
        if needed == 0 {
            return None;
        }
        let mut buf = vec![0u16; needed as usize];
        if GetDefaultPrinterW(PWSTR(buf.as_mut_ptr()), &mut needed).as_bool() {
            let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            let s = OsString::from_wide(&buf[..len])
                .to_string_lossy()
                .into_owned();
            if !s.is_empty() {
                return Some(s);
            }
        }
        None
    }
}

pub fn enumerate_printers() -> Result<Vec<PrinterInfo>> {
    let default_name = get_default_printer_name();
    let flags = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;

    unsafe {
        let mut needed: u32 = 0;
        let mut returned: u32 = 0;
        let _ = EnumPrintersW(flags, PCWSTR::null(), 2, None, &mut needed, &mut returned);
        if needed == 0 {
            return Ok(Vec::new());
        }

        let mut buffer = vec![0u8; needed as usize];
        EnumPrintersW(
            flags,
            PCWSTR::null(),
            2,
            Some(buffer.as_mut_slice()),
            &mut needed,
            &mut returned,
        )
        .map_err(|e| anyhow!("枚举系统打印机失败: {}", e))?;

        let infos = std::slice::from_raw_parts(
            buffer.as_ptr() as *const PRINTER_INFO_2W,
            returned as usize,
        );

        let mut result = Vec::with_capacity(returned as usize);
        for info in infos {
            let name = pwstr_to_string(info.pPrinterName);
            if name.is_empty() {
                continue;
            }
            let driver_name = pwstr_to_string(info.pDriverName);
            let port_name = pwstr_to_string(info.pPortName);
            let is_default = default_name
                .as_deref()
                .map(|d| d.eq_ignore_ascii_case(&name))
                .unwrap_or(false);
            let is_virtual = is_virtual_printer(&name, &driver_name, &port_name);
            let (severity, status_text) = translate_printer_status(info.Status, info.Attributes);

            let (supports_color, supports_duplex, max_copies, paper_sizes) =
                if severity == PrinterSeverity::Offline {
                    // Never invoke blocking Winspool RPC (DeviceCapabilitiesW / CreateDCW) on
                    // offline or unreachable network printers, which can hang 30-60s per printer.
                    (
                        true,
                        false,
                        99,
                        vec![
                            PaperSizeInfo::default(),
                            PaperSizeInfo {
                                code: 11,
                                name: "A5 (148 × 210 mm)".to_string(),
                                width_mm: 148.0,
                                height_mm: 210.0,
                            },
                            PaperSizeInfo {
                                code: 1,
                                name: "Letter (216 × 279 mm)".to_string(),
                                width_mm: 215.9,
                                height_mm: 279.4,
                            },
                        ],
                    )
                } else {
                    query_device_capabilities(&name, &port_name)
                };

            let (dpi_x, dpi_y, hardware_margins_mm) = if severity == PrinterSeverity::Offline {
                (300, 300, PrinterMarginsMm::default())
            } else {
                query_dc_metrics(&name)
            };

            let default_paper_code = if paper_sizes.iter().any(|p| p.code == 9) {
                9 // A4
            } else {
                paper_sizes.first().map(|p| p.code).unwrap_or(9)
            };

            result.push(PrinterInfo {
                name,
                driver_name,
                port_name,
                is_default,
                is_virtual,
                severity,
                status_text,
                supports_color,
                supports_duplex,
                max_copies,
                dpi_x,
                dpi_y,
                paper_sizes,
                default_paper_code,
                hardware_margins_mm,
            });
        }

        // Smart sort: Online physical default > Online physical > Virtual default > Others
        result.sort_by_key(|p| {
            let online = matches!(p.severity, PrinterSeverity::Ready | PrinterSeverity::Busy);
            (
                if !p.is_virtual && online && p.is_default {
                    0
                } else if !p.is_virtual && online {
                    1
                } else if p.is_default {
                    2
                } else if !p.is_virtual {
                    3
                } else {
                    4
                },
                p.name.clone(),
            )
        });

        Ok(result)
    }
}

pub fn query_printer_info(printer_name: &str) -> Result<PrinterInfo> {
    let all = enumerate_printers()?;
    all.into_iter()
        .find(|p| p.name.eq_ignore_ascii_case(printer_name))
        .ok_or_else(|| anyhow!("找不到指定的打印机: {}", printer_name))
}

fn query_device_capabilities(
    printer_name: &str,
    port_name: &str,
) -> (bool, bool, u32, Vec<PaperSizeInfo>) {
    let w_name = to_wide_null(printer_name);
    let w_port = to_wide_null(port_name);

    unsafe {
        let color_cap = DeviceCapabilitiesW(
            PCWSTR(w_name.as_ptr()),
            PCWSTR(w_port.as_ptr()),
            DC_COLORDEVICE,
            PWSTR::null(),
            None,
        );
        let supports_color = color_cap != 0 && color_cap != -1;

        let duplex_cap = DeviceCapabilitiesW(
            PCWSTR(w_name.as_ptr()),
            PCWSTR(w_port.as_ptr()),
            DC_DUPLEX,
            PWSTR::null(),
            None,
        );
        let supports_duplex = duplex_cap == 1;

        let copies_cap = DeviceCapabilitiesW(
            PCWSTR(w_name.as_ptr()),
            PCWSTR(w_port.as_ptr()),
            DC_COPIES,
            PWSTR::null(),
            None,
        );
        let max_copies = if copies_cap > 0 {
            (copies_cap as u32).min(999)
        } else {
            99
        };

        let mut paper_sizes = Vec::new();
        let count_codes = DeviceCapabilitiesW(
            PCWSTR(w_name.as_ptr()),
            PCWSTR(w_port.as_ptr()),
            DC_PAPERS,
            PWSTR::null(),
            None,
        );
        let count_names = DeviceCapabilitiesW(
            PCWSTR(w_name.as_ptr()),
            PCWSTR(w_port.as_ptr()),
            DC_PAPERNAMES,
            PWSTR::null(),
            None,
        );
        let count_dims = DeviceCapabilitiesW(
            PCWSTR(w_name.as_ptr()),
            PCWSTR(w_port.as_ptr()),
            DC_PAPERSIZE,
            PWSTR::null(),
            None,
        );

        let n = count_codes.min(count_names).min(count_dims);
        if n > 0 && n < 512 {
            let n_usize = n as usize;
            let mut codes = vec![0u16; n_usize];
            let mut names = vec![0u16; n_usize * 64];
            let mut dims = vec![POINT::default(); n_usize];

            DeviceCapabilitiesW(
                PCWSTR(w_name.as_ptr()),
                PCWSTR(w_port.as_ptr()),
                DC_PAPERS,
                PWSTR(codes.as_mut_ptr()),
                None,
            );
            DeviceCapabilitiesW(
                PCWSTR(w_name.as_ptr()),
                PCWSTR(w_port.as_ptr()),
                DC_PAPERNAMES,
                PWSTR(names.as_mut_ptr()),
                None,
            );
            DeviceCapabilitiesW(
                PCWSTR(w_name.as_ptr()),
                PCWSTR(w_port.as_ptr()),
                DC_PAPERSIZE,
                PWSTR(dims.as_mut_ptr() as *mut u16),
                None,
            );

            for i in 0..n_usize {
                let name_slice = &names[i * 64..(i + 1) * 64];
                let end = name_slice.iter().position(|&c| c == 0).unwrap_or(64);
                let raw_name = OsString::from_wide(&name_slice[..end])
                    .to_string_lossy()
                    .trim()
                    .to_string();
                let w_mm = (dims[i].x as f32) / 10.0;
                let h_mm = (dims[i].y as f32) / 10.0;
                if w_mm > 15.0 && h_mm > 15.0 {
                    paper_sizes.push(PaperSizeInfo {
                        code: codes[i] as i16,
                        name: if raw_name.is_empty() {
                            format!("{:.0} × {:.0} mm", w_mm, h_mm)
                        } else {
                            raw_name
                        },
                        width_mm: w_mm,
                        height_mm: h_mm,
                    });
                }
            }
        }

        if paper_sizes.is_empty() {
            paper_sizes.push(PaperSizeInfo::default());
            paper_sizes.push(PaperSizeInfo {
                code: 11,
                name: "A5 (148 × 210 mm)".to_string(),
                width_mm: 148.0,
                height_mm: 210.0,
            });
            paper_sizes.push(PaperSizeInfo {
                code: 1,
                name: "Letter (216 × 279 mm)".to_string(),
                width_mm: 215.9,
                height_mm: 279.4,
            });
        }

        (supports_color, supports_duplex, max_copies, paper_sizes)
    }
}

fn query_dc_metrics(printer_name: &str) -> (u32, u32, PrinterMarginsMm) {
    let driver = to_wide_null("WINSPOOL");
    let device = to_wide_null(printer_name);

    unsafe {
        let hdc = CreateDCW(
            PCWSTR(driver.as_ptr()),
            PCWSTR(device.as_ptr()),
            PCWSTR::null(),
            None,
        );
        if hdc.is_invalid() {
            return (300, 300, PrinterMarginsMm::default());
        }

        let dpi_x = (GetDeviceCaps(hdc, LOGPIXELSX).max(72)) as u32;
        let dpi_y = (GetDeviceCaps(hdc, LOGPIXELSY).max(72)) as u32;

        let phys_w = GetDeviceCaps(hdc, PHYSICALWIDTH).max(1) as f32;
        let phys_h = GetDeviceCaps(hdc, PHYSICALHEIGHT).max(1) as f32;
        let off_x = GetDeviceCaps(hdc, PHYSICALOFFSETX).max(0) as f32;
        let off_y = GetDeviceCaps(hdc, PHYSICALOFFSETY).max(0) as f32;
        let horz = GetDeviceCaps(hdc, HORZRES).max(1) as f32;
        let vert = GetDeviceCaps(hdc, VERTRES).max(1) as f32;

        let _ = DeleteDC(hdc);

        let px_to_mm_x = |px: f32| (px / dpi_x as f32 * 25.4).clamp(0.0, 30.0);
        let px_to_mm_y = |px: f32| (px / dpi_y as f32 * 25.4).clamp(0.0, 30.0);

        let left = px_to_mm_x(off_x);
        let top = px_to_mm_y(off_y);
        let right = px_to_mm_x((phys_w - off_x - horz).max(0.0));
        let bottom = px_to_mm_y((phys_h - off_y - vert).max(0.0));

        (
            dpi_x,
            dpi_y,
            PrinterMarginsMm {
                left,
                top,
                right,
                bottom,
            },
        )
    }
}
