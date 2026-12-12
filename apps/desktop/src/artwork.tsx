import React, { useEffect, useState } from "react";
import { CatalogGame } from "./mockCatalog";

interface GameArtworkProps {
  game: CatalogGame;
  variant: "hero" | "poster" | "wide" | "shot";
  shotIndex?: number;
  className?: string;
}

export const GameArtwork: React.FC<GameArtworkProps> = ({
  game,
  variant,
  shotIndex = 0,
  className = "",
}) => {
  const { artTheme, name, publisherName, images } = game;
  const uid = `${game.slug}-${variant}-${shotIndex}`.replace(/[^a-zA-Z0-9_-]/g, "");
  const isPoster = variant === "poster";
  const vb = isPoster ? "0 0 300 400" : "0 0 800 450";
  const w = isPoster ? 300 : 800;
  const h = isPoster ? 400 : 450;

  const imgSrc = images
    ? isPoster
      ? images.poster
      : shotIndex > 0
      ? images.shots[shotIndex % images.shots.length]
      : images.hero
    : null;

  const [imgFailed, setImgFailed] = useState(false);

  useEffect(() => {
    setImgFailed(false);
  }, [imgSrc]);

  if (imgSrc && !imgFailed) {
    return (
      <div
        className={`art-svg ${className}`}
        style={{ position: "relative", width: "100%", height: "100%", overflow: "hidden" }}
      >
        <img
          src={imgSrc}
          alt={name}
          onError={() => setImgFailed(true)}
          style={{ width: "100%", height: "100%", objectFit: "cover", display: "block" }}
        />
        {isPoster && (
          <div
            style={{
              position: "absolute",
              inset: 0,
              background:
                "linear-gradient(180deg, rgba(8,12,21,0.12) 0%, rgba(8,12,21,0.2) 55%, rgba(8,12,21,0.92) 100%)",
              display: "flex",
              flexDirection: "column",
              justifyContent: "space-between",
              padding: "12px",
            }}
          >
            <span
              style={{
                alignSelf: "flex-start",
                fontSize: "9px",
                fontWeight: 700,
                letterSpacing: "0.08em",
                padding: "3px 8px",
                borderRadius: "999px",
                background: "rgba(8,12,21,0.78)",
                border: `1px solid ${artTheme.accent}`,
                color: "#e2e8f0",
              }}
            >
              {artTheme.badgeText}
            </span>
            <div>
              <div style={{ fontSize: "10px", fontWeight: 600, color: "#94a3b8" }}>
                {publisherName.toUpperCase()}
              </div>
              <div style={{ fontSize: "18px", fontWeight: 800, color: "#ffffff" }}>{name}</div>
            </div>
          </div>
        )}
      </div>
    );
  }

  return (
    <svg
      viewBox={vb}
      className={`art-svg ${className}`}
      preserveAspectRatio="xMidYMid slice"
      aria-label={name}
    >
      <defs>
        <linearGradient id={`bg-${uid}`} x1="0%" y1="0%" x2="100%" y2="100%">
          <stop offset="0%" stopColor={artTheme.bgStart} />
          <stop offset="100%" stopColor={artTheme.bgEnd} />
        </linearGradient>
        <radialGradient id={`glow-${uid}`} cx={shotIndex % 2 === 0 ? "68%" : "35%"} cy="40%" r="58%">
          <stop offset="0%" stopColor={artTheme.accent} stopOpacity="0.55" />
          <stop offset="55%" stopColor={artTheme.secondary} stopOpacity="0.18" />
          <stop offset="100%" stopColor={artTheme.bgEnd} stopOpacity="0" />
        </radialGradient>
        <linearGradient id={`fade-${uid}`} x1="0%" y1="45%" x2="0%" y2="100%">
          <stop offset="0%" stopColor="#080c15" stopOpacity="0" />
          <stop offset="100%" stopColor="#080c15" stopOpacity="0.88" />
        </linearGradient>
        <pattern id={`grid-${uid}`} width="32" height="32" patternUnits="userSpaceOnUse">
          <path d="M 32 0 L 0 0 0 32" fill="none" stroke="rgba(255,255,255,0.05)" strokeWidth="1" />
        </pattern>
      </defs>

      <rect width={w} height={h} fill={`url(#bg-${uid})`} />
      <rect width={w} height={h} fill={`url(#grid-${uid})`} />
      <rect width={w} height={h} fill={`url(#glow-${uid})`} />

      {renderMotif(artTheme.motif, w, h, artTheme.accent, artTheme.secondary, shotIndex)}

      <rect width={w} height={h} fill={`url(#fade-${uid})`} />

      {isPoster && (
        <g>
          <rect
            x="18"
            y="18"
            width="126"
            height="20"
            rx="10"
            fill="rgba(8, 12, 21, 0.72)"
            stroke={artTheme.accent}
            strokeOpacity="0.55"
          />
          <text
            x="28"
            y="31"
            fill="#e2e8f0"
            fontSize="9"
            fontWeight="700"
            letterSpacing="1.2"
          >
            {artTheme.badgeText}
          </text>
          <text x="20" y="346" fill="#94a3b8" fontSize="10" fontWeight="600" letterSpacing="0.8">
            {publisherName.toUpperCase()}
          </text>
          <text x="20" y="372" fill="#ffffff" fontSize="20" fontWeight="800">
            {name.length > 18 ? `${name.slice(0, 17)}…` : name}
          </text>
        </g>
      )}
    </svg>
  );
};

