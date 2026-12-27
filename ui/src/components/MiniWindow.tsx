import React, { useState, useEffect, useCallback } from "react";
import {
  Maximize2,
  Printer,
  UploadCloud,
  PauseCircle,
  Loader2,
  CheckCircle2,
  MessageCircle,
  RefreshCw,
  FileText,
  Image as ImageIcon,
  FileSpreadsheet,
  ChevronLeft,
  ChevronRight,
  X,
} from "lucide-react";
import { GlassButton, GlassTabs } from "@/components/liquid-glass";
import { api } from "../api";
import type {
  LoadedDocumentInfo,
  PreviewResponse,
  PrinterInfo,
  WeChatFileEntry,
} from "../types";

interface MiniWindowProps {
  printer: PrinterInfo | null;
  autoPrintEnabled: boolean;
  isDraggingOver: boolean;
  activeDoc: LoadedDocumentInfo | null;
  preview: PreviewResponse | null;
  sheetIndex: number;
  printing: boolean;
  justFinished: boolean;
  countdownRemainingMs: number | null;
  wechatCustomDir: string | null;
  onExitMiniMode: () => void;
  onPickFiles: () => void;
  onChangeSheet: (index: number) => void;
  onClearActive: () => void;
  onCancelCountdown: () => void;
  onPrintNow: () => void;
  onPreviewWeChatFile: (path: string) => void;
  onQuickPrintWeChatFile: (path: string) => void;
}

function formatRelative(iso: string): string {
  try {
    const mins = Math.floor((Date.now() - new Date(iso).getTime()) / 60000);
    if (mins < 1) return "刚刚";
    if (mins < 60) return `${mins}分前`;
    const hours = Math.floor(mins / 60);
    if (hours < 24) return `${hours}时前`;
    return new Date(iso).toLocaleDateString("zh-CN", {
      month: "numeric",
      day: "numeric",
    });
  } catch {
    return "";
  }
}

function extIcon(ext: string) {
  if (["jpg", "jpeg", "png", "webp", "bmp", "gif", "tif", "tiff"].includes(ext)) {
    return ImageIcon;
  }
  if (["xls", "xlsx", "et", "csv"].includes(ext)) {
    return FileSpreadsheet;
  }
  return FileText;
}

