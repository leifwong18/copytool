import React, { useState } from "react";
import {
  Printer,
  Minus,
  Plus,
  Layers,
  Loader2,
  XCircle,
  RotateCcw,
  FileCheck2,
} from "lucide-react";
import { GlassButton, GlassTabs } from "@/components/liquid-glass";
import { Switch } from "@/components/liquid-glass/controls/Switch";
import { AppleGlassSelect } from "./AppleGlassSelect";
import { AppleGlassSlider } from "./AppleGlassSlider";
import type {
  ColorMode,
  DuplexMode,
  MarginPreset,
  NUpMode,
  Orientation,
  PageSubset,
  PrintProgressEvent,
  PrintQuality,
  PrintSettings,
  PrinterInfo,
  ScaleMode,
} from "../types";

interface ControlDockProps {
  settings: PrintSettings;
  printer: PrinterInfo | null;
  queueCount: number;
  totalSheets: number;
  activePageCount: number;
  printing: boolean;
  progress: PrintProgressEvent | null;
  pageRangeError?: string | null;
  onUpdateSettings: (patch: Partial<PrintSettings>) => void;
  onPrintCurrent: () => void;
  onPrintAll: () => void;
  onCancelPrint: () => void;
}

const FULL_TABS_CLASS =
  "w-full [&>[role=radio]]:flex-1 [&>[role=radio]]:px-1.5 bg-white/45 backdrop-blur-md ring-1 ring-black/[0.06] shadow-[inset_0_1px_2px_rgba(15,23,42,0.04)]";
const GLASS_TAB_HIGHLIGHT =
  "bg-white/85 backdrop-blur-md ring-1 ring-white/95 shadow-[0_2px_8px_rgba(15,23,42,0.09),inset_0_1px_0_rgba(255,255,255,0.98)]";

