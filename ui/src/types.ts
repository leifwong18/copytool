export type DocumentKind = "pdf" | "image" | "text" | "office" | "html";
export type Orientation = "auto" | "portrait" | "landscape";
export type ScaleMode = "fit" | "fill" | "actual";
export type ColorMode = "color" | "grayscale" | "high_contrast_bw";
export type DuplexMode = "simplex" | "long_edge" | "short_edge";
export type NUpMode = "one" | "two" | "four";
export type MarginPreset = "none" | "narrow" | "normal" | "wide" | "custom";
export type PrintQuality = "draft" | "standard" | "high";
export type PageSubset = "all" | "odd" | "even";
export type PrinterSeverity = "ready" | "busy" | "warning" | "error" | "offline";

export interface PaperSizeInfo {
  code: number;
  name: string;
  widthMm: number;
  heightMm: number;
}

export interface PrinterMarginsMm {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

export interface PrinterInfo {
  name: string;
  driverName: string;
  portName: string;
  isDefault: boolean;
  isVirtual: boolean;
  severity: PrinterSeverity;
  statusText: string;
  supportsColor: boolean;
  supportsDuplex: boolean;
  maxCopies: number;
  dpiX: number;
  dpiY: number;
  paperSizes: PaperSizeInfo[];
  defaultPaperCode: number;
  hardwareMarginsMm: PrinterMarginsMm;
}

export interface PrintSettings {
  printerName: string;
  paperCode: number;
  paperWidthMm: number;
  paperHeightMm: number;
  copies: number;
  orientation: Orientation;
  scaleMode: ScaleMode;
  colorMode: ColorMode;
  duplex: DuplexMode;
  nUp: NUpMode;
  marginPreset: MarginPreset;
  customMarginMm: number;
  pageRange: string;
  pageSubset: PageSubset;
  reverseOrder: boolean;
  collate: boolean;
  printQuality: PrintQuality;
  skipBlankPages: boolean;
  extraRotationDeg: number;
  mirrorHorizontal: boolean;
  brightness: number;
  contrast: number;
  watermarkText: string;
  watermarkOpacity: number;
  showPageNumbers: boolean;
  whitenBackground: boolean;
  invoiceCutLine: boolean;
  excludedPages: number[];
  perPageRotations: Record<number, number>;
}

export interface LanReceivedEntry {
  fileName: string;
  path: string;
  sizeBytes: number;
  receivedAt: string;
}

export interface LanTransferStatus {
  running: boolean;
  url: string | null;
  ip: string | null;
  port: number | null;
  received: LanReceivedEntry[];
}

export interface PageMeta {
  index: number;
  widthPt: number;
  heightPt: number;
}

export interface LoadedDocumentInfo {
  id: string;
  fileName: string;
  sourcePath: string;
  kind: DocumentKind;
  pageCount: number;
  pages: PageMeta[];
  sha256: string;
  fileSizeBytes: number;
  warning?: string | null;
  thumbnailDataUrl?: string | null;
  isLikelyInvoice?: boolean;
  isSpreadsheet?: boolean;
  loadedAt: string;
}

export interface LoadFilesResult {
  loaded: LoadedDocumentInfo[];
  errors: string[];
  duplicateWarnings: { docId: string; fileName: string; secondsAgo: number }[];
}

export interface PreviewResponse {
  imageDataUrl: string;
  sheetIndex: number;
  totalSheets: number;
  selectedPageCount: number;
  paperWidthMm: number;
  paperHeightMm: number;
  isLandscape: boolean;
  marginLeftMm: number;
  marginTopMm: number;
  marginRightMm: number;
  marginBottomMm: number;
  cropNeeded: boolean;
  pageRangeError?: string | null;
}

export interface AppConfig {
  autoPrintEnabled: boolean;
  autoPrintCountdownSecs: number;
  autoPrintMaxPagesGuard: number;
  duplicateGuardSecs: number;
  theme: "system" | "light" | "dark";
  hotFolderPath: string | null;
  hotFolderEnabled: boolean;
  lastPrintSettings: PrintSettings;
  alwaysOnTop: boolean;
  forceForegroundOnIncoming: boolean;
  miniAlwaysOnTop: boolean;
  closeToTray: boolean;
  soundFeedback: boolean;
  autoClearAfterPrint: boolean;
  previewDpi: number;
  showMarginGuide: boolean;
  wechatWatchEnabled: boolean;
  wechatAutoPrint: boolean;
  wechatCustomDir: string | null;
  floatingBallEnabled: boolean;
  requestAdminOnStartup: boolean;
  hardwareGpuDisabled: boolean;
}

export interface WeChatFileEntry {
  path: string;
  fileName: string;
  ext: string;
  sizeBytes: number;
  modifiedAt: string;
}

export interface WeChatStatus {
  detectedDirs: string[];
  watchEnabled: boolean;
  autoPrint: boolean;
  customDir: string | null;
}

export interface BallSyncPayload {
  status: "idle" | "countdown" | "printing" | "done" | "wechat_alert";
  label: string;
  countdownSecs: number | null;
  countdownPct: number | null;
  printerName: string;
  wechatWatchEnabled: boolean;
  autoPrintEnabled: boolean;
}

export interface HistoryEntry {
  id: string;
  fileName: string;
  sourcePath: string;
  sha256: string;
  printerName: string;
  pageCount: number;
  copies: number;
  colorMode: ColorMode;
  duplex: DuplexMode;
  nUp: NUpMode;
  status: string;
  errorMessage?: string | null;
  printedAt: string;
}

export interface PrintProgressEvent {
  jobId: string;
  docId: string;
  fileName: string;
  currentPage: number;
  totalPages: number;
  stage: string;
  message: string;
  finished: boolean;
  error?: string | null;
}

export interface SystemCapabilities {
  pdfiumAvailable: boolean;
  contextMenuRegistered: boolean;
  launchOnStartup: boolean;
  isAdmin: boolean;
  appVersion: string;
  configDir: string;
}
