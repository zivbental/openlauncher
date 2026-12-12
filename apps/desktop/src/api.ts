import { invoke } from "@tauri-apps/api/core";

export interface DaemonStatus {
  endpoint_id: string;
  endpoint_addr_json: string;
  data_dir: string;
  index_url: string;
  installed_count: number;
  seeding_count: number;
}

export interface GameSummary {
  id: string;
  publisher_slug: string;
  slug: string;
  name: string;
  description?: string | null;
  latest_version?: string | null;
  latest_release_id?: string | null;
  total_size: number;
  active_seeders: number;
  updated_at: string;
}

export interface DownloadProgressSnapshot {
  game_id: string;
  release_id: string;
  version: string;
  stage: string;
  total_chunks: number;
  completed_chunks: number;
  reused_chunks: number;
  p2p_chunks: number;
  webseed_chunks: number;
  bytes_downloaded: number;
  bytes_total: number;
  active_peers: number;
  error?: string | null;
}

export interface InstalledGameRecord {
  game_id: string;
  release_id: string;
  name: string;
  version: string;
  install_dir: string;
  total_size: number;
  seeding: boolean;
  installed_at: string;
}

const HTTP_FALLBACK = "http://127.0.0.1:45820/v1/daemon";

function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

async function httpJson<T>(path: string, init?: RequestInit): Promise<T> {
  const resp = await fetch(`${HTTP_FALLBACK}${path}`, {
    headers: { "Content-Type": "application/json" },
    ...init,
  });
  if (!resp.ok) {
    const text = await resp.text();
    throw new Error(text || `HTTP ${resp.status}`);
  }
  if (resp.status === 204) {
    return undefined as T;
  }
  return resp.json() as Promise<T>;
}

export const launcherApi = {
  async getStatus(): Promise<DaemonStatus> {
    if (isTauriRuntime()) return invoke("get_daemon_status");
    return httpJson("/status");
  },

  async setIndexUrl(indexUrl: string): Promise<DaemonStatus> {
    if (isTauriRuntime()) return invoke("set_index_url", { indexUrl });
    return httpJson("/status");
  },

  async fetchCatalog(): Promise<GameSummary[]> {
    if (isTauriRuntime()) return invoke("fetch_catalog");
    return httpJson("/catalog");
  },

  async listInstalled(): Promise<InstalledGameRecord[]> {
    if (isTauriRuntime()) return invoke("list_installed");
    return httpJson("/installed");
  },

  async listDownloads(): Promise<DownloadProgressSnapshot[]> {
    if (isTauriRuntime()) return invoke("list_downloads");
    return httpJson("/downloads");
  },

  async installGame(gameId: string): Promise<InstalledGameRecord> {
    if (isTauriRuntime()) return invoke("install_game", { gameId });
    return httpJson("/install", {
      method: "POST",
      body: JSON.stringify({ game_id: gameId }),
    });
  },

  async launchGame(gameId: string): Promise<void> {
    if (isTauriRuntime()) {
      await invoke("launch_game", { gameId });
      return;
    }
    await httpJson(`/launch/${gameId}`, { method: "POST" });
  },

  async setSeeding(gameId: string, seeding: boolean): Promise<void> {
    if (isTauriRuntime()) {
      await invoke("set_seeding", { gameId, seeding });
      return;
    }
    await httpJson(`/seeding/${gameId}`, {
      method: "POST",
      body: JSON.stringify({ seeding }),
    });
  },

  async uninstallGame(gameId: string): Promise<void> {
    if (isTauriRuntime()) {
      await invoke("uninstall_game", { gameId });
      return;
    }
    await httpJson(`/installed/${gameId}`, { method: "DELETE" });
  },
};

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KiB", "MiB", "GiB"];
  let value = bytes / 1024;
  let idx = 0;
  while (value >= 1024 && idx < units.length - 1) {
    value /= 1024;
    idx++;
  }
  return `${value.toFixed(1)} ${units[idx]}`;
}