function renderMotif(
  motif: CatalogGame["artTheme"]["motif"],
  w: number,
  h: number,
  accent: string,
  secondary: string,
  shotIndex: number
) {
  const cx = w * (0.62 - (shotIndex % 3) * 0.12);
  const cy = h * 0.44;

  switch (motif) {
    case "neon-pong":
      return (
        <g>
          <line
            x1={w * 0.5}
            y1={h * 0.15}
            x2={w * 0.5}
            y2={h * 0.85}
            stroke="rgba(255,255,255,0.18)"
            strokeWidth="4"
            strokeDasharray="12 12"
          />
          <rect x={w * 0.16} y={h * 0.34} width={14} height={h * 0.28} rx="7" fill={accent} />
          <rect x={w * 0.82} y={h * 0.26} width={14} height={h * 0.28} rx="7" fill={secondary} />
          <circle cx={w * 0.56} cy={h * 0.42} r="14" fill="#ffffff" />
          <circle cx={w * 0.56} cy={h * 0.42} r="36" fill={accent} fillOpacity="0.22" />
        </g>
      );

    case "synth-highway":
      return (
        <g>
          <circle cx={w * 0.5} cy={h * 0.44} r={Math.min(w, h) * 0.24} fill={accent} fillOpacity="0.72" />
          <path
            d={`M 0 ${h * 0.56} L ${w} ${h * 0.56} L ${w} ${h} L 0 ${h} Z`}
            fill="#070a18"
            fillOpacity="0.82"
          />
          <path
            d={`M ${w * 0.42} ${h * 0.56} L ${w * 0.08} ${h} M ${w * 0.58} ${h * 0.56} L ${w * 0.92} ${h} M ${w * 0.5} ${h * 0.56} L ${w * 0.5} ${h}`}
            stroke={secondary}
            strokeWidth="2.5"
            strokeOpacity="0.75"
          />
          <line x1="0" y1={h * 0.66} x2={w} y2={h * 0.66} stroke={accent} strokeOpacity="0.4" />
          <line x1="0" y1={h * 0.78} x2={w} y2={h * 0.78} stroke={accent} strokeOpacity="0.55" />
        </g>
      );

    case "eclipse-citadel":
    case "orbital-ring":
      return (
        <g>
          <circle cx={cx} cy={cy} r={Math.min(w, h) * 0.23} fill="#050811" stroke={accent} strokeWidth="4" />
          <ellipse
            cx={cx}
            cy={cy}
            rx={Math.min(w, h) * 0.42}
            ry={Math.min(w, h) * 0.11}
            transform={`rotate(-18 ${cx} ${cy})`}
            fill="none"
            stroke={secondary}
            strokeWidth="3"
            strokeOpacity="0.75"
          />
          <polygon
            points={`${w * 0.18},${h} ${w * 0.34},${h * 0.45} ${w * 0.46},${h}`}
            fill="#090d16"
            fillOpacity="0.86"
          />
        </g>
      );

    case "chrono-prism":
    case "terminal-ghost":
      return (
        <g>
          <polygon
            points={`${cx},${cy - 85} ${cx + 85},${cy} ${cx},${cy + 85} ${cx - 85},${cy}`}
            fill="none"
            stroke={accent}
            strokeWidth="3"
          />
          <polygon
            points={`${cx},${cy - 52} ${cx + 52},${cy} ${cx},${cy + 52} ${cx - 52},${cy}`}
            fill={secondary}
            fillOpacity="0.18"
            stroke={secondary}
            strokeWidth="2"
          />
          <circle cx={cx} cy={cy} r="10" fill="#ffffff" />
        </g>
      );

    default:
      return (
        <g>
          <circle cx={cx} cy={cy} r={Math.min(w, h) * 0.26} fill={accent} fillOpacity="0.24" />
          <circle
            cx={cx}
            cy={cy}
            r={Math.min(w, h) * 0.16}
            fill="none"
            stroke={secondary}
            strokeWidth="2.5"
            strokeDasharray="10 8"
          />
          <path
            d={`M 0 ${h * 0.78} Q ${w * 0.28} ${h * 0.52} ${w * 0.56} ${h * 0.72} T ${w} ${h * 0.62} L ${w} ${h} L 0 ${h} Z`}
            fill="#070b14"
            fillOpacity="0.88"
          />
        </g>
      );
  }
}

