import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  AppConfig,
  BallSyncPayload,
  HistoryEntry,
  LanTransferStatus,
  LoadFilesResult,
  LoadedDocumentInfo,
  PreviewResponse,
  PrintSettings,
  PrinterInfo,
  SystemCapabilities,
  WeChatFileEntry,
  WeChatStatus,
} from "./types";

export const api = {
  getCapabilities: () => invoke<SystemCapabilities>("get_capabilities"),

  listPrinters: () => invoke<PrinterInfo[]>("list_printers"),

  getConfig: () => invoke<AppConfig>("get_config"),

  saveConfig: (config: AppConfig) => invoke<void>("save_config", { config }),

  resetConfig: () => invoke<AppConfig>("reset_config"),

  setAlwaysOnTop: (enabled: boolean) =>
    invoke<boolean>("set_always_on_top", { enabled }),

  forceForeground: () => invoke<void>("force_foreground"),

  setFloatingBall: (visible: boolean, hideMain?: boolean) =>
    invoke<boolean>("set_floating_ball", { visible, hideMain }),

  openMainFromBall: (action?: string) =>
    invoke<void>("open_main_from_ball", { action }),

  ballTriggerFiles: (paths: string[]) =>
    invoke<void>("ball_trigger_files", { paths }),

  ballTriggerPaste: () => invoke<void>("ball_trigger_paste"),

  ballTriggerCancel: () => invoke<void>("ball_trigger_cancel"),

  ballSyncState: (payload: BallSyncPayload) =>
    invoke<void>("ball_sync_state", { payload }),

  getWeChatStatus: () => invoke<WeChatStatus>("get_wechat_status"),

  listRecentWeChatFiles: (limit?: number) =>
    invoke<WeChatFileEntry[]>("list_recent_wechat_files", { limit }),

  loadFiles: (paths: string[], silentBackground?: boolean) =>
    invoke<LoadFilesResult>("load_files", { paths, silentBackground }),

  pasteClipboard: () => invoke<LoadFilesResult>("paste_clipboard"),

  mergeDocuments: (docIds: string[], title: string) =>
    invoke<LoadedDocumentInfo>("merge_documents", { docIds, title }),

  loadTestPage: (printerName: string) =>
    invoke<LoadedDocumentInfo>("load_test_page", { printerName }),

  removeDocument: (docId: string) => invoke<void>("remove_document", { docId }),

  clearDocuments: () => invoke<void>("clear_documents"),

  getPageThumbnails: (docId: string, maxPages?: number) =>
    invoke<string[]>("get_page_thumbnails", { docId, maxPages }),

  startLanTransfer: () => invoke<LanTransferStatus>("start_lan_transfer"),

  stopLanTransfer: () => invoke<LanTransferStatus>("stop_lan_transfer"),

  getLanTransferStatus: () => invoke<LanTransferStatus>("get_lan_transfer_status"),

  renderPreview: (docId: string, sheetIndex: number, settings: PrintSettings) =>
    invoke<PreviewResponse>("render_preview", { docId, sheetIndex, settings }),

  printDocument: (docId: string, settings: PrintSettings) =>
    invoke<HistoryEntry>("print_document", { docId, settings }),

  cancelActivePrint: () => invoke<void>("cancel_active_print"),

  getHistory: () => invoke<HistoryEntry[]>("get_history"),

  clearHistory: () => invoke<void>("clear_history"),

  setContextMenu: (enabled: boolean) =>
    invoke<boolean>("set_context_menu", { enabled }),

  toggleLaunchOnStartup: (enabled: boolean) =>
    invoke<boolean>("toggle_launch_on_startup", { enabled }),

  relaunchAsAdmin: () => invoke<void>("relaunch_as_admin_cmd"),

  openConfigDir: () => invoke<void>("open_config_dir"),

  openExternalUrl: (url: string) => invoke<void>("open_external_url", { url }),

  setMiniMode: (mini: boolean, alwaysOnTop: boolean) =>
    invoke<void>("set_mini_mode", { mini, alwaysOnTop }),

  getPendingStartupFiles: () => invoke<string[]>("get_pending_startup_files"),

  pickFilesDialog: async (): Promise<string[]> => {
    const selected = await open({
      multiple: true,
      title: "选择要打印的文件",
      filters: [
        {
          name: "所有支持的打印格式",
          extensions: [
            "pdf",
            "jpg",
            "jpeg",
            "png",
            "webp",
            "bmp",
            "gif",
            "tif",
            "tiff",
            "doc",
            "docx",
            "xls",
            "xlsx",
            "ppt",
            "pptx",
            "wps",
            "et",
            "dps",
            "rtf",
            "txt",
            "md",
            "csv",
            "log",
            "json",
          ],
        },
        { name: "所有文件", extensions: ["*"] },
      ],
    });
    if (!selected) return [];
    return Array.isArray(selected) ? selected : [selected];
  },

  pickFolderDialog: async (): Promise<string | null> => {
    const selected = await open({
      directory: true,
      multiple: false,
      title: "选择自动打印热文件夹",
    });
    return typeof selected === "string" ? selected : null;
  },
};
