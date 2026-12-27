import React, { useState, useRef, useEffect } from "react";
import {
  ChevronLeft,
  ChevronRight,
  ZoomIn,
  ZoomOut,
  RotateCw,
  AlertTriangle,
  PauseCircle,
  Play,
  Loader2,
  Eye,
  LayoutGrid,
  Receipt,
  FileSpreadsheet,
  Check,
  Ban,
  RotateCcw,
} from "lucide-react";
import { GlassButton } from "@/components/liquid-glass";
import { api } from "../api";
import type { LoadedDocumentInfo, PreviewResponse, PrintSettings } from "../types";

interface PaperPreviewProps {
  doc: LoadedDocumentInfo;
  preview: PreviewResponse | null;
  loadingPreview: boolean;
  sheetIndex: number;
  settings: PrintSettings;
  onChangeSheet: (index: number) => void;
  onRotate90: () => void;
  onUpdateSettings: (patch: Partial<PrintSettings>) => void;
  onApplyInvoiceMode: () => void;
  countdownRemainingMs: number | null;
  countdownTotalMs: number;
  onCancelCountdown: () => void;
  onPrintNow: () => void;
  guardBanner: string | null;
  isDraggingOver: boolean;
  defaultShowMarginGuide: boolean;
}

export const PaperPreview: React.FC<PaperPreviewProps> = ({
  doc,
  preview,
  loadingPreview,
  sheetIndex,
  settings,
  onChangeSheet,
  onRotate90,
  onUpdateSettings,
  onApplyInvoiceMode,
  countdownRemainingMs,
  countdownTotalMs,
  onCancelCountdown,
  onPrintNow,
  guardBanner,
  isDraggingOver,
  defaultShowMarginGuide,
}) => {
  const [zoom, setZoom] = useState(1);
  const [showMarginsGuide, setShowMarginsGuide] = useState(
    defaultShowMarginGuide
  );
  const [pageStripOpen, setPageStripOpen] = useState(false);
  const [thumbnails, setThumbnails] = useState<string[]>([]);
  const [loadingThumbs, setLoadingThumbs] = useState(false);
  const thumbDocIdRef = useRef<string | null>(null);
  const viewportRef = useRef<HTMLDivElement>(null);
  const [viewportSize, setViewportSize] = useState({ w: 560, h: 540 });

  useEffect(() => {
    setShowMarginsGuide(defaultShowMarginGuide);
  }, [defaultShowMarginGuide]);

  useEffect(() => {
    setZoom(1);
    if (thumbDocIdRef.current !== doc.id) {
      setThumbnails([]);
      thumbDocIdRef.current = null;
    }
  }, [doc.id]);

  useEffect(() => {
    if (!pageStripOpen || thumbDocIdRef.current === doc.id) return;
    let cancelled = false;
    setLoadingThumbs(true);
    api
      .getPageThumbnails(doc.id)
      .then((list) => {
        if (!cancelled) {
          setThumbnails(list);
          thumbDocIdRef.current = doc.id;
        }
      })
      .catch(() => {})
      .finally(() => {
        if (!cancelled) setLoadingThumbs(false);
      });
    return () => {
      cancelled = true;
    };
  }, [pageStripOpen, doc.id]);

  const excludedSet = new Set(settings.excludedPages);
  const perPageEditsCount =
    settings.excludedPages.length + Object.keys(settings.perPageRotations).length;

  const toggleExcludePage = (pageNum: number) => {
    const next = new Set(settings.excludedPages);
    if (next.has(pageNum)) {
      next.delete(pageNum);
    } else {
      // Always keep at least 1 active page so print output is never empty
      if (next.size + 1 >= doc.pageCount) return;
      next.add(pageNum);
    }
    onUpdateSettings({
      excludedPages: Array.from(next).sort((a, b) => a - b),
    });
  };

  const rotateSinglePage = (pageNum: number) => {
    const cur = settings.perPageRotations[pageNum] ?? 0;
    const nextDeg = (cur + 90) % 360;
    const nextMap: Record<number, number> = { ...settings.perPageRotations };
    if (nextDeg === 0) {
      delete nextMap[pageNum];
    } else {
      nextMap[pageNum] = nextDeg;
    }
    onUpdateSettings({ perPageRotations: nextMap });
  };

  // Measure the actual preview viewport so 100% fits cleanly and every Zoom In / Zoom Out step
  // changes exact pixel width & height proportionally without ever getting clamped by maxWidth.
  useEffect(() => {
    const el = viewportRef.current;
    if (!el) return;
    const update = () => {
      const rect = el.getBoundingClientRect();
      if (rect.width > 0 && rect.height > 0) {
        setViewportSize({ w: rect.width, h: rect.height });
      }
    };
    update();
    const ro = new ResizeObserver(update);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const totalSheets = preview?.totalSheets ?? doc.pageCount;
  const countdownPct =
    countdownRemainingMs !== null && countdownTotalMs > 0
      ? Math.max(0, Math.min(100, (countdownRemainingMs / countdownTotalMs) * 100))
      : 0;

  const paperAspect =
    preview && preview.paperWidthMm > 0 && preview.paperHeightMm > 0
      ? preview.paperWidthMm / preview.paperHeightMm
      : 210 / 297;

  const availW = Math.max(180, viewportSize.w - 56);
  const availH = Math.max(180, viewportSize.h - 104);
  let baseW = availW;
  let baseH = baseW / paperAspect;
  if (baseH > availH) {
    baseH = availH;
    baseW = baseH * paperAspect;
  }
  const sheetWidthPx = Math.max(96, Math.round(baseW * zoom));
  const sheetHeightPx = Math.max(96, Math.round(baseH * zoom));

  return (
    /* Ant Design 24-column center hero pane (col-span-24 on compact, col-span-11 on md, col-span-13 on lg+) */
    <section className="col-span-24 md:col-span-11 lg:col-span-13 flex flex-col min-h-0 min-w-0 relative overflow-hidden rounded-[28px] apple-panel">
      {/* Drag overlay */}
      {isDraggingOver && (
        <div className="absolute inset-3 z-40 rounded-[22px] border-2 border-dashed border-[#007AFF] bg-[#007AFF]/10 backdrop-blur-sm flex items-center justify-center pointer-events-none">
          <div className="px-6 py-4 rounded-[20px] bg-white/95 shadow-xl text-center">
            <div className="text-[15px] font-semibold text-[#007AFF]">
              松手添加到打印队列
            </div>
            <div className="text-xs text-[#515154] mt-1">
              支持同时拖入多个文件或文件夹
            </div>
          </div>
        </div>
      )}

      {/* Apple Blue Auto-Print Countdown Banner */}
      {countdownRemainingMs !== null && (
        <div className="mx-4 mt-4 mb-0 rounded-[20px] bg-[#007AFF] text-white px-4 py-3 shadow-[0_10px_28px_rgba(0,122,255,0.28)] shrink-0 z-20">
          <div className="flex items-center justify-between gap-3">
            <div className="flex items-center gap-3 min-w-0">
              <div className="w-9 h-9 rounded-full bg-white/20 flex items-center justify-center font-semibold text-[13px] tabular-nums shrink-0">
                {(countdownRemainingMs / 1000).toFixed(1)}s
              </div>
              <div className="min-w-0">
                <div className="text-[13.5px] font-semibold truncate">
                  自动打印即将开始 · {doc.fileName}
                </div>
                <div className="text-[11.5px] text-white/85">
                  按空格键或调整右侧参数即可暂停
                </div>
              </div>
            </div>
            <div className="flex items-center gap-2 shrink-0">
              <button
                type="button"
                onClick={onCancelCountdown}
                className="h-8 px-3.5 rounded-full bg-white/20 hover:bg-white/30 text-white text-[12px] font-medium flex items-center gap-1.5 transition-colors cursor-pointer"
              >
                <PauseCircle className="w-4 h-4" />
                取消 (Space)
              </button>
              <button
                type="button"
                onClick={onPrintNow}
                className="h-8 px-4 rounded-full bg-white text-[#007AFF] hover:bg-white/92 text-[12px] font-semibold flex items-center gap-1.5 transition-colors cursor-pointer"
              >
                <Play className="w-3.5 h-3.5 fill-current" />
                立即打印
              </button>
            </div>
          </div>
          <div className="mt-2.5 h-1 rounded-full bg-white/25 overflow-hidden">
            <div
              className="h-full bg-white rounded-full transition-[width] duration-100 ease-linear"
              style={{ width: `${countdownPct}%` }}
            />
          </div>
        </div>
      )}

      {/* Safety / Warning Banner */}
      {(guardBanner || doc.warning) && (
        <div className="mx-4 mt-4 rounded-[16px] bg-[#FF9500]/12 border border-[#FF9500]/25 px-4 py-2.5 flex items-center gap-2.5 text-[12.5px] text-[#9A5200] shrink-0">
          <AlertTriangle className="w-4 h-4 text-[#FF9500] shrink-0" />
          <span className="leading-snug">{guardBanner || doc.warning}</span>
        </div>
      )}

      {/* Smart Invoice 2-up Banner */}
      {doc.isLikelyInvoice && settings.nUp === "one" && !countdownRemainingMs && (
        <div className="mx-4 mt-3 rounded-[16px] bg-[#007AFF]/10 border border-[#007AFF]/22 px-3.5 py-2 flex items-center justify-between gap-3 text-[12px] text-[#0055B3] shrink-0">
          <div className="flex items-center gap-2 min-w-0">
            <Receipt className="w-4 h-4 text-[#007AFF] shrink-0" />
            <span className="truncate">
              识别到电子发票：可一键设为 A4 一纸两票 + 居中裁剪虚线
            </span>
          </div>
          <button
            type="button"
            onClick={onApplyInvoiceMode}
            className="h-7 px-3 rounded-full bg-[#007AFF] text-white text-[11.5px] font-semibold shrink-0 hover:bg-[#0068D6] transition-colors cursor-pointer"
          >
            一键发票拼版
          </button>
        </div>
      )}

      {/* Smart Excel Wide-Sheet Landscape Banner */}
      {doc.isSpreadsheet &&
        settings.orientation !== "landscape" &&
        !countdownRemainingMs && (
          <div className="mx-4 mt-3 rounded-[16px] bg-[#34C759]/12 border border-[#34C759]/25 px-3.5 py-2 flex items-center justify-between gap-3 text-[12px] text-[#1B6E30] shrink-0">
            <div className="flex items-center gap-2 min-w-0">
              <FileSpreadsheet className="w-4 h-4 text-[#34C759] shrink-0" />
              <span className="truncate">
                表格已自动按页宽防拆页；宽列报表建议切为横向打印更清晰
              </span>
            </div>
            <button
              type="button"
              onClick={() => onUpdateSettings({ orientation: "landscape" })}
              className="h-7 px-3 rounded-full bg-[#34C759] text-white text-[11.5px] font-semibold shrink-0 hover:bg-[#28A745] transition-colors cursor-pointer"
            >
              一键切横向
            </button>
          </div>
        )}

      {/* Paper Viewport — exact pixel dimensions scaled by `zoom` with generous shadow room so bottom never clips */}
      <div
        ref={viewportRef}
        className="flex-1 min-h-0 overflow-auto flex flex-col items-center px-5 pt-4 pb-8"
        onWheel={(e) => {
          if (e.ctrlKey) {
            e.preventDefault();
            const delta = e.deltaY < 0 ? 0.15 : -0.15;
            setZoom((z) => Math.max(0.4, Math.min(2.5, +(z + delta).toFixed(2))));
          }
        }}
      >
        <div className="relative m-auto flex flex-col items-center justify-center shrink-0">
          {preview && (
            <div className="mb-2.5 px-3 py-1 rounded-full bg-black/[0.05] text-[11.5px] font-medium text-[#515154] flex items-center gap-2">
              <span>
                {preview.paperWidthMm.toFixed(0)} × {preview.paperHeightMm.toFixed(0)} mm
              </span>
              <span>·</span>
              <span>{preview.isLandscape ? "横向" : "纵向"}</span>
              {preview.cropNeeded && (
                <>
                  <span>·</span>
                  <span className="text-[#FF9500]">铺满可能裁切边缘</span>
                </>
              )}
            </div>
          )}

          {/* Photorealistic Paper Sheet with exact zoomed pixel dimensions */}
          <div
            className="paper-sheet relative bg-white rounded-[4px] overflow-hidden shrink-0"
            style={{
              width: `${sheetWidthPx}px`,
              height: `${sheetHeightPx}px`,
              transition: "width 140ms ease-out, height 140ms ease-out",
            }}
          >
            {preview ? (
              <img
                src={preview.imageDataUrl}
                alt={`第 ${sheetIndex + 1} 张打印预览`}
                className="w-full h-full object-contain block select-none"
                draggable={false}
              />
            ) : (
              <div className="w-full h-full flex items-center justify-center bg-white text-[#007AFF]">
                <Loader2 className="w-7 h-7 animate-spin" />
              </div>
            )}

            {preview && showMarginsGuide && preview.marginLeftMm > 0 && (
              <div
                className="absolute pointer-events-none border border-dashed border-[#007AFF]/40"
                style={{
                  left: `${(preview.marginLeftMm / preview.paperWidthMm) * 100}%`,
                  right: `${(preview.marginRightMm / preview.paperWidthMm) * 100}%`,
                  top: `${(preview.marginTopMm / preview.paperHeightMm) * 100}%`,
                  bottom: `${(preview.marginBottomMm / preview.paperHeightMm) * 100}%`,
                }}
              />
            )}

            {loadingPreview && (
              <div className="absolute inset-0 bg-white/45 backdrop-blur-[2px] flex items-center justify-center">
                <div className="px-4 py-2 rounded-full bg-[#1D1D1F]/82 text-white text-xs font-medium flex items-center gap-2 shadow-lg">
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                  实时渲染中...
                </div>
              </div>
            )}
          </div>
        </div>
      </div>

      {/* Visual Page Selector Filmstrip (Exclude / Per-Page Rotate) */}
      {pageStripOpen && (
        <div className="mx-4 mb-2.5 rounded-[18px] bg-white/75 backdrop-blur-xl border border-black/[0.06] px-3 py-2.5 shrink-0 shadow-[0_6px_20px_rgba(15,23,42,0.06)]">
          <div className="flex items-center justify-between gap-2 mb-2">
            <div className="text-[11.5px] font-semibold text-[#515154] flex items-center gap-2">
              <span>可视化选页与单页旋转</span>
              <span className="font-normal text-[#86868B]">
                已选 {doc.pageCount - settings.excludedPages.length} / {doc.pageCount} 页
                {Object.keys(settings.perPageRotations).length > 0 &&
                  ` · ${Object.keys(settings.perPageRotations).length} 页已单独旋转`}
                {doc.pageCount > 60 && " · 缩略图展示前 60 页（其余页仍可点击剔除/旋转）"}
              </span>
            </div>
            {perPageEditsCount > 0 && (
              <button
                type="button"
                onClick={() =>
                  onUpdateSettings({ excludedPages: [], perPageRotations: {} })
                }
                className="text-[11px] font-medium text-[#007AFF] hover:underline flex items-center gap-1 cursor-pointer"
              >
                <RotateCcw className="w-3 h-3" />
                恢复全部
              </button>
            )}
          </div>

          {loadingThumbs ? (
            <div className="h-[92px] flex items-center justify-center gap-2 text-[12px] text-[#86868B]">
              <Loader2 className="w-4 h-4 animate-spin text-[#007AFF]" />
              正在生成页面缩略图...
            </div>
          ) : (
            <div className="flex items-center gap-2.5 overflow-x-auto pb-1">
              {Array.from({ length: doc.pageCount }, (_, i) => {
                const pageNum = i + 1;
                const isExcluded = excludedSet.has(pageNum);
                const rot = settings.perPageRotations[pageNum] ?? 0;
                const src = thumbnails[i];
                return (
                  <div
                    key={pageNum}
                    className={`relative shrink-0 w-[68px] rounded-[12px] p-1.5 border transition-all ${
                      isExcluded
                        ? "bg-black/[0.04] border-black/[0.08] opacity-55"
                        : "bg-white border-[#007AFF]/30 shadow-xs"
                    }`}
                  >
                    <button
                      type="button"
                      onClick={() => toggleExcludePage(pageNum)}
                      title={
                        isExcluded
                          ? `点击恢复打印第 ${pageNum} 页`
                          : `点击剔除第 ${pageNum} 页（不打印）`
                      }
                      className="w-full h-[64px] rounded-[7px] bg-[#F5F7FA] overflow-hidden flex items-center justify-center relative cursor-pointer"
                    >
                      {src ? (
                        <img
                          src={src}
                          alt={`第 ${pageNum} 页`}
                          className="max-w-full max-h-full object-contain transition-transform duration-150"
                          style={{
                            transform: rot ? `rotate(${rot}deg)` : undefined,
                          }}
                          draggable={false}
                        />
                      ) : (
                        <span className="text-[11px] text-[#86868B]">P{pageNum}</span>
                      )}
                      {isExcluded && (
                        <div className="absolute inset-0 bg-white/60 flex items-center justify-center">
                          <Ban className="w-5 h-5 text-[#FF3B30]" />
                        </div>
                      )}
                    </button>

                    <div className="mt-1 flex items-center justify-between px-0.5">
                      <button
                        type="button"
                        onClick={() => toggleExcludePage(pageNum)}
                        className={`text-[10.5px] font-semibold flex items-center gap-0.5 cursor-pointer ${
                          isExcluded ? "text-[#86868B] line-through" : "text-[#1D1D1F]"
                        }`}
                      >
                        {!isExcluded && (
                          <Check className="w-2.5 h-2.5 text-[#34C759]" />
                        )}
                        P{pageNum}
                      </button>
                      <button
                        type="button"
                        disabled={isExcluded}
                        onClick={() => rotateSinglePage(pageNum)}
                        title={`单独旋转第 ${pageNum} 页${rot ? `（当前 ${rot}°）` : ""}`}
                        className={`w-5 h-5 rounded-full flex items-center justify-center transition-colors cursor-pointer disabled:opacity-30 ${
                          rot > 0
                            ? "bg-[#007AFF]/14 text-[#007AFF]"
                            : "hover:bg-black/[0.06] text-[#515154]"
                        }`}
                      >
                        <RotateCw className="w-2.5 h-2.5" />
                      </button>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      )}

      {/* Bottom Liquid Glass 32px (sm) Single-Row Toolbar */}
      <div className="pt-1 pb-4 px-3 flex justify-center shrink-0">
        <div className="flex items-center gap-1.5 flex-nowrap justify-center">
          <GlassButton
            size="sm"
            material="clear"
            pull={false}
            disabled={sheetIndex <= 0}
            onClick={() => onChangeSheet(sheetIndex - 1)}
            aria-label="上一张"
            className="px-2 text-[#1D1D1F]"
            icon={<ChevronLeft />}
          />

          <div className="h-8 px-2.5 rounded-full bg-black/[0.05] text-[12px] font-medium text-[#1D1D1F] tabular-nums flex items-center shrink-0">
            {Math.min(sheetIndex + 1, totalSheets)}/{totalSheets}
          </div>

          <GlassButton
            size="sm"
            material="clear"
            pull={false}
            disabled={sheetIndex >= totalSheets - 1}
            onClick={() => onChangeSheet(sheetIndex + 1)}
            aria-label="下一张"
            className="px-2 text-[#1D1D1F]"
            icon={<ChevronRight />}
          />

          <GlassButton
            size="sm"
            material={pageStripOpen || perPageEditsCount > 0 ? "tinted" : "clear"}
            pull={false}
            iconPosition="start"
            onClick={() => setPageStripOpen((v) => !v)}
            title="可视化选页：点击剔除不需要打印的页面，或对单页单独旋转 90°"
            className={
              pageStripOpen || perPageEditsCount > 0
                ? "bg-[#007AFF] text-white px-2.5"
                : "px-2.5 text-[#1D1D1F]"
            }
            icon={<LayoutGrid />}
          >
            {perPageEditsCount > 0 ? `选页(${perPageEditsCount})` : "选页"}
          </GlassButton>

          <GlassButton
            size="sm"
            material="clear"
            pull={false}
            iconPosition="start"
            onClick={onRotate90}
            className="px-2.5 text-[#1D1D1F]"
            icon={<RotateCw />}
          >
            旋转
          </GlassButton>

          <GlassButton
            size="sm"
            material={showMarginsGuide ? "tinted" : "clear"}
            pull={false}
            iconPosition="start"
            onClick={() => setShowMarginsGuide((v) => !v)}
            className={
              showMarginsGuide
                ? "bg-[#007AFF] text-white px-2.5"
                : "px-2.5 text-[#1D1D1F]"
            }
            icon={<Eye />}
          >
            边距
          </GlassButton>

          <GlassButton
            size="sm"
            material="clear"
            pull={false}
            disabled={zoom <= 0.4}
            onClick={() => setZoom((z) => Math.max(0.4, +(z - 0.15).toFixed(2)))}
            aria-label="缩小"
            title="缩小预览"
            className="px-2 text-[#1D1D1F]"
            icon={<ZoomOut />}
          />

          <button
            type="button"
            onClick={() => setZoom(1)}
            className={`h-8 w-11 rounded-full text-[11.5px] font-medium tabular-nums cursor-pointer transition-colors shrink-0 ${
              zoom !== 1
                ? "bg-[#007AFF]/12 text-[#007AFF] hover:bg-[#007AFF]/20"
                : "text-[#515154] hover:text-[#007AFF]"
            }`}
            title="点击还原 100%（支持 Ctrl+滚轮缩放）"
          >
            {Math.round(zoom * 100)}%
          </button>

          <GlassButton
            size="sm"
            material="clear"
            pull={false}
            disabled={zoom >= 2.5}
            onClick={() => setZoom((z) => Math.min(2.5, +(z + 0.15).toFixed(2)))}
            aria-label="放大"
            title="放大预览"
            className="px-2 text-[#1D1D1F]"
            icon={<ZoomIn />}
          />
        </div>
      </div>
    </section>
  );
};
