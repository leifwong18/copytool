import React from "react";
import {
  FileText,
  Image as ImageIcon,
  FileSpreadsheet,
  Plus,
  Trash2,
  X,
  CheckCircle2,
  Loader2,
  AlertCircle,
  ClipboardPaste,
  ArrowUp,
  ArrowDown,
  Combine,
  CreditCard,
  Receipt,
} from "lucide-react";
import { GlassButton } from "@/components/liquid-glass";
import type { DocumentKind, LoadedDocumentInfo } from "../types";

export type QueueItemStatus = "ready" | "printing" | "done" | "error";

export interface QueueItem {
  doc: LoadedDocumentInfo;
  status: QueueItemStatus;
  error?: string;
}

interface FileQueuePanelProps {
  items: QueueItem[];
  activeDocId: string | null;
  onSelect: (docId: string) => void;
  onRemove: (docId: string) => void;
  onMove: (docId: string, direction: -1 | 1) => void;
  onClearAll: () => void;
  onAddFiles: () => void;
  onPasteClipboard: () => void;
  onMergeAll: (mode: "id_card" | "invoice" | "merge") => void;
}

function docIcon(kind: DocumentKind) {
  switch (kind) {
    case "image":
      return ImageIcon;
    case "office":
      return FileSpreadsheet;
    default:
      return FileText;
  }
}

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export const FileQueuePanel: React.FC<FileQueuePanelProps> = ({
  items,
  activeDocId,
  onSelect,
  onRemove,
  onMove,
  onClearAll,
  onAddFiles,
  onPasteClipboard,
  onMergeAll,
}) => {
  return (
    /* Ant Design 24-column left rail (hidden on tiny <md or stacked, col-span-6 on md, col-span-5 on lg+) */
    <aside className="hidden md:flex md:col-span-6 lg:col-span-5 flex-col min-h-0 rounded-[28px] apple-panel overflow-hidden">
      {/* Carbon 16px header padding, Fluent 8px action gap */}
      <div className="px-4 py-3 border-b border-black/[0.06] flex items-center justify-between gap-2">
        <div className="text-[13.5px] font-semibold tracking-[-0.01em] text-[#1D1D1F]">
          打印队列 ({items.length})
        </div>
        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={onAddFiles}
            title="继续添加文件"
            className="w-7 h-7 rounded-full flex items-center justify-center hover:bg-[#007AFF]/12 text-[#007AFF] cursor-pointer transition-colors"
          >
            <Plus className="w-4 h-4" />
          </button>
          <button
            type="button"
            onClick={onPasteClipboard}
            title="粘贴剪贴板 (Ctrl+V)"
            className="w-7 h-7 rounded-full flex items-center justify-center hover:bg-black/[0.06] text-[#515154] cursor-pointer transition-colors"
          >
            <ClipboardPaste className="w-3.5 h-3.5" />
          </button>
          <button
            type="button"
            onClick={onClearAll}
            title="清空队列"
            className="w-7 h-7 rounded-full flex items-center justify-center hover:bg-[#FF3B30]/12 text-[#86868B] hover:text-[#FF3B30] cursor-pointer transition-colors"
          >
            <Trash2 className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>

      {/* Multi-file smart merge, invoice 2-up & ID-card 2-up Liquid Glass controls */}
      {items.length >= 2 && (() => {
        const hasInvoice = items.some((it) => it.doc.isLikelyInvoice);
        const allPdfs = items.every((it) => it.doc.kind === "pdf");
        const preferInvoice = hasInvoice || allPdfs;
        return (
          <div className="px-3 pt-3 pb-1 flex items-center gap-2">
            {preferInvoice ? (
              <GlassButton
                size="sm"
                material="tinted"
                pull={false}
                iconPosition="start"
                onClick={() => onMergeAll("invoice")}
                title="将多张电子发票一键拼成 A4 一纸两票，并自动添加居中裁剪虚线"
                className="flex-1 bg-[#007AFF] text-white px-2.5 text-[12px]"
                icon={<Receipt />}
              >
                发票2合1
              </GlassButton>
            ) : (
              <GlassButton
                size="sm"
                material="tinted"
                pull={false}
                iconPosition="start"
                onClick={() => onMergeAll("id_card")}
                title="将多张图片（如身份证正反面）一键拼到一张 A4 纸上"
                className="flex-1 bg-[#007AFF] text-white px-2.5 text-[12px]"
                icon={<CreditCard />}
              >
                证件2合1
              </GlassButton>
            )}
            <GlassButton
              size="sm"
              material="clear"
              pull={false}
              iconPosition="start"
              onClick={() => onMergeAll("merge")}
              title="合并全部文档为一份多页任务"
              className="flex-1 text-[#1D1D1F] px-2.5 text-[12px]"
              icon={<Combine />}
            >
              合并
            </GlassButton>
          </div>
        );
      })()}

      {/* Atlassian Design item spacing: p-3 container, space-y-2 (8px) stack, p-3 (12px) row, gap-3 (12px) columns */}
      <div className="flex-1 overflow-y-auto p-3 space-y-2">
        {items.map((item, idx) => {
          const active = item.doc.id === activeDocId;
          const Icon = docIcon(item.doc.kind);
          return (
            <div
              key={item.doc.id}
              onClick={() => onSelect(item.doc.id)}
              className={`group rounded-[16px] p-3 cursor-pointer transition-all ${
                active
                  ? "bg-[#007AFF]/12 ring-1 ring-[#007AFF]/25 text-[#007AFF]"
                  : "bg-white/55 hover:bg-white/85 text-[#1D1D1F]"
              }`}
            >
              <div className="flex items-start gap-3">
                {item.doc.thumbnailDataUrl ? (
                  <div className="w-10 h-13 rounded-[8px] overflow-hidden bg-white ring-1 ring-black/8 shadow-xs shrink-0 flex items-center justify-center">
                    <img
                      src={item.doc.thumbnailDataUrl}
                      alt=""
                      className="w-full h-full object-contain"
                      draggable={false}
                    />
                  </div>
                ) : (
                  <div
                    className={`w-10 h-12 rounded-[10px] flex items-center justify-center shrink-0 ${
                      active
                        ? "bg-[#007AFF] text-white"
                        : "bg-black/[0.06] text-[#515154]"
                    }`}
                  >
                    <Icon className="w-4 h-4" />
                  </div>
                )}

                <div className="min-w-0 flex-1 flex flex-col gap-1">
                  <div
                    className="text-[13px] font-medium truncate leading-snug"
                    title={item.doc.fileName}
                  >
                    {item.doc.fileName}
                  </div>
                  <div className="text-[11px] text-[#86868B] flex items-center gap-1.5 flex-wrap">
                    <span>{item.doc.pageCount} 页</span>
                    <span>·</span>
                    <span>{formatSize(item.doc.fileSizeBytes)}</span>
                    {item.doc.isLikelyInvoice && (
                      <span className="px-1.5 py-0.2 rounded-full bg-[#007AFF]/12 text-[#007AFF] text-[10px] font-medium">
                        发票
                      </span>
                    )}
                    {item.doc.isSpreadsheet && (
                      <span className="px-1.5 py-0.2 rounded-full bg-[#34C759]/14 text-[#1E8E3E] text-[10px] font-medium">
                        表格
                      </span>
                    )}
                  </div>
                  {item.status === "printing" && (
                    <div className="flex items-center gap-1 text-[11px] text-[#007AFF] font-medium">
                      <Loader2 className="w-3 h-3 animate-spin" />
                      正在发送...
                    </div>
                  )}
                  {item.status === "done" && (
                    <div className="flex items-center gap-1 text-[11px] text-[#34C759] font-medium">
                      <CheckCircle2 className="w-3 h-3" />
                      已发送打印
                    </div>
                  )}
                  {item.status === "error" && (
                    <div
                      className="flex items-center gap-1 text-[11px] text-[#FF3B30] truncate"
                      title={item.error}
                    >
                      <AlertCircle className="w-3 h-3 shrink-0" />
                      <span className="truncate">{item.error || "打印失败"}</span>
                    </div>
                  )}
                </div>

                <div className="flex flex-col items-center gap-1 opacity-0 group-hover:opacity-100 transition-opacity shrink-0">
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      onRemove(item.doc.id);
                    }}
                    title="移除"
                    className="w-5 h-5 rounded-full flex items-center justify-center hover:bg-[#FF3B30]/14 text-[#86868B] hover:text-[#FF3B30] cursor-pointer"
                  >
                    <X className="w-3.5 h-3.5" />
                  </button>
                  {items.length > 1 && (
                    <div className="flex items-center gap-0.5">
                      <button
                        type="button"
                        disabled={idx === 0}
                        onClick={(e) => {
                          e.stopPropagation();
                          onMove(item.doc.id, -1);
                        }}
                        title="上移"
                        className="w-4 h-4 rounded-full flex items-center justify-center hover:bg-black/10 disabled:opacity-25 cursor-pointer"
                      >
                        <ArrowUp className="w-3 h-3" />
                      </button>
                      <button
                        type="button"
                        disabled={idx === items.length - 1}
                        onClick={(e) => {
                          e.stopPropagation();
                          onMove(item.doc.id, 1);
                        }}
                        title="下移"
                        className="w-4 h-4 rounded-full flex items-center justify-center hover:bg-black/10 disabled:opacity-25 cursor-pointer"
                      >
                        <ArrowDown className="w-3 h-3" />
                      </button>
                    </div>
                  )}
                </div>
              </div>
            </div>
          );
        })}
      </div>
    </aside>
  );
};
