import { reactive, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import type { ServerConfig } from "../types";

export const MAX_PATH_HISTORY = 10;

const isWindowsPlatform =
  typeof navigator !== "undefined" &&
  (navigator.userAgent.toLowerCase().includes("windows") ||
    navigator.platform.toLowerCase().startsWith("win"));

function isRootPath(path: string): boolean {
  return path === "/" || path === "\\\\" || /^[a-zA-Z]:[/\\]$/.test(path);
}

/** 规范化分享路径：去除首尾空白、过滤非法控制字符，并移除非根路径末尾斜杠 */
export function normalizeSharePath(raw: string): string | null {
  const trimmed = raw.trim();
  if (!trimmed || /[\0\r\n]/.test(trimmed)) {
    return null;
  }

  let normalized = trimmed;
  while (
    !isRootPath(normalized) &&
    (normalized.endsWith("/") || normalized.endsWith("\\"))
  ) {
    normalized = normalized.slice(0, -1);
  }
  if (!normalized) {
    return null;
  }
  return normalized;
}

/** 生成用于路径去重的比较键（Windows 下统一分隔符并忽略大小写） */
export function pathDedupKey(normalized: string): string {
  if (isWindowsPlatform) {
    return normalized.replace(/\//g, "\\").toLowerCase();
  }
  return normalized;
}

export function useConfig() {
  const config = reactive<ServerConfig>({
    path: "",
    port: 8080,
    interfaces: "::",
    auth_username: "",
    auth_password: "",
    upload: false,
    mkdir: false,
    color_scheme: "squirrel",
    title: "miniserve",
    compress: "",
    hidden: false,
    random_route: false,
    readme: false,
    download: false,
    webdav: false,
    proxy: "",
    path_history: [],
  });

  async function loadConfig() {
    try {
      const saved = await invoke<ServerConfig>("load_config");
      if (saved) {
        // 兼容老版本配置：统一升级为双栈监听
        if (saved.interfaces === "0.0.0.0") {
          saved.interfaces = "::";
        }
        if (saved.port < 1024 || saved.port > 65535) {
          saved.port = 8080;
        }
        if (saved.proxy === undefined) {
          saved.proxy = "";
        }
        if (!Array.isArray(saved.path_history)) {
          saved.path_history = [];
        }
      }
      Object.assign(config, saved);
    } catch (e) {
      console.error("Failed to load config:", e);
    }
  }

  async function saveConfig() {
    try {
      await invoke("save_config", { config: { ...config } });
    } catch (e) {
      console.error("Save config failed:", e);
    }
  }

  // upload 关闭时联动关闭 mkdir
  watch(() => config.upload, (val) => {
    if (!val) config.mkdir = false;
  });

  // 500ms 防抖自动保存
  let saveTimeout: ReturnType<typeof setTimeout> | null = null;
  watch(
    config,
    () => {
      if (saveTimeout) clearTimeout(saveTimeout);
      saveTimeout = setTimeout(() => {
        saveTimeout = null;
        saveConfig();
      }, 500);
    },
    { deep: true }
  );

  function saveConfigNow() {
    if (saveTimeout) {
      clearTimeout(saveTimeout);
      saveTimeout = null;
    }
    void saveConfig();
  }

  function addPathHistory(rawPath: string) {
    const normalized = normalizeSharePath(rawPath);
    if (!normalized) return;

    const key = pathDedupKey(normalized);
    const filtered = config.path_history.filter((item) => {
      const itemNorm = normalizeSharePath(item);
      return itemNorm !== null && pathDedupKey(itemNorm) !== key;
    });
    config.path_history = [normalized, ...filtered].slice(0, MAX_PATH_HISTORY);
    saveConfigNow();
  }

  function removePathHistory(rawPath: string) {
    const normalized = normalizeSharePath(rawPath);
    const targetKey = normalized ? pathDedupKey(normalized) : null;
    const next = config.path_history.filter((item) => {
      if (item === rawPath) return false;
      if (!targetKey) return true;
      const itemNorm = normalizeSharePath(item);
      return itemNorm ? pathDedupKey(itemNorm) !== targetKey : true;
    });
    if (next.length === config.path_history.length) return;

    config.path_history = next;
    saveConfigNow();
  }

  function cleanup() {
    if (saveTimeout) {
      clearTimeout(saveTimeout);
      saveTimeout = null;
    }
  }

  return {
    config,
    loadConfig,
    saveConfig,
    addPathHistory,
    removePathHistory,
    cleanup,
  };
}
