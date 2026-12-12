import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  DaemonStatus,
  DownloadProgressSnapshot,
  GameSummary,
  InstalledGameRecord,
  formatBytes,
  launcherApi,
} from "./api";
import {
  GameArtwork,
  IconArrowLeft,
  IconCopy,
  IconDownload,
  IconHeart,
  IconLibrary,
  IconPeers,
  IconPlay,
  IconSearch,
  IconShield,
  IconStore,
  IconTerminal,
  PlatformBadges,
} from "./artwork";
import { CatalogGame, formatPrice, mergeLiveAndMockCatalog } from "./mockCatalog";

type NavTab = "store" | "library" | "downloads" | "wishlist" | "publish";
type DiscoverySubTab = "trending" | "seeded" | "multiplayer" | "rated";

interface SimulatedInstall {
  gameId: string;
  name: string;
  version: string;
  sizeBytes: number;
  seeding: boolean;
  installedAt: string;
}

const GENRE_CHIPS = [
  "All",
  "Free to Play",
  "Co-op P2P",
  "Action",
  "Roguelike",
  "Sci-Fi",
  "Strategy",
  "AI-Published",
];

const STORAGE_SIM_INSTALLS = "openlauncher.sim_installs.v1";
const STORAGE_WISHLIST = "openlauncher.wishlist.v1";

function loadJson<T>(key: string, fallback: T): T {
  try {
    const raw = localStorage.getItem(key);
    return raw ? (JSON.parse(raw) as T) : fallback;
  } catch {
    return fallback;
  }
}