export const IconStore: React.FC = () => (
  <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="2">
    <path d="M3 9l2-5h14l2 5" />
    <path d="M3 9a3 3 0 0 0 6 0 3 3 0 0 0 6 0 3 3 0 0 0 6 0" />
    <path d="M5 12v8h14v-8" />
  </svg>
);

export const IconLibrary: React.FC = () => (
  <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="2">
    <rect x="3" y="3" width="7" height="7" rx="1.5" />
    <rect x="14" y="3" width="7" height="7" rx="1.5" />
    <rect x="3" y="14" width="7" height="7" rx="1.5" />
    <rect x="14" y="14" width="7" height="7" rx="1.5" />
  </svg>
);

export const IconDownload: React.FC = () => (
  <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="2">
    <path d="M12 3v12" />
    <path d="M7 11l5 5 5-5" />
    <path d="M4 20h16" />
  </svg>
);

export const IconHeart: React.FC<{ filled?: boolean }> = ({ filled }) => (
  <svg
    viewBox="0 0 24 24"
    width="17"
    height="17"
    fill={filled ? "currentColor" : "none"}
    stroke="currentColor"
    strokeWidth="2"
  >
    <path d="M12 21s-7-4.5-9.5-9A5.5 5.5 0 0 1 12 6.5 5.5 5.5 0 0 1 21.5 12C19 16.5 12 21 12 21z" />
  </svg>
);

export const IconTerminal: React.FC = () => (
  <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="2">
    <path d="M4 17l6-5-6-5" />
    <path d="M12 19h8" />
  </svg>
);

export const IconSearch: React.FC = () => (
  <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="2">
    <circle cx="11" cy="11" r="7" />
    <path d="M21 21l-4.35-4.35" />
  </svg>
);

export const IconPlay: React.FC = () => (
  <svg viewBox="0 0 24 24" width="15" height="15" fill="currentColor">
    <polygon points="6,4 20,12 6,20" />
  </svg>
);

export const IconShield: React.FC = () => (
  <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" strokeWidth="2">
    <path d="M12 2l8 4v6c0 5-3.5 9-8 10-4.5-1-8-5-8-10V6l8-4z" />
    <path d="M9 12l2 2 4-4" />
  </svg>
);

export const IconPeers: React.FC = () => (
  <svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" strokeWidth="2">
    <circle cx="6" cy="12" r="3" />
    <circle cx="18" cy="6" r="3" />
    <circle cx="18" cy="18" r="3" />
    <path d="M8.6 10.7l6.8-3.4M8.6 13.3l6.8 3.4" />
  </svg>
);

export const IconArrowLeft: React.FC = () => (
  <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="2">
    <path d="M19 12H5" />
    <path d="M12 19l-7-7 7-7" />
  </svg>
);

export const IconCopy: React.FC = () => (
  <svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" strokeWidth="2">
    <rect x="9" y="9" width="11" height="11" rx="2" />
    <path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />
  </svg>
);

export const PlatformBadges: React.FC<{ platforms: CatalogGame["platforms"] }> = ({ platforms }) => (
  <span className="platform-badges">
    {platforms.includes("win") && <span title="Windows">WIN</span>}
    {platforms.includes("mac") && <span title="macOS">MAC</span>}
    {platforms.includes("linux") && <span title="Linux">LNX</span>}
    {platforms.includes("web") && <span title="Web / WASM">WEB</span>}
  </span>
);
