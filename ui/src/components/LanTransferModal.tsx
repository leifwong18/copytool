import React, { useEffect, useState, useCallback } from "react";
import QRCode from "qrcode";
import { listen } from "@tauri-apps/api/event";
import {
  X,
  Smartphone,
  Wifi,
  Power,
  Copy,
  Check,
  FileText,
  Loader2,
} from "lucide-react";
import { api } from "../api";
import type { LanReceivedEntry, LanTransferStatus } from "../types";

interface LanTransferModalProps {
  open: boolean;
  onClose: () => void;
  onStatusChange?: (running: boolean) => void;
}

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export const LanTransferModal: React.FC<LanTransferModalProps> = ({
  open,
  onClose,
  onStatusChange,
}) => {
  const [status, setStatus] = useState<LanTransferStatus | null>(null);
  const [qrDataUrl, setQrDataUrl] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [copied, setCopied] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const ensureStarted = useCallback(async () => {
    setBusy(true);
    setError(null);
    try {
      const cur = await api.getLanTransferStatus();
      const next = cur.running ? cur : await api.startLanTransfer();
      setStatus(next);
      onStatusChange?.(next.running);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }, [onStatusChange]);

  useEffect(() => {
    if (open) {
      void ensureStarted();
    }
  }, [open, ensureStarted]);

  useEffect(() => {
    if (!status?.url) {
      setQrDataUrl(null);
      return;
    }
    QRCode.toDataURL(status.url, {
      width: 220,
      margin: 2,
      color: { dark: "#1D1D1F", light: "#FFFFFF" },
    })
      .then(setQrDataUrl)
      .catch(() => setQrDataUrl(null));
  }, [status?.url]);

  useEffect(() => {
    if (!open) return;
    let unlisten: (() => void) | undefined;
    (async () => {
      unlisten = await listen<LanReceivedEntry>("lan-file-received", (ev) => {
        setStatus((prev) =>
          prev
            ? {
                ...prev,
                received: [ev.payload, ...prev.received].slice(0, 20),
              }
            : prev
        );
      });
    })();
    return () => unlisten?.();
  }, [open]);

  if (!open) return null;

  const handleToggleServer = async () => {
    setBusy(true);
    setError(null);
    try {
      const next = status?.running
        ? await api.stopLanTransfer()
        : await api.startLanTransfer();
      setStatus(next);
      onStatusChange?.(next.running);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleCopyUrl = async () => {
    if (!status?.url) return;
    try {
      await navigator.clipboard.writeText(status.url);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1800);
    } catch {
      // ignore
    }
  };

  return (
    <div
      onClick={onClose}
      className="fixed inset-0 z-50 flex items-center justify-center bg-[#E9EFF8]/62 backdrop-blur-md p-4"
    >
      <div
        onClick={(e) => e.stopPropagation()}
        className="w-full max-w-md rounded-[28px] apple-tahoe-canvas border border-white/90 shadow-[0_20px_56px_-12px_rgba(15,23,42,0.18),inset_0_1px_0_rgba(255,255,255,0.98)] overflow-hidden flex flex-col max-h-[86vh]"
      >
        {/* Header */}
        <div className="px-6 py-4 border-b border-black/[0.06] bg-white/55 backdrop-blur-xl flex items-center justify-between">
          <div className="flex items-center gap-3">
            <div className="w-9 h-9 rounded-full bg-[#007AFF]/14 text-[#007AFF] flex items-center justify-center">
              <Smartphone className="w-5 h-5" />
            </div>
            <div>
              <h2 className="text-[16.5px] font-semibold text-[#1D1D1F]">
                手机扫码隔空打印
              </h2>
              <p className="text-[11.5px] text-[#86868B]">
                同一 Wi-Fi 下免数据线直传照片 / PDF / 文字
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="关闭扫码传文件"
            className="w-8 h-8 rounded-full apple-glass-btn text-[#515154] flex items-center justify-center cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Body */}
        <div className="p-6 space-y-4 overflow-y-auto">
          {error && (
            <div className="rounded-[14px] bg-[#FF3B30]/12 border border-[#FF3B30]/20 px-3.5 py-2.5 text-[12px] text-[#C62828]">
              {error}
            </div>
          )}

          <div className="rounded-[22px] apple-glass-card p-5 flex flex-col items-center text-center gap-3">
            {busy ? (
              <div className="w-[200px] h-[200px] flex items-center justify-center text-[#007AFF]">
                <Loader2 className="w-8 h-8 animate-spin" />
              </div>
            ) : status?.running && qrDataUrl ? (
              <>
                <div className="p-3 rounded-[20px] bg-white shadow-md ring-1 ring-black/[0.06]">
                  <img
                    src={qrDataUrl}
                    alt="手机扫码上传二维码"
                    className="w-[184px] h-[184px] block rounded-[10px]"
                    draggable={false}
                  />
                </div>
                <div className="text-[13px] font-medium text-[#1D1D1F]">
                  用手机微信或浏览器「扫一扫」即可上传
                </div>
                <div className="flex items-center gap-2 w-full">
                  <div className="flex-1 h-8 px-3 rounded-full bg-black/[0.045] text-[12px] font-mono text-[#515154] flex items-center justify-center truncate">
                    {status.url}
                  </div>
                  <button
                    type="button"
                    onClick={handleCopyUrl}
                    className="h-8 px-3 rounded-full apple-glass-btn text-[12px] font-medium text-[#1D1D1F] flex items-center gap-1 shrink-0 cursor-pointer"
                  >
                    {copied ? (
                      <>
                        <Check className="w-3.5 h-3.5 text-[#34C759]" />
                        已复制
                      </>
                    ) : (
                      <>
                        <Copy className="w-3.5 h-3.5" />
                        复制
                      </>
                    )}
                  </button>
                </div>
                <div className="text-[11px] text-[#86868B] leading-snug">
                  若手机无法打开，请确认与电脑连在同一 Wi-Fi 并在 Windows 防火墙中放行 CopyTool
                </div>
              </>
            ) : (
              <div className="py-10 text-center space-y-2 text-[#86868B]">
                <Wifi className="w-10 h-10 mx-auto opacity-30" />
                <div className="text-[13.5px] font-medium text-[#515154]">
                  局域网接收服务已暂停
                </div>
              </div>
            )}

            <div className="w-full pt-2 border-t border-black/[0.06] flex items-center justify-between">
              <span className="text-[11.5px] text-[#86868B] flex items-center gap-1.5">
                <span
                  className={`w-2 h-2 rounded-full ${
                    status?.running ? "bg-[#34C759] animate-pulse" : "bg-[#8E8E93]"
                  }`}
                />
                {status?.running ? "服务运行中（关闭弹窗仍可继续接收）" : "服务已停止"}
              </span>
              <button
                type="button"
                disabled={busy}
                onClick={handleToggleServer}
                className={`h-8 px-3.5 rounded-full text-[12px] font-semibold flex items-center gap-1.5 cursor-pointer ${
                  status?.running
                    ? "bg-[#FF3B30]/12 text-[#FF3B30] hover:bg-[#FF3B30] hover:text-white transition-colors"
                    : "apple-glass-btn-blue text-white"
                }`}
              >
                <Power className="w-3.5 h-3.5" />
                {status?.running ? "停止" : "开启"}
              </button>
            </div>
          </div>

          {status && status.received.length > 0 && (
            <div className="rounded-[18px] apple-glass-card p-3.5 space-y-2">
              <div className="text-[12px] font-semibold text-[#515154]">
                本次已接收 ({status.received.length})
              </div>
              <div className="max-h-36 overflow-y-auto space-y-1.5">
                {status.received.map((item, idx) => (
                  <div
                    key={`${item.path}-${idx}`}
                    className="flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-[10px] bg-white/75 text-[12px]"
                  >
                    <span className="flex items-center gap-1.5 min-w-0">
                      <FileText className="w-3.5 h-3.5 text-[#007AFF] shrink-0" />
                      <span className="truncate font-medium text-[#1D1D1F]">
                        {item.fileName}
                      </span>
                    </span>
                    <span className="text-[11px] text-[#86868B] shrink-0">
                      {formatSize(item.sizeBytes)}
                    </span>
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
