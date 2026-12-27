import React from "react";
import {
  X,
  RotateCcw,
  Trash2,
  CheckCircle2,
  AlertCircle,
  Clock,
  Printer,
} from "lucide-react";
import type { HistoryEntry } from "../types";

interface HistoryDrawerProps {
  open: boolean;
  entries: HistoryEntry[];
  onClose: () => void;
  onReprint: (entry: HistoryEntry) => void;
  onClear: () => void;
}

function formatTime(iso: string): string {
  try {
    const d = new Date(iso);
    return d.toLocaleString("zh-CN", {
      month: "2-digit",
      day: "2-digit",
      hour: "2-digit",
      minute: "2-digit",
    });
  } catch {
    return iso;
  }
}

export const HistoryDrawer: React.FC<HistoryDrawerProps> = ({
  open,
  entries,
  onClose,
  onReprint,
  onClear,
}) => {
  if (!open) return null;

  return (
    <div
      onClick={onClose}
      className="fixed inset-0 z-50 flex justify-end bg-[#E9EFF8]/60 backdrop-blur-md"
    >
      <div
        onClick={(e) => e.stopPropagation()}
        className="w-full max-w-md h-full apple-tahoe-canvas border-l border-white/85 shadow-2xl flex flex-col"
      >
        <div className="px-5 py-4 border-b border-black/[0.06] bg-white/55 backdrop-blur-xl flex items-center justify-between">
          <div>
            <h2 className="text-[17px] font-semibold text-[#1D1D1F]">打印历史</h2>
            <p className="text-[12px] text-[#86868B]">
              一键重新加载并再次打印近期文件
            </p>
          </div>
          <div className="flex items-center gap-2">
            {entries.length > 0 && (
              <button
                type="button"
                onClick={onClear}
                className="h-8 px-3 rounded-full bg-[#FF3B30]/12 hover:bg-[#FF3B30] text-[#FF3B30] hover:text-white border border-[#FF3B30]/20 text-[12px] font-medium flex items-center gap-1.5 cursor-pointer transition-colors"
              >
                <Trash2 className="w-3.5 h-3.5" />
                清空
              </button>
            )}
            <button
              type="button"
              onClick={onClose}
              aria-label="关闭历史"
              title="关闭 (Esc)"
              className="w-8 h-8 rounded-full apple-glass-btn text-[#515154] flex items-center justify-center cursor-pointer"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>

        {/* Atlassian 8px item stack, 12px padding, 12px gap */}
        <div className="flex-1 overflow-y-auto p-4 space-y-2">
          {entries.length === 0 ? (
            <div className="h-full flex flex-col items-center justify-center text-center text-[#86868B] p-8">
              <Clock className="w-10 h-10 mb-3 opacity-35" />
              <div className="text-sm font-medium text-[#515154]">暂无打印历史</div>
              <div className="text-xs mt-1">
                完成打印后会自动记录在这里，方便日后一键重打
              </div>
            </div>
          ) : (
            entries.map((entry) => {
              const ok = entry.status === "completed";
              return (
                <div
                  key={entry.id}
                  className="rounded-[16px] apple-glass-card hover:shadow-md p-3 transition-all"
                >
                  <div className="flex items-start justify-between gap-3">
                    <div className="min-w-0 flex-1 flex flex-col gap-1">
                      <div className="flex items-center gap-1.5">
                        {ok ? (
                          <CheckCircle2 className="w-4 h-4 text-[#34C759] shrink-0" />
                        ) : (
                          <AlertCircle className="w-4 h-4 text-[#FF3B30] shrink-0" />
                        )}
                        <span
                          className="text-[13.5px] font-medium text-[#1D1D1F] truncate"
                          title={entry.fileName}
                        >
                          {entry.fileName}
                        </span>
                      </div>
                      <div className="text-[11.5px] text-[#86868B] flex flex-wrap items-center gap-x-2 gap-y-0.5">
                        <span className="inline-flex items-center gap-1">
                          <Printer className="w-3 h-3" />
                          {entry.printerName}
                        </span>
                        <span>·</span>
                        <span>
                          {entry.pageCount} 张 × {entry.copies} 份
                        </span>
                        <span>·</span>
                        <span>{formatTime(entry.printedAt)}</span>
                      </div>
                      {entry.errorMessage && (
                        <div className="text-[11.5px] text-[#FF3B30]">
                          {entry.errorMessage}
                        </div>
                      )}
                    </div>
                    <button
                      type="button"
                      onClick={() => onReprint(entry)}
                      className="h-8 px-3 rounded-full apple-glass-btn-blue text-white text-[12px] font-semibold flex items-center gap-1.5 shrink-0 cursor-pointer"
                    >
                      <RotateCcw className="w-3.5 h-3.5" />
                      重打
                    </button>
                  </div>
                </div>
              );
            })
          )}
        </div>
      </div>
    </div>
  );
};