export const MiniWindow: React.FC<MiniWindowProps> = ({
  printer,
  autoPrintEnabled,
  isDraggingOver,
  activeDoc,
  preview,
  sheetIndex,
  printing,
  justFinished,
  countdownRemainingMs,
  wechatCustomDir,
  onExitMiniMode,
  onPickFiles,
  onChangeSheet,
  onClearActive,
  onCancelCountdown,
  onPrintNow,
  onPreviewWeChatFile,
  onQuickPrintWeChatFile,
}) => {
  const [tab, setTab] = useState<"drop" | "wechat">("drop");
  const [wechatFiles, setWechatFiles] = useState<WeChatFileEntry[]>([]);
  const [loadingWeChat, setLoadingWeChat] = useState(false);

  const loadWeChat = useCallback(async () => {
    setLoadingWeChat(true);
    try {
      const list = await api.listRecentWeChatFiles(16);
      setWechatFiles(list);
    } finally {
      setLoadingWeChat(false);
    }
  }, []);

  useEffect(() => {
    if (tab === "wechat") {
      void loadWeChat();
    }
  }, [tab, wechatCustomDir, loadWeChat]);

  useEffect(() => {
    if (isDraggingOver || countdownRemainingMs !== null || printing) {
      setTab("drop");
    }
  }, [isDraggingOver, countdownRemainingMs, printing]);

  const totalSheets = preview?.totalSheets ?? activeDoc?.pageCount ?? 1;

  return (
    /* Material Compact Adaptive Single-Pane + Apple Tahoe Liquid Glass + Fluent 4px spacing (p-3 gap-3) */
    <div className="h-screen w-screen apple-tahoe-canvas flex flex-col p-3 gap-3 overflow-hidden">
      {/* Header (32px sm row) */}
      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center gap-2 min-w-0">
          <div className="w-8 h-8 rounded-[10px] bg-white/85 border border-white/95 p-1 flex items-center justify-center shrink-0 shadow-xs">
            <img
              src="/app-icon.png"
              alt="CopyTool"
              className="w-full h-full object-contain select-none"
              draggable={false}
            />
          </div>
          <span className="text-[13px] font-semibold text-[#1D1D1F] truncate">
            {printer?.name ?? "CopyTool"}
          </span>
        </div>
        <GlassButton
          size="sm"
          material="clear"
          pull={false}
          iconPosition="start"
          onClick={onExitMiniMode}
          className="px-3 text-[#1D1D1F]"
          icon={<Maximize2 />}
        >
          展开
        </GlassButton>
      </div>

      {/* Apple Liquid Glass Segmented Lens Tabs (cohesive translucent glass track & elevated glass pill) */}
      <GlassTabs
        aria-label="小窗视图"
        surface="liquid"
        size="sm"
        value={tab}
        onValueChange={setTab}
        highlightClassName="bg-white/85 backdrop-blur-md ring-1 ring-white/95 shadow-[0_2px_8px_rgba(15,23,42,0.09),inset_0_1px_0_rgba(255,255,255,0.98)]"
        className="w-full [&>[role=radio]]:flex-1 bg-white/45 backdrop-blur-md ring-1 ring-black/[0.06] shadow-[inset_0_1px_2px_rgba(15,23,42,0.04)]"
        options={[
          { value: "drop", label: "拖放与预览" },
          { value: "wechat", label: "微信文件" },
        ]}
      />

      {/* Body */}
      {tab === "wechat" ? (
        <div className="flex-1 min-h-0 rounded-[22px] apple-panel flex flex-col overflow-hidden">
          <div className="px-4 py-2.5 border-b border-black/[0.06] flex items-center justify-between">
            <span className="text-[12px] font-semibold text-[#515154]">
              最近微信文档 ({wechatFiles.length})
            </span>
            <button
              type="button"
              onClick={() => void loadWeChat()}
              className="w-6 h-6 rounded-full hover:bg-black/[0.06] flex items-center justify-center text-[#515154] cursor-pointer"
              title="刷新微信列表"
            >
              <RefreshCw
                className={`w-3.5 h-3.5 ${loadingWeChat ? "animate-spin" : ""}`}
              />
            </button>
          </div>
          <div className="flex-1 overflow-y-auto p-3 space-y-2">
            {wechatFiles.length === 0 ? (
              <div className="h-full flex flex-col items-center justify-center text-center px-4 text-[#86868B]">
                <MessageCircle className="w-8 h-8 mb-2 opacity-30" />
                <div className="text-[12.5px] font-medium text-[#515154]">
                  暂无微信文档
                </div>
                <div className="text-[11px] mt-1">
                  在微信中接收并下载文件后将显示在此处
                </div>
              </div>
            ) : (
              wechatFiles.map((f) => {
                const Icon = extIcon(f.ext);
                return (
                  <div
                    key={f.path}
                    className="rounded-[14px] p-2.5 bg-white/85 hover:bg-white border border-black/[0.05] flex items-center justify-between gap-2 transition-colors"
                  >
                    <div
                      onClick={() => {
                        onPreviewWeChatFile(f.path);
                        setTab("drop");
                      }}
                      className="flex items-center gap-2.5 min-w-0 flex-1 cursor-pointer"
                    >
                      <div className="w-7 h-7 rounded-[9px] bg-[#34C759]/14 text-[#1E8E3E] flex items-center justify-center shrink-0">
                        <Icon className="w-3.5 h-3.5" />
                      </div>
                      <div className="min-w-0 flex-1">
                        <div
                          className="text-[12px] font-medium text-[#1D1D1F] truncate"
                          title={f.fileName}
                        >
                          {f.fileName}
                        </div>
                        <div className="text-[10.5px] text-[#86868B]">
                          {f.ext.toUpperCase()} · {formatRelative(f.modifiedAt)}
                        </div>
                      </div>
                    </div>
                    <div className="flex items-center gap-1.5 shrink-0">
                      <button
                        type="button"
                        onClick={() => {
                          onPreviewWeChatFile(f.path);
                          setTab("drop");
                        }}
                        className="h-7 px-2.5 rounded-full apple-glass-btn text-[#1D1D1F] hover:text-[#007AFF] text-[11px] font-medium cursor-pointer"
                      >
                        预览
                      </button>
                      <button
                        type="button"
                        onClick={() => {
                          onQuickPrintWeChatFile(f.path);
                          setTab("drop");
                        }}
                        className="h-7 px-2.5 rounded-full apple-glass-btn-blue text-white text-[11px] font-medium cursor-pointer"
                      >
                        打印
                      </button>
                    </div>
                  </div>
                );
              })
            )}
          </div>
        </div>
      ) : (
        <div
          className={`flex-1 min-h-0 rounded-[22px] apple-panel flex flex-col items-center justify-center p-4 text-center overflow-hidden transition-all ${
            isDraggingOver ? "ring-2 ring-[#007AFF] drag-active-ring" : ""
          }`}
        >
          {printing ? (
            <div className="space-y-2">
              <Loader2 className="w-8 h-8 text-[#007AFF] animate-spin mx-auto" />
              <div className="text-[13px] font-semibold text-[#1D1D1F]">
                正在发送至打印机...
              </div>
              <div className="text-[11px] text-[#86868B] truncate max-w-[260px]">
                {activeDoc?.fileName}
              </div>
            </div>
          ) : justFinished ? (
            <div className="space-y-2">
              <CheckCircle2 className="w-10 h-10 text-[#34C759] mx-auto" />
              <div className="text-[14px] font-semibold text-[#1E8E3E]">
                已成功发送打印
              </div>
              <div className="text-[11.5px] text-[#86868B]">
                可继续拖入或切换微信文件
              </div>
            </div>
          ) : activeDoc ? (
            <div className="w-full h-full flex flex-col items-center justify-between gap-2.5">
              <div className="w-full flex items-center justify-between gap-2 px-1">
                <span
                  className="text-[12px] font-semibold text-[#1D1D1F] truncate"
                  title={activeDoc.fileName}
                >
                  {activeDoc.fileName}
                </span>
                <div className="flex items-center gap-1 shrink-0">
                  {totalSheets > 1 && (
                    <>
                      <button
                        type="button"
                        disabled={sheetIndex <= 0}
                        onClick={() => onChangeSheet(sheetIndex - 1)}
                        className="w-5 h-5 rounded-full hover:bg-black/[0.08] disabled:opacity-30 flex items-center justify-center text-[#515154] cursor-pointer"
                        title="上一张"
                      >
                        <ChevronLeft className="w-3.5 h-3.5" />
                      </button>
                      <span className="text-[11px] text-[#515154] tabular-nums">
                        {Math.min(sheetIndex + 1, totalSheets)}/{totalSheets}
                      </span>
                      <button
                        type="button"
                        disabled={sheetIndex >= totalSheets - 1}
                        onClick={() => onChangeSheet(sheetIndex + 1)}
                        className="w-5 h-5 rounded-full hover:bg-black/[0.08] disabled:opacity-30 flex items-center justify-center text-[#515154] cursor-pointer"
                        title="下一张"
                      >
                        <ChevronRight className="w-3.5 h-3.5" />
                      </button>
                    </>
                  )}
                  <button
                    type="button"
                    onClick={onClearActive}
                    className="w-5 h-5 rounded-full hover:bg-[#FF3B30]/12 text-[#86868B] hover:text-[#FF3B30] flex items-center justify-center cursor-pointer"
                    title="清空当前文档"
                  >
                    <X className="w-3.5 h-3.5" />
                  </button>
                </div>
              </div>

              <div className="flex-1 min-h-0 w-full rounded-[16px] bg-black/[0.04] flex items-center justify-center p-2 overflow-hidden">
                {preview ? (
                  <img
                    src={preview.imageDataUrl}
                    alt="小窗预览"
                    className="max-h-full max-w-full rounded-[4px] bg-white shadow-md object-contain"
                    draggable={false}
                  />
                ) : (
                  <Loader2 className="w-6 h-6 text-[#007AFF] animate-spin" />
                )}
              </div>

              {countdownRemainingMs !== null ? (
                <div className="w-full flex items-center gap-2">
                  <GlassButton
                    size="sm"
                    material="tinted"
                    pull={false}
                    iconPosition="start"
                    onClick={onCancelCountdown}
                    className="flex-1 bg-[#FF3B30] text-white"
                    icon={<PauseCircle />}
                  >
                    取消 {(countdownRemainingMs / 1000).toFixed(1)}s
                  </GlassButton>
                  <GlassButton
                    size="sm"
                    material="tinted"
                    pull={false}
                    onClick={onPrintNow}
                    className="flex-1 bg-[#007AFF] text-white"
                  >
                    立即打印
                  </GlassButton>
                </div>
              ) : (
                <div className="w-full flex items-center">
                  <GlassButton
                    size="sm"
                    material="tinted"
                    pull={false}
                    iconPosition="start"
                    onClick={onPrintNow}
                    className="w-full bg-[#007AFF] text-white"
                    icon={<Printer />}
                  >
                    立即打印
                  </GlassButton>
                </div>
              )}
            </div>
          ) : (
            <div className="space-y-2.5 px-3 max-w-full overflow-hidden">
              <button
                type="button"
                onClick={onPickFiles}
                className="w-14 h-14 mx-auto rounded-[18px] bg-[#007AFF]/12 hover:bg-[#007AFF]/20 text-[#007AFF] flex items-center justify-center cursor-pointer transition-colors shadow-[inset_0_1px_0_rgba(255,255,255,0.65)]"
                title="点击选择文件"
              >
                <UploadCloud className="w-7 h-7" strokeWidth={1.8} />
              </button>
              <div className="text-[14.5px] font-semibold text-[#1D1D1F]">
                {isDraggingOver ? "松手立即预览打印" : "把文件拖到这里"}
              </div>
              <div className="text-[11.5px] leading-relaxed text-[#86868B]">
                {autoPrintEnabled
                  ? "已开启自动打印 · 可切到「微信文件」快捷预览"
                  : "拖入即看纸张效果 · 或切到「微信文件」速打"}
              </div>
            </div>
          )}
        </div>
      )}
    </div>
  );
};