export default function App() {
  const [nav, setNav] = useState<NavTab>("store");
  const [selectedGameId, setSelectedGameId] = useState<string | null>(null);
  const [selectedLibraryId, setSelectedLibraryId] = useState<string | null>(null);

  const [status, setStatus] = useState<DaemonStatus | null>(null);
  const [liveGames, setLiveGames] = useState<GameSummary[]>([]);
  const [installedLive, setInstalledLive] = useState<InstalledGameRecord[]>([]);
  const [downloads, setDownloads] = useState<DownloadProgressSnapshot[]>([]);

  const [simInstalls, setSimInstalls] = useState<SimulatedInstall[]>(() =>
    loadJson(STORAGE_SIM_INSTALLS, [
      {
        gameId: "ironveil/aetherfall",
        name: "Aetherfall: Echoes of Rust",
        version: "1.4.2",
        sizeBytes: 2_840_000_000,
        seeding: true,
        installedAt: "2026-11-26T18:10:00Z",
      },
      {
        gameId: "neural-canvas/chrono-weaver",
        name: "Chrono Weaver",
        version: "0.7.5",
        sizeBytes: 245_000_000,
        seeding: true,
        installedAt: "2026-11-27T11:20:00Z",
      },
    ])
  );
  const [wishlist, setWishlist] = useState<string[]>(() =>
    loadJson(STORAGE_WISHLIST, ["solstice-works/starlight-foundry", "deepwater/abyssal-signal"])
  );
  const [simDownloads, setSimDownloads] = useState<DownloadProgressSnapshot[]>([]);

  const [searchQuery, setSearchQuery] = useState("");
  const [liveOnly, setLiveOnly] = useState(false);
  const [activeGenre, setActiveGenre] = useState("All");
  const [discoveryTab, setDiscoveryTab] = useState<DiscoverySubTab>("trending");
  const [heroIndex, setHeroIndex] = useState(0);
  const [heroPaused, setHeroPaused] = useState(false);
  const [hoveredPreviewId, setHoveredPreviewId] = useState<string | null>(null);
  const [detailShotIdx, setDetailShotIdx] = useState(0);
  const [libraryFilter, setLibraryFilter] = useState("");

  const [busyGame, setBusyGame] = useState<string | null>(null);
  const [toast, setToast] = useState<{ kind: "ok" | "err"; text: string } | null>(null);
  const [indexUrlDraft, setIndexUrlDraft] = useState("http://127.0.0.1:8080");

  const searchInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    localStorage.setItem(STORAGE_SIM_INSTALLS, JSON.stringify(simInstalls));
  }, [simInstalls]);

  useEffect(() => {
    localStorage.setItem(STORAGE_WISHLIST, JSON.stringify(wishlist));
  }, [wishlist]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey && e.key.toLowerCase() === "k") || (e.key === "/" && document.activeElement?.tagName !== "INPUT")) {
        e.preventDefault();
        searchInputRef.current?.focus();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const showToast = useCallback((kind: "ok" | "err", text: string) => {
    setToast({ kind, text });
  }, []);

  useEffect(() => {
    if (!toast) return;
    const t = setTimeout(() => setToast(null), 4500);
    return () => clearTimeout(t);
  }, [toast]);

  const refreshDaemon = useCallback(async () => {
    try {
      const [st, inst, dls] = await Promise.all([
        launcherApi.getStatus(),
        launcherApi.listInstalled(),
        launcherApi.listDownloads(),
      ]);
      setStatus(st);
      setInstalledLive(inst);
      setDownloads(dls);
    } catch {
      // Daemon might be starting up.
    }
    try {
      const cat = await launcherApi.fetchCatalog();
      setLiveGames(cat);
    } catch {
      // Index API optional when offline.
    }
  }, []);

  useEffect(() => {
    void refreshDaemon();
    const timer = setInterval(() => void refreshDaemon(), 2500);
    return () => clearInterval(timer);
  }, [refreshDaemon]);

  const catalog = useMemo(() => mergeLiveAndMockCatalog(liveGames), [liveGames]);
  const catalogMap = useMemo(() => new Map(catalog.map((g) => [g.id, g])), [catalog]);

  const liveInstalledMap = useMemo(
    () => new Map(installedLive.map((r) => [r.game_id, r])),
    [installedLive]
  );
  const simInstalledMap = useMemo(
    () => new Map(simInstalls.map((r) => [r.gameId, r])),
    [simInstalls]
  );

  const featuredGames = useMemo(() => {
    const feat = catalog.filter((g) => g.featured);
    return feat.slice(0, 5);
  }, [catalog]);

  useEffect(() => {
    if (heroPaused || featuredGames.length <= 1 || nav !== "store" || selectedGameId) return;
    const timer = setInterval(() => {
      setHeroIndex((i) => (i + 1) % featuredGames.length);
    }, 6000);
    return () => clearInterval(timer);
  }, [heroPaused, featuredGames.length, nav, selectedGameId]);

  const safeHeroIdx = featuredGames.length > 0 ? heroIndex % featuredGames.length : 0;
  const heroGame = featuredGames[safeHeroIdx] ?? catalog[0];

  const liveCatalogGames = useMemo(() => catalog.filter((g) => g.source === "live"), [catalog]);

  const filteredCatalog = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return catalog.filter((g) => {
      if (liveOnly && g.source !== "live") return false;
      if (activeGenre !== "All" && !g.genres.includes(activeGenre)) return false;
      if (!q) return true;
      return (
        g.name.toLowerCase().includes(q) ||
        g.publisherName.toLowerCase().includes(q) ||
        g.tagline.toLowerCase().includes(q) ||
        g.genres.some((gen) => gen.toLowerCase().includes(q))
      );
    });
  }, [catalog, liveOnly, activeGenre, searchQuery]);

  const discoveryList = useMemo(() => {
    const copy = [...catalog];
    switch (discoveryTab) {
      case "seeded":
        copy.sort((a, b) => b.activeSeeders - a.activeSeeders);
        break;
      case "multiplayer":
        return copy.filter((g) => g.genres.includes("Co-op P2P")).slice(0, 7);
      case "rated":
        copy.sort((a, b) => b.reviewScore - a.reviewScore);
        break;
      case "trending":
      default:
        copy.sort((a, b) => (a.source === "live" ? -1 : b.source === "live" ? 1 : b.reviewCount - a.reviewCount));
        break;
    }
    return copy.slice(0, 7);
  }, [catalog, discoveryTab]);

  const previewGame =
    (hoveredPreviewId ? catalogMap.get(hoveredPreviewId) : null) ??
    discoveryList[0] ??
    catalog[0];

  const combinedLibrary = useMemo(() => {
    const liveItems = installedLive.map((rec) => ({
      gameId: rec.game_id,
      name: rec.name,
      version: rec.version,
      sizeBytes: rec.total_size,
      seeding: rec.seeding,
      installDir: rec.install_dir,
      isLive: true,
      meta: catalogMap.get(rec.game_id),
    }));
    const liveIds = new Set(liveItems.map((i) => i.gameId));
    const simItems = simInstalls
      .filter((s) => !liveIds.has(s.gameId))
      .map((s) => ({
        gameId: s.gameId,
        name: s.name,
        version: s.version,
        sizeBytes: s.sizeBytes,
        seeding: s.seeding,
        installDir: `Showcase Sandbox (~/.openlauncher/showcase/${s.gameId.replace("/", "__")})`,
        isLive: false,
        meta: catalogMap.get(s.gameId),
      }));
    return [...liveItems, ...simItems];
  }, [installedLive, simInstalls, catalogMap]);

  const filteredLibrary = useMemo(() => {
    const q = libraryFilter.trim().toLowerCase();
    if (!q) return combinedLibrary;
    return combinedLibrary.filter(
      (item) =>
        item.name.toLowerCase().includes(q) || item.gameId.toLowerCase().includes(q)
    );
  }, [combinedLibrary, libraryFilter]);

  const activeLibraryItem =
    combinedLibrary.find((i) => i.gameId === selectedLibraryId) ?? combinedLibrary[0] ?? null;

  const allDownloads = useMemo(() => [...downloads, ...simDownloads], [downloads, simDownloads]);

  const totalMeshSeeders = useMemo(
    () => catalog.reduce((acc, g) => acc + g.activeSeeders, 0),
    [catalog]
  );

  function isGameInstalled(gameId: string): boolean {
    return liveInstalledMap.has(gameId) || simInstalledMap.has(gameId);
  }

  function needsLiveUpdate(game: CatalogGame): boolean {
    const live = liveInstalledMap.get(game.id);
    return Boolean(live && live.version !== game.version);
  }

  function toggleWishlist(gameId: string) {
    setWishlist((prev) =>
      prev.includes(gameId) ? prev.filter((id) => id !== gameId) : [...prev, gameId]
    );
  }

  async function handleInstall(game: CatalogGame) {
    if (game.source === "live") {
      setBusyGame(game.id);
      showToast("ok", `Dialing iroh swarm for ${game.name} v${game.version}...`);
      try {
        const rec = await launcherApi.installGame(game.id);
        showToast("ok", `Installed ${rec.name} v${rec.version} (BLAKE3 verified & seeding).`);
        await refreshDaemon();
      } catch (err) {
        showToast("err", err instanceof Error ? err.message : String(err));
      } finally {
        setBusyGame(null);
      }
      return;
    }

    // Showcase simulated P2P FastCDC chunk transfer
    setBusyGame(game.id);
    showToast("ok", `Simulated swarm transfer started for ${game.name}...`);
    const totalChunks = Math.min(game.chunkCount, 240);
    let step = 0;
    const timer = setInterval(() => {
      step++;
      const completed = Math.min(totalChunks, Math.round((step / 8) * totalChunks));
      const snap: DownloadProgressSnapshot = {
        game_id: game.id,
        release_id: game.releaseId,
        version: game.version,
        stage: completed >= totalChunks ? "completed" : "downloading",
        total_chunks: totalChunks,
        completed_chunks: completed,
        reused_chunks: Math.round(totalChunks * 0.08),
        p2p_chunks: Math.max(0, completed - Math.round(totalChunks * 0.08)),
        webseed_chunks: 0,
        bytes_downloaded: Math.round((completed / totalChunks) * game.sizeBytes),
        bytes_total: game.sizeBytes,
        active_peers: Math.min(24, game.activeSeeders),
      };
      setSimDownloads((prev) => [snap, ...prev.filter((d) => d.game_id !== game.id)]);
      if (step >= 8) {
        clearInterval(timer);
        setSimInstalls((prev) => [
          {
            gameId: game.id,
            name: game.name,
            version: game.version,
            sizeBytes: game.sizeBytes,
            seeding: true,
            installedAt: new Date().toISOString(),
          },
          ...prev.filter((i) => i.gameId !== game.id),
        ]);
        setBusyGame(null);
        showToast("ok", `${game.name} added to your Library (showcase swarm simulation).`);
      }
    }, 180);
  }

  async function handleLaunch(gameId: string, isLive: boolean, name: string) {
    if (isLive) {
      try {
        await launcherApi.launchGame(gameId);
        showToast("ok", `Launched ${name}.`);
      } catch (err) {
        showToast("err", err instanceof Error ? err.message : String(err));
      }
    } else {
      showToast("ok", `${name} is a catalog showcase title. Install Neon Pong to launch a live build!`);
    }
  }

  async function handleToggleSeeding(gameId: string, isLive: boolean, next: boolean) {
    if (isLive) {
      try {
        await launcherApi.setSeeding(gameId, next);
        await refreshDaemon();
      } catch (err) {
        showToast("err", err instanceof Error ? err.message : String(err));
      }
    } else {
      setSimInstalls((prev) =>
        prev.map((s) => (s.gameId === gameId ? { ...s, seeding: next } : s))
      );
    }
  }

  async function handleUninstall(gameId: string, isLive: boolean, name: string) {
    if (isLive) {
      try {
        await launcherApi.uninstallGame(gameId);
        await refreshDaemon();
        showToast("ok", `Uninstalled ${name}.`);
      } catch (err) {
        showToast("err", err instanceof Error ? err.message : String(err));
      }
    } else {
      setSimInstalls((prev) => prev.filter((s) => s.gameId !== gameId));
      setSimDownloads((prev) => prev.filter((d) => d.game_id !== gameId));
      showToast("ok", `Removed ${name} from showcase library.`);
    }
  }

  function openGameDetail(gameId: string) {
    setSelectedGameId(gameId);
    setDetailShotIdx(0);
    setNav("store");
  }

  async function copyText(label: string, val: string) {
    try {
      await navigator.clipboard.writeText(val);
      showToast("ok", `Copied ${label} to clipboard.`);
    } catch {
      showToast("err", "Clipboard unavailable.");
    }
  }

  async function handleSaveIndexUrl() {
    const trimmed = indexUrlDraft.trim();
    if (!trimmed) return;
    try {
      const next = await launcherApi.setIndexUrl(trimmed);
      setStatus(next);
      showToast("ok", `Switched Index API to ${next.index_url}.`);
      await refreshDaemon();
    } catch (err) {
      showToast("err", err instanceof Error ? err.message : String(err));
    }
  }

  const detailGame = selectedGameId ? catalogMap.get(selectedGameId) ?? null : null;
  const activeTransfer = allDownloads.find((d) => d.stage === "downloading" || d.stage === "verifying");

  return (
    <div className="app-frame">
      <div className="main-layout">
        {/* LEFT SIDEBAR RAIL */}
        <aside className="sidebar">
          <div className="brand" onClick={() => { setNav("store"); setSelectedGameId(null); }}>
            <div className="brand-mark">
              <span className="brand-orb" />
            </div>
            <div>
              <div className="brand-title">OPENLAUNCHER</div>
              <div className="brand-sub">P2P Game Mesh · v0.1</div>
            </div>
          </div>

          <nav className="nav-list">
            <button
              className={nav === "store" && !selectedGameId ? "nav-item active" : "nav-item"}
              onClick={() => { setNav("store"); setSelectedGameId(null); }}
            >
              <IconStore />
              <span>Storefront</span>
            </button>
            <button
              className={nav === "library" ? "nav-item active" : "nav-item"}
              onClick={() => { setNav("library"); setSelectedGameId(null); }}
            >
              <IconLibrary />
              <span>Library</span>
              <span className="nav-badge">{combinedLibrary.length}</span>
            </button>
            <button
              className={nav === "downloads" ? "nav-item active" : "nav-item"}
              onClick={() => { setNav("downloads"); setSelectedGameId(null); }}
            >
              <IconDownload />
              <span>Swarm &amp; Transfers</span>
              {allDownloads.length > 0 && <span className="nav-badge accent">{allDownloads.length}</span>}
            </button>
            <button
              className={nav === "wishlist" ? "nav-item active" : "nav-item"}
              onClick={() => { setNav("wishlist"); setSelectedGameId(null); }}
            >
              <IconHeart />
              <span>Wishlist</span>
              {wishlist.length > 0 && <span className="nav-badge">{wishlist.length}</span>}
            </button>
            <button
              className={nav === "publish" ? "nav-item active" : "nav-item"}
              onClick={() => { setNav("publish"); setSelectedGameId(null); }}
            >
              <IconTerminal />
              <span>AI Publish / MCP</span>
            </button>
          </nav>

          <div className="sidebar-section">
            <div className="sidebar-label">QUICK LAUNCH</div>
            <div className="quick-launch-list">
              {combinedLibrary.slice(0, 4).map((item) => (
                <div
                  key={item.gameId}
                  className="quick-item"
                  onClick={() => {
                    setSelectedLibraryId(item.gameId);
                    setNav("library");
                    setSelectedGameId(null);
                  }}
                >
                  <span className={item.isLive ? "status-dot live" : "status-dot sim"} />
                  <span className="quick-name">{item.name}</span>
                  <button
                    className="quick-play-btn"
                    title={`Launch ${item.name}`}
                    onClick={(e) => {
                      e.stopPropagation();
                      void handleLaunch(item.gameId, item.isLive, item.name);
                    }}
                  >
                    <IconPlay />
                  </button>
                </div>
              ))}
            </div>
          </div>

          <div className="mesh-card">
            <div className="mesh-head">
              <span className="mesh-online-dot" />
              <span>iroh QUIC Node</span>
              <span className="mesh-pill">ONLINE</span>
            </div>
            <button
              className="mesh-id-btn"
              title="Click to copy EndpointId"
              onClick={() => status && void copyText("EndpointId", status.endpoint_id)}
            >
              <code>
                {status ? `${status.endpoint_id.slice(0, 14)}…${status.endpoint_id.slice(-6)}` : "initializing…"}
              </code>
              <IconCopy />
            </button>
            <div className="mesh-stats">
              <span>Live Index: {liveGames.length} title(s)</span>
              <span>Seeding: {status?.seeding_count ?? 0} live</span>
            </div>
          </div>
        </aside>

        {/* MAIN WORKSPACE */}
        <div className="workspace">
          {/* TOP BAR */}
          <header className="topbar">
            <div className="topbar-left">
              {detailGame ? (
                <button className="back-btn" onClick={() => setSelectedGameId(null)}>
                  <IconArrowLeft />
                  <span>Back to Storefront</span>
                </button>
              ) : (
                <div className="search-box">
                  <IconSearch />
                  <input
                    ref={searchInputRef}
                    type="text"
                    value={searchQuery}
                    onChange={(e) => setSearchQuery(e.target.value)}
                    placeholder="Search indie games, genres, studios… (Ctrl+K)"
                  />
                  {searchQuery && (
                    <button className="clear-search" onClick={() => setSearchQuery("")}>
                      ×
                    </button>
                  )}
                </div>
              )}
            </div>

            <div className="topbar-right">
              <div className="scope-toggle">
                <button
                  className={!liveOnly ? "scope-btn active" : "scope-btn"}
                  onClick={() => setLiveOnly(false)}
                >
                  All Catalog ({catalog.length})
                </button>
                <button
                  className={liveOnly ? "scope-btn active live" : "scope-btn"}
                  onClick={() => setLiveOnly(true)}
                >
                  Live Swarm ({liveCatalogGames.length})
                </button>
              </div>
              <div className="mesh-counter" title="Total active seeders across catalog">
                <IconPeers />
                <span>{totalMeshSeeders.toLocaleString()} Seeders</span>
              </div>
            </div>
          </header>

          {toast && (
            <div className={toast.kind === "ok" ? "toast ok" : "toast err"}>
              <span>{toast.text}</span>
              <button onClick={() => setToast(null)}>×</button>
            </div>
          )}

          {/* MAIN SCROLLABLE VIEWPORT */}
          <main className="viewport">
            {/* GAME DETAIL PAGE */}
            {nav === "store" && detailGame && (
              <div className="detail-page">
                <div className="detail-hero">
                  <GameArtwork game={detailGame} variant="hero" shotIndex={detailShotIdx} />
                  <div className="detail-hero-overlay">
                    <div className="detail-badges">
                      <span className={detailGame.source === "live" ? "tag live" : "tag"}>
                        {detailGame.source === "live" ? "LIVE IROH SWARM" : "SHOWCASE CATALOG"}
                      </span>
                      <span className="tag verified">
                        <IconShield /> Ed25519 + BLAKE3
                      </span>
                      <PlatformBadges platforms={detailGame.platforms} />
                    </div>
                    <h1>{detailGame.name}</h1>
                    <p className="detail-tagline">{detailGame.tagline}</p>
                  </div>
                </div>

                <div className="detail-grid">
                  <div className="detail-main">
                    <div className="shot-strip">
                      {[0, 1, 2, 3].map((idx) => (
                        <button
                          key={idx}
                          className={detailShotIdx === idx ? "shot-thumb active" : "shot-thumb"}
                          onClick={() => setDetailShotIdx(idx)}
                        >
                          <GameArtwork game={detailGame} variant="shot" shotIndex={idx} />
                        </button>
                      ))}
                    </div>

                    <div className="panel">
                      <h2>About This Build</h2>
                      <p className="body-text">{detailGame.description}</p>
                      <div className="chip-row">
                        {detailGame.genres.map((g) => (
                          <span className="genre-pill" key={g}>
                            {g}
                          </span>
                        ))}
                        {detailGame.features.map((f) => (
                          <span className="feature-pill" key={f}>
                            {f}
                          </span>
                        ))}
                      </div>
                    </div>

                    <div className="panel">
                      <h2>Latest Patch Notes</h2>
                      {detailGame.patchNotes.map((pn) => (
                        <div key={pn.version} className="patch-block">
                          <div className="patch-title">
                            <strong>v{pn.version}</strong> — {pn.title}
                          </div>
                          <ul>
                            {pn.notes.map((n, i) => (
                              <li key={i}>{n}</li>
                            ))}
                          </ul>
                        </div>
                      ))}
                    </div>
                  </div>

                  <aside className="detail-side">
                    <div className="panel buy-box">
                      <div className="price-row">
                        {detailGame.discountPercent && (
                          <span className="discount-badge">-{detailGame.discountPercent}%</span>
                        )}
                        <div className="price-stack">
                          {formatPrice(detailGame).originalText && (
                            <span className="price-orig">{formatPrice(detailGame).originalText}</span>
                          )}
                          <span className="price-final">{formatPrice(detailGame).finalText}</span>
                        </div>
                      </div>

                      {isGameInstalled(detailGame.id) ? (
                        needsLiveUpdate(detailGame) ? (
                          <button
                            className="btn-xl primary"
                            disabled={busyGame === detailGame.id}
                            onClick={() => void handleInstall(detailGame)}
                          >
                            Delta Update to v{detailGame.version}
                          </button>
                        ) : (
                          <button
                            className="btn-xl play"
                            onClick={() =>
                              void handleLaunch(
                                detailGame.id,
                                detailGame.source === "live",
                                detailGame.name
                              )
                            }
                          >
                            <IconPlay /> Play Now
                          </button>
                        )
                      ) : (
                        <button
                          className="btn-xl primary"
                          disabled={busyGame === detailGame.id}
                          onClick={() => void handleInstall(detailGame)}
                        >
                          {busyGame === detailGame.id
                            ? "Fetching Chunks…"
                            : detailGame.source === "live"
                            ? "P2P Install via iroh"
                            : "Simulate Swarm Install"}
                        </button>
                      )}

                      <button
                        className="btn-xl ghost"
                        onClick={() => toggleWishlist(detailGame.id)}
                      >
                        <IconHeart filled={wishlist.includes(detailGame.id)} />
                        <span>
                          {wishlist.includes(detailGame.id) ? "In Wishlist" : "Add to Wishlist"}
                        </span>
                      </button>

                      <div className="kv-list">
                        <div>
                          <span>Publisher</span>
                          <strong>{detailGame.publisherName}</strong>
                        </div>
                        <div>
                          <span>Version / Channel</span>
                          <strong>
                            v{detailGame.version} ({detailGame.channel})
                          </strong>
                        </div>
                        <div>
                          <span>Install Size</span>
                          <strong>{formatBytes(detailGame.sizeBytes)}</strong>
                        </div>
                        <div>
                          <span>Active Seeders</span>
                          <strong className="green-text">{detailGame.activeSeeders} peer(s)</strong>
                        </div>
                        <div>
                          <span>User Reviews</span>
                          <strong>
                            {detailGame.reviewScore}% {detailGame.reviewLabel}
                          </strong>
                        </div>
                      </div>
                    </div>

                    <div className="panel provenance-box">
                      <h3>Swarm &amp; Cryptographic Provenance</h3>
                      <div className="kv-list mono">
                        <div>
                          <span>FastCDC Chunks</span>
                          <strong>{detailGame.chunkCount} chunks</strong>
                        </div>
                        <div>
                          <span>Runtime Profile</span>
                          <strong>{detailGame.runtimeProfile}</strong>
                        </div>
                        <div>
                          <span>BLAKE3 Root</span>
                          <code>{detailGame.blake3Preview}</code>
                        </div>
                        <div>
                          <span>Publisher Key</span>
                          <code>{detailGame.publisherKeyPreview}</code>
                        </div>
                      </div>
                    </div>
                  </aside>
                </div>
              </div>
            )}

            {/* STOREFRONT HOME */}
            {nav === "store" && !detailGame && (
              <div className="store-page">
                {/* EPIC-STYLE HERO SPOTLIGHT CAROUSEL */}
                {!searchQuery && !liveOnly && activeGenre === "All" && heroGame && (
                  <section
                    className="hero-section"
                    onMouseEnter={() => setHeroPaused(true)}
                    onMouseLeave={() => setHeroPaused(false)}
                  >
                    <div className="hero-stage" onClick={() => openGameDetail(heroGame.id)}>
                      <GameArtwork game={heroGame} variant="hero" />
                      <div className="hero-scrim" />
                      <div className="hero-content">
                        <div className="hero-badges">
                          <span className={heroGame.source === "live" ? "tag live" : "tag"}>
                            {heroGame.source === "live" ? "LIVE ON LOCAL SWARM" : heroGame.artTheme.badgeText}
                          </span>
                          <span className="tag verified">
                            <IconShield /> Verified Build
                          </span>
                        </div>
                        <h1>{heroGame.name}</h1>
                        <p>{heroGame.tagline}</p>
                        <div className="hero-actions" onClick={(e) => e.stopPropagation()}>
                          {isGameInstalled(heroGame.id) ? (
                            <button
                              className="btn-lg play"
                              onClick={() =>
                                void handleLaunch(
                                  heroGame.id,
                                  heroGame.source === "live",
                                  heroGame.name
                                )
                              }
                            >
                              <IconPlay /> Play Now
                            </button>
                          ) : (
                            <button
                              className="btn-lg primary"
                              disabled={busyGame === heroGame.id}
                              onClick={() => void handleInstall(heroGame)}
                            >
                              {busyGame === heroGame.id
                                ? "Downloading…"
                                : heroGame.source === "live"
                                ? "P2P Install"
                                : `Get · ${formatPrice(heroGame).finalText}`}
                            </button>
                          )}
                          <button
                            className="btn-lg ghost"
                            onClick={() => openGameDetail(heroGame.id)}
                          >
                            View Details
                          </button>
                          <button
                            className="icon-btn"
                            title="Wishlist"
                            onClick={() => toggleWishlist(heroGame.id)}
                          >
                            <IconHeart filled={wishlist.includes(heroGame.id)} />
                          </button>
                        </div>
                      </div>
                    </div>

                    <div className="hero-rail">
                      {featuredGames.map((g, idx) => (
                        <button
                          key={g.id}
                          className={idx === safeHeroIdx ? "hero-rail-item active" : "hero-rail-item"}
                          onClick={() => setHeroIndex(idx)}
                        >
                          <div className="rail-thumb">
                            <GameArtwork game={g} variant="wide" />
                          </div>
                          <div className="rail-info">
                            <span className="rail-title">{g.name}</span>
                            <span className="rail-sub">
                              {g.source === "live" ? "LIVE SWARM" : formatPrice(g).finalText}
                            </span>
                          </div>
                          {idx === safeHeroIdx && <span className="rail-progress" />}
                        </button>
                      ))}
                    </div>
                  </section>
                )}

                {/* LIVE LOCAL SWARM SPOTLIGHT STRIP */}
                {liveCatalogGames.length > 0 && !searchQuery && (
                  <section className="shelf">
                    <div className="shelf-head">
                      <div>
                        <h2>Live on Your Local Swarm</h2>
                        <p>Real signed releases indexed at {status?.index_url ?? "http://127.0.0.1:8080"} and ready for P2P QUIC download.</p>
                      </div>
                    </div>
                    <div className="live-strip">
                      {liveCatalogGames.map((g) => {
                        const inst = liveInstalledMap.get(g.id);
                        return (
                          <div className="live-card" key={g.id} onClick={() => openGameDetail(g.id)}>
                            <div className="live-art">
                              <GameArtwork game={g} variant="wide" />
                            </div>
                            <div className="live-body">
                              <div className="live-top">
                                <span className="tag live">LIVE SWARM · {g.activeSeeders} seeder(s)</span>
                                <span className="mono-small">v{g.version} · {formatBytes(g.sizeBytes)}</span>
                              </div>
                              <h3>{g.name}</h3>
                              <p>{g.tagline}</p>
                              <div className="live-actions" onClick={(e) => e.stopPropagation()}>
                                {!inst ? (
                                  <button
                                    className="btn-md primary"
                                    disabled={busyGame === g.id}
                                    onClick={() => void handleInstall(g)}
                                  >
                                    {busyGame === g.id ? "Fetching Swarm…" : "P2P Install"}
                                  </button>
                                ) : inst.version !== g.version ? (
                                  <button
                                    className="btn-md primary"
                                    disabled={busyGame === g.id}
                                    onClick={() => void handleInstall(g)}
                                  >
                                    Delta Update → v{g.version}
                                  </button>
                                ) : (
                                  <button
                                    className="btn-md play"
                                    onClick={() => void handleLaunch(g.id, true, g.name)}
                                  >
                                    <IconPlay /> Play v{inst.version}
                                  </button>
                                )}
                                <button className="btn-md ghost" onClick={() => openGameDetail(g.id)}>
                                  Inspect Manifest
                                </button>
                              </div>
                            </div>
                          </div>
                        );
                      })}
                    </div>
                  </section>
                )}

                {/* CATEGORY FILTER CHIPS */}
                <section className="shelf">
                  <div className="shelf-head">
                    <h2>{searchQuery ? `Search Results for "${searchQuery}"` : "Trending on the Swarm"}</h2>
                    <div className="chip-bar">
                      {GENRE_CHIPS.map((chip) => (
                        <button
                          key={chip}
                          className={activeGenre === chip ? "filter-chip active" : "filter-chip"}
                          onClick={() => setActiveGenre(chip)}
                        >
                          {chip}
                        </button>
                      ))}
                    </div>
                  </div>

                  {/* EPIC-STYLE 3:4 POSTER GRID */}
                  {filteredCatalog.length === 0 ? (
                    <div className="empty-panel">
                      No games match your filter. Try clearing your search or switching to All Catalog.
                    </div>
                  ) : (
                    <div className="poster-grid">
                      {filteredCatalog.map((g) => {
                        const price = formatPrice(g);
                        const installed = isGameInstalled(g.id);
                        return (
                          <article
                            key={g.id}
                            className="poster-card"
                            onClick={() => openGameDetail(g.id)}
                          >
                            <div className="poster-media">
                              <GameArtwork game={g} variant="poster" />
                              {g.source === "live" && (
                                <span className="poster-corner live">LIVE P2P</span>
                              )}
                              {installed && (
                                <span className="poster-corner owned">IN LIBRARY</span>
                              )}
                            </div>
                            <div className="poster-meta">
                              <div className="poster-studio">{g.publisherName}</div>
                              <div className="poster-title">{g.name}</div>
                              <div className="poster-footer">
                                <span className="seeder-pill">
                                  <IconPeers /> {g.activeSeeders}
                                </span>
                                <div className="poster-price">
                                  {g.discountPercent && (
                                    <span className="discount-badge small">-{g.discountPercent}%</span>
                                  )}
                                  {price.originalText && (
                                    <span className="price-orig small">{price.originalText}</span>
                                  )}
                                  <span className={price.isFree ? "price-free" : "price-val"}>
                                    {price.finalText}
                                  </span>
                                </div>
                              </div>
                            </div>
                          </article>
                        );
                      })}
                    </div>
                  )}
                </section>

                {/* STEAM-STYLE TABBED LIST + HOVER PREVIEW INSPECTOR */}
                <section className="shelf">
                  <div className="discovery-tabs">
                    {(
                      [
                        ["trending", "New & Trending"],
                        ["seeded", "Most Seeded"],
                        ["multiplayer", "P2P Multiplayer"],
                        ["rated", "Top Rated"],
                      ] as [DiscoverySubTab, string][]
                    ).map(([id, label]) => (
                      <button
                        key={id}
                        className={discoveryTab === id ? "dtab active" : "dtab"}
                        onClick={() => {
                          setDiscoveryTab(id);
                          setHoveredPreviewId(null);
                        }}
                      >
                        {label}
                      </button>
                    ))}
                  </div>

                  <div className="discovery-split">
                    <div className="discovery-rows">
                      {discoveryList.map((g) => {
                        const price = formatPrice(g);
                        const isHovered = previewGame?.id === g.id;
                        return (
                          <div
                            key={g.id}
                            className={isHovered ? "drow active" : "drow"}
                            onMouseEnter={() => setHoveredPreviewId(g.id)}
                            onClick={() => openGameDetail(g.id)}
                          >
                            <div className="drow-thumb">
                              <GameArtwork game={g} variant="wide" />
                            </div>
                            <div className="drow-info">
                              <div className="drow-title">{g.name}</div>
                              <div className="drow-tags">
                                {g.genres.slice(0, 3).join(" · ")} · <PlatformBadges platforms={g.platforms} />
                              </div>
                            </div>
                            <div className="drow-right">
                              <span className="seeder-pill">{g.activeSeeders} peers</span>
                              <span className={price.isFree ? "price-free" : "price-val"}>
                                {price.finalText}
                              </span>
                            </div>
                          </div>
                        );
                      })}
                    </div>

                    {previewGame && (
                      <aside className="discovery-preview">
                        <div className="preview-head">
                          <h3>{previewGame.name}</h3>
                          <div className="review-banner">
                            <span>Overall Reviews:</span>
                            <strong className="green-text">
                              {previewGame.reviewLabel} ({previewGame.reviewScore}%)
                            </strong>
                          </div>
                        </div>
                        <div className="preview-shots">
                          {[0, 1, 2].map((i) => (
                            <div className="preview-shot" key={i}>
                              <GameArtwork game={previewGame} variant="shot" shotIndex={i} />
                            </div>
                          ))}
                        </div>
                        <p className="preview-desc">{previewGame.tagline}</p>
                        <div className="preview-specs">
                          <span>Runtime: {previewGame.runtimeProfile}</span>
                          <span>Size: {formatBytes(previewGame.sizeBytes)}</span>
                          <span>Chunks: {previewGame.chunkCount}</span>
                        </div>
                        <button
                          className="btn-md primary full"
                          onClick={() => openGameDetail(previewGame.id)}
                        >
                          Open Store Page
                        </button>
                      </aside>
                    )}
                  </div>
                </section>
              </div>
            )}

            {/* STEAM-STYLE SPLIT-PANE LIBRARY */}
            {nav === "library" && (
              <div className="library-split">
                <div className="library-rail">
                  <div className="library-rail-head">
                    <input
                      type="text"
                      value={libraryFilter}
                      onChange={(e) => setLibraryFilter(e.target.value)}
                      placeholder="Filter installed games…"
                    />
                  </div>
                  <div className="library-rail-list">
                    {filteredLibrary.length === 0 ? (
                      <div className="empty-small">No installed games match filter.</div>
                    ) : (
                      filteredLibrary.map((item) => (
                        <button
                          key={item.gameId}
                          className={
                            activeLibraryItem?.gameId === item.gameId
                              ? "lib-item active"
                              : "lib-item"
                          }
                          onClick={() => setSelectedLibraryId(item.gameId)}
                        >
                          <span className={item.isLive ? "status-dot live" : "status-dot sim"} />
                          <span className="lib-item-name">{item.name}</span>
                          <span className="lib-item-ver">v{item.version}</span>
                        </button>
                      ))
                    )}
                  </div>
                </div>

                <div className="library-stage">
                  {!activeLibraryItem ? (
                    <div className="empty-panel">
                      Your library is empty. Visit the Storefront to install Neon Pong or simulate a showcase title.
                    </div>
                  ) : (
                    (() => {
                      const meta = activeLibraryItem.meta;
                      return (
                        <>
                          <div className="library-hero">
                            {meta ? (
                              <GameArtwork game={meta} variant="hero" />
                            ) : (
                              <div className="library-fallback-art" />
                            )}
                            <div className="library-hero-overlay">
                              <span className={activeLibraryItem.isLive ? "tag live" : "tag"}>
                                {activeLibraryItem.isLive ? "LIVE VERIFIED INSTALL" : "SHOWCASE SANDBOX"}
                              </span>
                              <h1>{activeLibraryItem.name}</h1>
                            </div>
                          </div>

                          <div className="library-action-bar">
                            <button
                              className="btn-xl play"
                              onClick={() =>
                                void handleLaunch(
                                  activeLibraryItem.gameId,
                                  activeLibraryItem.isLive,
                                  activeLibraryItem.name
                                )
                              }
                            >
                              <IconPlay /> PLAY
                            </button>

                            <div className="lib-stats">
                              <div>
                                <span>DISK USAGE</span>
                                <strong>{formatBytes(activeLibraryItem.sizeBytes)}</strong>
                              </div>
                              <div>
                                <span>VERSION</span>
                                <strong>v{activeLibraryItem.version}</strong>
                              </div>
                              <div>
                                <span>SWARM SEEDING</span>
                                <strong className={activeLibraryItem.seeding ? "green-text" : ""}>
                                  {activeLibraryItem.seeding ? "Active" : "Paused"}
                                </strong>
                              </div>
                            </div>

                            <div className="lib-controls">
                              <button
                                className="btn-md secondary"
                                onClick={() =>
                                  void handleToggleSeeding(
                                    activeLibraryItem.gameId,
                                    activeLibraryItem.isLive,
                                    !activeLibraryItem.seeding
                                  )
                                }
                              >
                                {activeLibraryItem.seeding ? "Pause Seeding" : "Enable Seeding"}
                              </button>
                              <button
                                className="btn-md danger"
                                onClick={() =>
                                  void handleUninstall(
                                    activeLibraryItem.gameId,
                                    activeLibraryItem.isLive,
                                    activeLibraryItem.name
                                  )
                                }
                              >
                                Uninstall
                              </button>
                            </div>
                          </div>

                          <div className="library-body">
                            <div className="panel">
                              <h3>Install Location &amp; Integrity</h3>
                              <code className="path-box">{activeLibraryItem.installDir}</code>
                              <p className="muted-p">
                                Every FastCDC chunk is verified against its BLAKE3 tree and publisher Ed25519 signature before launch.
                              </p>
                            </div>
                            {meta && (
                              <div className="panel">
                                <h3>What&apos;s New in v{activeLibraryItem.version}</h3>
                                {meta.patchNotes.map((pn) => (
                                  <div key={pn.version} className="patch-block">
                                    <div className="patch-title">{pn.title}</div>
                                    <ul>
                                      {pn.notes.map((n, i) => (
                                        <li key={i}>{n}</li>
                                      ))}
                                    </ul>
                                  </div>
                                ))}
                              </div>
                            )}
                          </div>
                        </>
                      );
                    })()
                  )}
                </div>
              </div>
            )}

            {/* SWARM & DOWNLOADS VIEW */}
            {nav === "downloads" && (
              <div className="downloads-page">
                <div className="page-head">
                  <div>
                    <h1>Swarm &amp; Delta Transfers</h1>
                    <p>Content-addressed FastCDC chunks fetched over iroh QUIC with automatic HTTP WebSeed fallback.</p>
                  </div>
                  {status && (
                    <button
                      className="btn-md secondary"
                      onClick={() => void copyText("EndpointAddr JSON", status.endpoint_addr_json)}
                    >
                      <IconCopy /> Copy EndpointAddr
                    </button>
                  )}
                </div>

                <div className="telemetry-grid">
                  <div className="stat-tile">
                    <span>LOCAL ENDPOINT ID</span>
                    <code>{status ? `${status.endpoint_id.slice(0, 22)}…` : "offline"}</code>
                  </div>
                  <div className="stat-tile">
                    <span>ACTIVE SEEDING TITLES</span>
                    <strong>{combinedLibrary.filter((i) => i.seeding).length}</strong>
                  </div>
                  <div className="stat-tile">
                    <span>INDEX SERVER</span>
                    <div style={{ display: "flex", gap: "6px", marginTop: "2px" }}>
                      <input
                        type="text"
                        value={indexUrlDraft}
                        onChange={(e) => setIndexUrlDraft(e.target.value)}
                        style={{
                          flex: 1,
                          minWidth: 0,
                          padding: "5px 8px",
                          borderRadius: "6px",
                          border: "1px solid rgba(255,255,255,0.14)",
                          background: "#0b0e14",
                          color: "#eef2ff",
                          fontSize: "12px",
                        }}
                      />
                      <button className="btn-md secondary" onClick={() => void handleSaveIndexUrl()}>
                        Save
                      </button>
                    </div>
                  </div>
                  <div className="stat-tile">
                    <span>TOTAL TRANSFERS</span>
                    <strong>{allDownloads.length}</strong>
                  </div>
                </div>

                {allDownloads.length === 0 ? (
                  <div className="empty-panel">
                    No active transfers yet. Click <strong>P2P Install</strong> on Neon Pong or simulate a swarm download from the Storefront.
                  </div>
                ) : (
                  <div className="transfer-list">
                    {allDownloads.map((dl) => {
                      const pct =
                        dl.total_chunks > 0
                          ? Math.round((dl.completed_chunks / dl.total_chunks) * 100)
                          : 0;
                      return (
                        <div className="transfer-card" key={`${dl.game_id}-${dl.release_id}`}>
                          <div className="transfer-top">
                            <div>
                              <strong>{catalogMap.get(dl.game_id)?.name ?? dl.game_id}</strong>{" "}
                              <span className="mono-small">v{dl.version}</span>
                            </div>
                            <span className={dl.stage === "completed" ? "tag live" : "tag"}>
                              {dl.stage.toUpperCase()} · {pct}%
                            </span>
                          </div>
                          <div className="progress-track">
                            <div className="progress-fill" style={{ width: `${pct}%` }} />
                          </div>
                          <div className="transfer-meta">
                            <span>
                              Chunks: {dl.completed_chunks}/{dl.total_chunks} ({formatBytes(dl.bytes_downloaded)} / {formatBytes(dl.bytes_total)})
                            </span>
                            <span>
                              Delta Reused: {dl.reused_chunks} · P2P QUIC: {dl.p2p_chunks} · WebSeed: {dl.webseed_chunks}
                            </span>
                            <span>Peers: {dl.active_peers}</span>
                          </div>
                          {dl.error && <div className="toast err">{dl.error}</div>}
                        </div>
                      );
                    })}
                  </div>
                )}
              </div>
            )}

            {/* WISHLIST VIEW */}
            {nav === "wishlist" && (
              <div className="downloads-page">
                <div className="page-head">
                  <div>
                    <h1>Your Wishlist</h1>
                    <p>Track upcoming indie builds and delta updates across the OpenLauncher mesh.</p>
                  </div>
                </div>
                {wishlist.length === 0 ? (
                  <div className="empty-panel">Your wishlist is empty. Click the heart icon on any game in the Storefront.</div>
                ) : (
                  <div className="poster-grid">
                    {wishlist
                      .map((id) => catalogMap.get(id))
                      .filter((g): g is CatalogGame => Boolean(g))
                      .map((g) => (
                        <article key={g.id} className="poster-card" onClick={() => openGameDetail(g.id)}>
                          <div className="poster-media">
                            <GameArtwork game={g} variant="poster" />
                          </div>
                          <div className="poster-meta">
                            <div className="poster-studio">{g.publisherName}</div>
                            <div className="poster-title">{g.name}</div>
                            <div className="poster-footer">
                              <span className="seeder-pill">{g.activeSeeders} seeders</span>
                              <span className="price-val">{formatPrice(g).finalText}</span>
                            </div>
                          </div>
                        </article>
                      ))}
                  </div>
                )}
              </div>
            )}

            {/* AI PUBLISH / MCP VIEW */}
            {nav === "publish" && (
              <div className="downloads-page">
                <div className="page-head">
                  <div>
                    <h1>AI-Native Publishing &amp; MCP</h1>
                    <p>Let AI coding agents inspect, FastCDC-pack, Ed25519-sign, and P2P-seed releases directly from your workflow.</p>
                  </div>
                </div>
                <div className="publish-grid">
                  <div className="panel">
                    <h3>Developer CLI Pipeline</h3>
                    <pre>{`openlauncher inspect ./dist
openlauncher init ./dist --game-id my-studio/my-game
openlauncher publish ./dist --upload-webseed --seed`}</pre>
                  </div>
                  <div className="panel">
                    <h3>MCP Server Config (Claude / Antigravity / Cursor)</h3>
                    <pre>{`{
  "mcpServers": {
    "openlauncher": {
      "command": "openlauncher",
      "args": ["mcp"]
    }
  }
}`}</pre>
                  </div>
                </div>
              </div>
            )}
          </main>
        </div>
      </div>

      {/* PERSISTENT STEAM-STYLE BOTTOM STATUS BAR */}
      <footer className="bottom-bar" onClick={() => setNav("downloads")}>
        <div className="bottom-left">
          <span className="mesh-online-dot" />
          <span>
            {activeTransfer
              ? `Downloading ${activeTransfer.game_id} (${activeTransfer.completed_chunks}/${activeTransfer.total_chunks} chunks)`
              : `OpenLauncher Swarm Ready · ${combinedLibrary.filter((i) => i.seeding).length} title(s) seeding`}
          </span>
        </div>
        <div className="bottom-right">
          <span>Manage Downloads ({allDownloads.length})</span>
        </div>
      </footer>
    </div>
  );
}