export const ControlDock: React.FC<ControlDockProps> = ({
  settings,
  printer,
  queueCount,
  totalSheets,
  activePageCount,
  printing,
  progress,
  pageRangeError,
  onUpdateSettings,
  onPrintCurrent,
  onPrintAll,
  onCancelPrint,
}) => {
  const [dockTab, setDockTab] = useState<"basic" | "advanced">("basic");

  const maxCopies = printer?.maxCopies ?? 99;
  const canDuplex = printer?.supportsDuplex ?? false;
  const hasAdvancedActive =
    settings.brightness !== 0 ||
    settings.contrast !== 0 ||
    settings.watermarkText.trim().length > 0 ||
    settings.mirrorHorizontal ||
    settings.showPageNumbers ||
    settings.pageSubset !== "all" ||
    settings.reverseOrder ||
    settings.pageRange.trim().length > 0 ||
    settings.whitenBackground ||
    settings.invoiceCutLine ||
    settings.excludedPages.length > 0 ||
    Object.keys(settings.perPageRotations).length > 0;

  const sheetsPerCopy =
    settings.duplex !== "simplex" && canDuplex
      ? Math.ceil(totalSheets / 2)
      : totalSheets;
  const physicalSheets = Math.max(1, sheetsPerCopy * settings.copies);
  const naiveSheets = Math.max(1, activePageCount * settings.copies);
  const savedSheets = Math.max(0, naiveSheets - physicalSheets);

  return (
    /* Ant Design 24-column right inspector (col-span-24 compact, col-span-7 md, col-span-6 lg+) */
    <aside className="col-span-24 md:col-span-7 lg:col-span-6 flex flex-col min-h-0 rounded-[28px] apple-panel overflow-hidden">
      {/* Apple Liquid Glass Segmented Lens Switcher (equal full-width tabs) */}
      <div className="px-4 py-3 border-b border-black/[0.06] shrink-0">
        <GlassTabs
          aria-label="参数分组"
          surface="liquid"
          size="sm"
          value={dockTab}
          onValueChange={setDockTab}
          highlightClassName={GLASS_TAB_HIGHLIGHT}
          className={FULL_TABS_CLASS}
          options={[
            { value: "basic", label: "基础打印" },
            {
              value: "advanced",
              label: hasAdvancedActive ? "高级增强 ·" : "高级增强",
            },
          ]}
        />
      </div>

      {/* Compact Fluent 4px / Carbon 16px body so all basic print options stay comfortably in view */}
      <div className="flex-1 overflow-y-auto px-4 py-3.5 space-y-3.5">
        {dockTab === "basic" ? (
          <>
            {/* 1. Copies */}
            <div>
              <div className="flex items-center justify-between mb-1.5">
                <label className="text-[12px] font-semibold text-[#515154]">
                  打印份数
                </label>
                {settings.copies > 1 && (
                  <label className="flex items-center gap-1.5 text-[11.5px] text-[#515154] cursor-pointer">
                    <input
                      type="checkbox"
                      checked={settings.collate}
                      onChange={(e) =>
                        onUpdateSettings({ collate: e.target.checked })
                      }
                      className="w-3.5 h-3.5 accent-[#007AFF] cursor-pointer"
                    />
                    逐份整理
                  </label>
                )}
              </div>
              <div className="flex items-center justify-between gap-2 bg-black/[0.045] rounded-full p-1">
                <button
                  type="button"
                  onClick={() =>
                    onUpdateSettings({ copies: Math.max(1, settings.copies - 1) })
                  }
                  disabled={settings.copies <= 1}
                  aria-label="减少份数"
                  className="w-7 h-7 rounded-full bg-white shadow-xs hover:bg-white/90 disabled:opacity-35 flex items-center justify-center text-[#1D1D1F] cursor-pointer transition-colors"
                >
                  <Minus className="w-3.5 h-3.5" />
                </button>
                <input
                  type="number"
                  min={1}
                  max={maxCopies}
                  value={settings.copies}
                  onChange={(e) => {
                    const v = parseInt(e.target.value, 10);
                    if (!Number.isNaN(v)) {
                      onUpdateSettings({
                        copies: Math.max(1, Math.min(maxCopies, v)),
                      });
                    }
                  }}
                  className="w-16 text-center text-[15px] font-semibold text-[#1D1D1F] bg-transparent outline-none tabular-nums"
                />
                <button
                  type="button"
                  onClick={() =>
                    onUpdateSettings({
                      copies: Math.min(maxCopies, settings.copies + 1),
                    })
                  }
                  disabled={settings.copies >= maxCopies}
                  aria-label="增加份数"
                  className="w-7 h-7 rounded-full bg-white shadow-xs hover:bg-white/90 disabled:opacity-35 flex items-center justify-center text-[#1D1D1F] cursor-pointer transition-colors"
                >
                  <Plus className="w-3.5 h-3.5" />
                </button>
              </div>
            </div>

            {/* 2. Color Mode */}
            <div>
              <label className="text-[12px] font-semibold text-[#515154] block mb-1.5">
                色彩模式
              </label>
              <GlassTabs
                aria-label="色彩模式"
                surface="liquid"
                size="sm"
                value={settings.colorMode}
                onValueChange={(v) =>
                  onUpdateSettings({ colorMode: v as ColorMode })
                }
                highlightClassName={GLASS_TAB_HIGHLIGHT}
                className={FULL_TABS_CLASS}
                options={[
                  { value: "color", label: "彩色" },
                  { value: "grayscale", label: "黑白省墨" },
                  { value: "high_contrast_bw", label: "清晰黑白" },
                ]}
              />
            </div>

            {/* 3. Duplex */}
            <div>
              <div className="flex items-center justify-between mb-1.5">
                <label className="text-[12px] font-semibold text-[#515154]">
                  单双面
                </label>
                {!canDuplex && (
                  <span className="text-[11px] text-[#86868B]">当前设备仅单面</span>
                )}
              </div>
              <div className={canDuplex ? "" : "opacity-55 pointer-events-none"}>
                <GlassTabs
                  aria-label="单双面"
                  surface="liquid"
                  size="sm"
                  value={settings.duplex}
                  onValueChange={(v) =>
                    onUpdateSettings({ duplex: v as DuplexMode })
                  }
                  highlightClassName={GLASS_TAB_HIGHLIGHT}
                  className={FULL_TABS_CLASS}
                  options={[
                    { value: "simplex", label: "单面" },
                    { value: "long_edge", label: "双面长边" },
                    { value: "short_edge", label: "双面短边" },
                  ]}
                />
              </div>
            </div>

            {/* 4. Paper Size & Orientation */}
            <div className="space-y-3 pt-3 border-t border-black/[0.06]">
              <div>
                <label className="text-[12px] font-semibold text-[#515154] block mb-1.5">
                  纸张尺寸
                </label>
                <AppleGlassSelect
                  value={String(settings.paperCode)}
                  onChange={(val) => {
                    const code = Number(val);
                    const found = printer?.paperSizes.find((p) => p.code === code);
                    if (found) {
                      onUpdateSettings({
                        paperCode: found.code,
                        paperWidthMm: found.widthMm,
                        paperHeightMm: found.heightMm,
                      });
                    }
                  }}
                  options={(printer?.paperSizes ?? []).map((ps) => ({
                    value: String(ps.code),
                    label: `${ps.name} (${Math.round(ps.widthMm)}×${Math.round(ps.heightMm)}mm)`,
                  }))}
                  className="w-full"
                />
              </div>

              <div>
                <label className="text-[12px] font-semibold text-[#515154] block mb-1.5">
                  纸张方向
                </label>
                <GlassTabs
                  aria-label="纸张方向"
                  surface="liquid"
                  size="sm"
                  value={settings.orientation}
                  onValueChange={(v) =>
                    onUpdateSettings({ orientation: v as Orientation })
                  }
                  highlightClassName={GLASS_TAB_HIGHLIGHT}
                  className={FULL_TABS_CLASS}
                  options={[
                    { value: "auto", label: "智能自动" },
                    { value: "portrait", label: "纵向" },
                    { value: "landscape", label: "横向" },
                  ]}
                />
              </div>
            </div>

            {/* 5. Scale & N-Up */}
            <div className="space-y-3 pt-3 border-t border-black/[0.06]">
              <div>
                <label className="text-[12px] font-semibold text-[#515154] block mb-1.5">
                  页面适配
                </label>
                <GlassTabs
                  aria-label="页面适配"
                  surface="liquid"
                  size="sm"
                  value={settings.scaleMode}
                  onValueChange={(v) =>
                    onUpdateSettings({ scaleMode: v as ScaleMode })
                  }
                  highlightClassName={GLASS_TAB_HIGHLIGHT}
                  className={FULL_TABS_CLASS}
                  options={[
                    { value: "fit", label: "防切边" },
                    { value: "fill", label: "铺满纸张" },
                    { value: "actual", label: "原尺寸" },
                  ]}
                />
              </div>

              <div>
                <label className="text-[12px] font-semibold text-[#515154] flex items-center gap-1.5 mb-1.5">
                  <Layers className="w-3.5 h-3.5 text-[#86868B]" />
                  多页拼版
                </label>
                <GlassTabs
                  aria-label="多页拼版"
                  surface="liquid"
                  size="sm"
                  value={settings.nUp}
                  onValueChange={(v) => onUpdateSettings({ nUp: v as NUpMode })}
                  highlightClassName={GLASS_TAB_HIGHLIGHT}
                  className={FULL_TABS_CLASS}
                  options={[
                    { value: "one", label: "单页" },
                    { value: "two", label: "2合1" },
                    { value: "four", label: "4合1" },
                  ]}
                />
              </div>
            </div>
          </>
        ) : (
          <>
            {/* Output Quality */}
            <div>
              <label className="text-[12px] font-semibold text-[#515154] block mb-1.5">
                打印质量 (DPI)
              </label>
              <GlassTabs
                aria-label="打印质量"
                surface="liquid"
                size="sm"
                value={settings.printQuality}
                onValueChange={(v) =>
                  onUpdateSettings({ printQuality: v as PrintQuality })
                }
                highlightClassName={GLASS_TAB_HIGHLIGHT}
                className={FULL_TABS_CLASS}
                options={[
                  { value: "draft", label: "极速 150" },
                  { value: "standard", label: "标准 300" },
                  { value: "high", label: "精细 600" },
                ]}
              />
            </div>

            {/* Margins */}
            <div>
              <label className="text-[12px] font-semibold text-[#515154] block mb-1.5">
                页边距
              </label>
              <GlassTabs
                aria-label="页边距"
                surface="liquid"
                size="sm"
                value={settings.marginPreset}
                onValueChange={(v) =>
                  onUpdateSettings({ marginPreset: v as MarginPreset })
                }
                highlightClassName={GLASS_TAB_HIGHLIGHT}
                className={FULL_TABS_CLASS}
                options={[
                  { value: "none", label: "无" },
                  { value: "narrow", label: "窄" },
                  { value: "normal", label: "标准" },
                  { value: "wide", label: "宽" },
                  { value: "custom", label: "自定" },
                ]}
              />
              {settings.marginPreset === "custom" && (
                <div className="mt-2.5">
                  <AppleGlassSlider
                    label="自定义边距"
                    min={0}
                    max={40}
                    step={1}
                    unit=" mm"
                    value={settings.customMarginMm}
                    onChange={(v) => onUpdateSettings({ customMarginMm: v })}
                  />
                </div>
              )}
            </div>

            {/* Page range & Odd/Even */}
            <div className="space-y-3 pt-3 border-t border-black/[0.06]">
              <div>
                <label className="text-[12px] font-semibold text-[#515154] block mb-1.5">
                  指定页码（如 1-3, 5）
                </label>
                <input
                  type="text"
                  placeholder="留空默认打印全部页面"
                  value={settings.pageRange}
                  onChange={(e) =>
                    onUpdateSettings({ pageRange: e.target.value })
                  }
                  className={`w-full h-9 px-3 rounded-[12px] bg-white/85 border text-[12.5px] outline-none ${
                    pageRangeError
                      ? "border-[#FF3B30] text-[#FF3B30]"
                      : "border-black/[0.09] focus:border-[#007AFF]"
                  }`}
                />
                {pageRangeError && (
                  <div className="mt-1 text-[11px] text-[#FF3B30]">
                    {pageRangeError}
                  </div>
                )}
              </div>

              <div>
                <label className="text-[12px] font-semibold text-[#515154] block mb-1.5">
                  奇偶页筛选
                </label>
                <GlassTabs
                  aria-label="奇偶页筛选"
                  surface="liquid"
                  size="sm"
                  value={settings.pageSubset}
                  onValueChange={(v) =>
                    onUpdateSettings({ pageSubset: v as PageSubset })
                  }
                  highlightClassName={GLASS_TAB_HIGHLIGHT}
                  className={FULL_TABS_CLASS}
                  options={[
                    { value: "all", label: "全部" },
                    { value: "odd", label: "仅奇数" },
                    { value: "even", label: "仅偶数" },
                  ]}
                />
              </div>
            </div>

            {/* Crisp Apple Liquid Glass Sliders for Brightness & Contrast */}
            <div className="space-y-3 pt-3 border-t border-black/[0.06]">
              <AppleGlassSlider
                label="图像亮度"
                min={-50}
                max={50}
                step={5}
                value={settings.brightness}
                onChange={(v) => onUpdateSettings({ brightness: v })}
              />

              <AppleGlassSlider
                label="图像对比度"
                min={-50}
                max={50}
                step={5}
                value={settings.contrast}
                onChange={(v) => onUpdateSettings({ contrast: v })}
              />

              <div>
                <label className="text-[12px] font-semibold text-[#515154] block mb-1.5">
                  斜向文字水印
                </label>
                <input
                  type="text"
                  placeholder="例如：内部资料 / 仅供审核"
                  value={settings.watermarkText}
                  onChange={(e) =>
                    onUpdateSettings({ watermarkText: e.target.value })
                  }
                  className="w-full h-9 px-3 rounded-[12px] bg-white/85 border border-black/[0.09] text-[12.5px] outline-none focus:border-[#007AFF]"
                />
                {settings.watermarkText.trim() && (
                  <div className="mt-2.5">
                    <AppleGlassSlider
                      label="水印浓度"
                      min={6}
                      max={50}
                      step={2}
                      unit="%"
                      value={settings.watermarkOpacity}
                      onChange={(v) => onUpdateSettings({ watermarkOpacity: v })}
                    />
                  </div>
                )}
              </div>
            </div>

            {/* Cleanly right-aligned Apple Liquid Glass Switches (subtle tactile glass sheen, no jarring pop) */}
            <div className="space-y-2.5 pt-3 border-t border-black/[0.06]">
              <div className="flex items-center justify-between gap-3">
                <div className="flex items-center gap-1.5 min-w-0">
                  <span className="text-[12.5px] text-[#1D1D1F] font-medium">
                    拍照去灰底漂白
                  </span>
                  <span className="text-[10px] px-1.5 py-0.2 rounded-full bg-[#007AFF]/12 text-[#007AFF] font-medium shrink-0">
                    扫件推荐
                  </span>
                </div>
                <Switch
                  size="sm"
                  theme="light"
                  color="#007AFF"
                  label=""
                  lensScale={1.14}
                  refraction={8}
                  knobBounce={0.14}
                  checked={settings.whitenBackground}
                  onChange={(v) => onUpdateSettings({ whitenBackground: v })}
                />
              </div>
              <div className="flex items-center justify-between gap-3">
                <span className="text-[12.5px] text-[#1D1D1F]">
                  2合1 居中裁剪虚线
                </span>
                <Switch
                  size="sm"
                  theme="light"
                  color="#34C759"
                  label=""
                  lensScale={1.14}
                  refraction={8}
                  knobBounce={0.14}
                  checked={settings.invoiceCutLine}
                  onChange={(v) => onUpdateSettings({ invoiceCutLine: v })}
                />
              </div>
              <div className="flex items-center justify-between gap-3">
                <span className="text-[12.5px] text-[#1D1D1F]">逆序打印（从末页开始）</span>
                <Switch
                  size="sm"
                  theme="light"
                  color="#34C759"
                  label=""
                  lensScale={1.14}
                  refraction={8}
                  knobBounce={0.14}
                  checked={settings.reverseOrder}
                  onChange={(v) => onUpdateSettings({ reverseOrder: v })}
                />
              </div>
              <div className="flex items-center justify-between gap-3">
                <span className="text-[12.5px] text-[#1D1D1F]">自动跳过空白页</span>
                <Switch
                  size="sm"
                  theme="light"
                  color="#34C759"
                  label=""
                  lensScale={1.14}
                  refraction={8}
                  knobBounce={0.14}
                  checked={settings.skipBlankPages}
                  onChange={(v) => onUpdateSettings({ skipBlankPages: v })}
                />
              </div>
              <div className="flex items-center justify-between gap-3">
                <span className="text-[12.5px] text-[#1D1D1F]">底部加注页码</span>
                <Switch
                  size="sm"
                  theme="light"
                  color="#34C759"
                  label=""
                  lensScale={1.14}
                  refraction={8}
                  knobBounce={0.14}
                  checked={settings.showPageNumbers}
                  onChange={(v) => onUpdateSettings({ showPageNumbers: v })}
                />
              </div>
              <div className="flex items-center justify-between gap-3">
                <span className="text-[12.5px] text-[#1D1D1F]">水平镜像翻转</span>
                <Switch
                  size="sm"
                  theme="light"
                  color="#34C759"
                  label=""
                  lensScale={1.14}
                  refraction={8}
                  knobBounce={0.14}
                  checked={settings.mirrorHorizontal}
                  onChange={(v) => onUpdateSettings({ mirrorHorizontal: v })}
                />
              </div>
            </div>

            {hasAdvancedActive && (
              <div className="pt-1">
                <GlassButton
                  size="sm"
                  material="clear"
                  pull={false}
                  iconPosition="start"
                  onClick={() =>
                    onUpdateSettings({
                      brightness: 0,
                      contrast: 0,
                      watermarkText: "",
                      watermarkOpacity: 16,
                      showPageNumbers: false,
                      mirrorHorizontal: false,
                      pageSubset: "all",
                      reverseOrder: false,
                      pageRange: "",
                      whitenBackground: false,
                      invoiceCutLine: false,
                      excludedPages: [],
                      perPageRotations: {},
                    })
                  }
                  className="w-full text-[#1D1D1F]"
                  icon={<RotateCcw />}
                >
                  重置高级设置
                </GlassButton>
              </div>
            )}
          </>
        )}
      </div>

      {/* Anchored 48px (lg) Apple Liquid Glass Primary Print CTA */}
      <div className="p-3.5 border-t border-black/[0.06] space-y-2 bg-white/40 shrink-0">
        {printing ? (
          <div className="space-y-2">
            <div className="rounded-[16px] bg-[#007AFF]/10 px-3.5 py-2.5">
              <div className="flex items-center gap-2 text-[12.5px] font-medium text-[#007AFF]">
                <Loader2 className="w-4 h-4 animate-spin shrink-0" />
                <span className="truncate">
                  {progress?.message || "正在发送至打印机..."}
                </span>
              </div>
              {progress && progress.totalPages > 0 && (
                <div className="mt-2 h-1.5 rounded-full bg-[#007AFF]/20 overflow-hidden">
                  <div
                    className="h-full bg-[#007AFF] rounded-full transition-all"
                    style={{
                      width: `${Math.round(
                        (progress.currentPage / progress.totalPages) * 100
                      )}%`,
                    }}
                  />
                </div>
              )}
            </div>
            <GlassButton
              size="md"
              material="tinted"
              pull={false}
              iconPosition="start"
              onClick={onCancelPrint}
              className="w-full bg-[#FF3B30] text-white"
              icon={<XCircle />}
            >
              取消打印
            </GlassButton>
          </div>
        ) : (
          <>
            <div className="flex items-center justify-between px-1 text-[11.5px] text-[#515154]">
              <span className="flex items-center gap-1 font-medium">
                <FileCheck2 className="w-3.5 h-3.5 text-[#007AFF]" />
                {activePageCount} 页 → 实耗{" "}
                <strong className="text-[#1D1D1F] tabular-nums">
                  {physicalSheets}
                </strong>{" "}
                张纸
              </span>
              {savedSheets > 0 ? (
                <span className="px-2 py-0.5 rounded-full bg-[#34C759]/14 text-[#1E8E3E] text-[10.5px] font-semibold">
                  省 {savedSheets} 张
                </span>
              ) : printer?.isVirtual ? (
                <span className="text-[10.5px] text-[#86868B]">虚拟打印机</span>
              ) : null}
            </div>
            <GlassButton
              size="lg"
              material="tinted"
              pull={false}
              iconPosition="start"
              disabled={!printer || Boolean(pageRangeError)}
              onClick={onPrintCurrent}
              className="w-full bg-[#007AFF] text-white font-semibold"
              icon={<Printer />}
            >
              立即打印（{physicalSheets} 张纸）
            </GlassButton>
            {queueCount > 1 && (
              <GlassButton
                size="md"
                material="clear"
                pull={false}
                disabled={!printer || Boolean(pageRangeError)}
                onClick={onPrintAll}
                className="w-full text-[#1D1D1F]"
              >
                批量打印全部 {queueCount} 个文件
              </GlassButton>
            )}
          </>
        )}
      </div>
    </aside>
  );
};
