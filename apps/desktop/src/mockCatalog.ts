import { GameSummary } from "./api";

export type PlatformKind = "win" | "mac" | "linux" | "web";

export type ArtMotif =
  | "neon-pong"
  | "eclipse-citadel"
  | "synth-highway"
  | "orbital-ring"
  | "ember-cathedral"
  | "chrono-prism"
  | "sonar-abyss"
  | "emerald-hills"
  | "mecha-visor"
  | "pixel-swarm"
  | "solaris-fleet"
  | "terminal-ghost"
  | "velvet-rain";

export interface ArtTheme {
  motif: ArtMotif;
  bgStart: string;
  bgEnd: string;
  accent: string;
  secondary: string;
  glow: string;
  badgeText: string;
}

export interface CatalogGame {
  id: string;
  publisherSlug: string;
  publisherName: string;
  slug: string;
  name: string;
  tagline: string;
  description: string;
  source: "live" | "showcase";
  featured?: boolean;
  genres: string[];
  features: string[];
  platforms: PlatformKind[];
  runtimeProfile: string;
  version: string;
  releaseId: string;
  channel: "stable" | "beta" | "nightly";
  sizeBytes: number;
  chunkCount: number;
  activeSeeders: number;
  priceCents: number;
  discountPercent?: number;
  reviewScore: number;
  reviewLabel: string;
  reviewCount: number;
  releaseDate: string;
  blake3Preview: string;
  publisherKeyPreview: string;
  patchNotes: { version: string; title: string; notes: string[] }[];
  artTheme: ArtTheme;
  images?: {
    hero: string;
    poster: string;
    shots: string[];
  };
}

export const SHOWCASE_GAMES: CatalogGame[] = [
  {
    id: "ironveil/aetherfall",
    publisherSlug: "ironveil",
    publisherName: "Ironveil Collective",
    slug: "aetherfall",
    name: "Aetherfall: Echoes of Rust",
    tagline: "Break the orbital blockade in a fast-paced sci-fi roguelike with seamless 4-player Virtual LAN co-op.",
    description:
      "Pilot modular scrap-rigs across shattered Dyson rings. Every run dynamically remixes boss encounters, magnetic railguns, and cooperative combo synergies over zero-config iroh QUIC relays.",
    source: "showcase",
    featured: true,
    genres: ["Action", "Roguelike", "Sci-Fi", "Co-op P2P"],
    features: ["4-Player Virtual LAN Co-op", "FastCDC Delta Patches", "60/144fps Uncapped", "Gamepad Native"],
    platforms: ["win", "linux", "mac"],
    runtimeProfile: "native",
    version: "1.4.2",
    releaseId: "rel-aetherfall-142",
    channel: "stable",
    sizeBytes: 2_840_000_000,
    chunkCount: 2710,
    activeSeeders: 482,
    priceCents: 1999,
    discountPercent: 20,
    reviewScore: 96,
    reviewLabel: "Overwhelmingly Positive",
    reviewCount: 3420,
    releaseDate: "Oct 2026",
    blake3Preview: "9d4e7f12b8c3a091...4f8a2e10",
    publisherKeyPreview: "ed25519:7c91f40e...b2049a",
    patchNotes: [
      {
        version: "1.4.2",
        title: "Orbital Relay & Co-op Netcode Pass",
        notes: [
          "Reduced peer state snapshot bandwidth by 34% via QUIC unreliable datagrams.",
          "FastCDC patch size shrunk from 1.9 GiB to 142 MiB for existing owners.",
          "Added 3 new plasma core relics in Sector 4."
        ]
      }
    ],
    artTheme: {
      motif: "eclipse-citadel",
      bgStart: "#0f172a",
      bgEnd: "#311042",
      accent: "#f97316",
      secondary: "#38bdf8",
      glow: "rgba(249, 115, 22, 0.45)",
      badgeText: "ACTION ROGUELIKE"
    }
  },
  {
    id: "tokyo-mesh/cyberpulse-drift",
    publisherSlug: "tokyo-mesh",
    publisherName: "Tokyo Mesh Studio",
    slug: "cyberpulse-drift",
    name: "Cyberpulse Drift 2099",
    tagline: "Anti-gravity synthwave racing with 8-player hole-punched P2P lobbies and zero port forwarding.",
    description:
      "Carve neon-soaked elevated megastructures at 900 km/h. Built directly on OpenLauncher's native /openlauncher/mp/1 transport for sub-20ms regional peer-to-peer racing.",
    source: "showcase",
    featured: true,
    genres: ["Action", "Sci-Fi", "Co-op P2P", "Free to Play"],
    features: ["8-Player iroh QUIC Mesh", "Replay Ghost Swarm", "120Hz Physics", "Cross-Platform"],
    platforms: ["win", "linux", "mac"],
    runtimeProfile: "native",
    version: "0.9.8",
    releaseId: "rel-cyberpulse-098",
    channel: "stable",
    sizeBytes: 1_420_000_000,
    chunkCount: 1365,
    activeSeeders: 614,
    priceCents: 0,
    reviewScore: 94,
    reviewLabel: "Very Positive",
    reviewCount: 2180,
    releaseDate: "Nov 2026",
    blake3Preview: "3a81e0c4f192837a...e012bb94",
    publisherKeyPreview: "ed25519:a482d910...31fe7c",
    patchNotes: [
      {
        version: "0.9.8",
        title: "Shibuya Skyway Track & Ghost Sync",
        notes: [
          "Added Rain-Slick Shibuya Skyway circuit with dynamic puddle reflections.",
          "Lobbies now support instant mid-season host migration via iroh-gossip."
        ]
      }
    ],
    artTheme: {
      motif: "synth-highway",
      bgStart: "#140b2e",
      bgEnd: "#071d36",
      accent: "#ec4899",
      secondary: "#22d3ee",
      glow: "rgba(236, 72, 153, 0.45)",
      badgeText: "SYNTH RACER"
    }
  },
  {
    id: "solstice-works/starlight-foundry",
    publisherSlug: "solstice-works",
    publisherName: "Solstice Works",
    slug: "starlight-foundry",
    name: "Starlight Foundry",
    tagline: "Design sprawling orbital assembly lines, harvest asteroid belts, and automate interplanetary logistics.",
    description:
      "Turn dead moons into humming megafactories. Co-design mega-blueprints with friends in persistent P2P sessions where every conveyor belt and drone fleet runs deterministically.",
    source: "showcase",
    featured: true,
    genres: ["Strategy", "Sci-Fi", "Co-op P2P"],
    features: ["Unlimited Co-op Builders", "Steam/OpenLauncher Mod Blobs", "FastCDC Blueprint Sync"],
    platforms: ["win", "linux", "mac"],
    runtimeProfile: "native",
    version: "2.1.0",
    releaseId: "rel-starlight-210",
    channel: "stable",
    sizeBytes: 1_980_000_000,
    chunkCount: 1890,
    activeSeeders: 319,
    priceCents: 1999,
    reviewScore: 97,
    reviewLabel: "Overwhelmingly Positive",
    reviewCount: 4890,
    releaseDate: "Aug 2026",
    blake3Preview: "c710a94f3d280192...9b3102ca",
    publisherKeyPreview: "ed25519:4e91a20c...f98120",
    patchNotes: [
      {
        version: "2.1.0",
        title: "Quantum Rail Logistics",
        notes: [
          "Introduced orbital mass drivers for cross-planet smelting.",
          "Optimized chunk diffing for large community modpacks."
        ]
      }
    ],
    artTheme: {
      motif: "orbital-ring",
      bgStart: "#09152b",
      bgEnd: "#172554",
      accent: "#fbbf24",
      secondary: "#60a5fa",
      glow: "rgba(251, 191, 36, 0.38)",
      badgeText: "AUTOMATION SIM"
    }
  },
  {
    id: "grimforge/hollow-bastion",
    publisherSlug: "grimforge",
    publisherName: "Grimforge Interactive",
    slug: "hollow-bastion",
    name: "Hollow Bastion: Ash & Ember",
    tagline: "Ascend a weeping gothic citadel in a precision hand-drawn metroidvania powered by Godot 4.",
    description:
      "Parry cursed knights, absorb forgotten sigils, and unlock interconnected catacombs. Distributed as a lightweight Godot .pck utilizing OpenLauncher's deduplicated shared runtime.",
    source: "showcase",
    featured: true,
    genres: ["Action", "Roguelike"],
    features: ["Godot 4 Shared Runtime", "Frame-Perfect Parry", "Full Controller Support"],
    platforms: ["win", "linux", "mac"],
    runtimeProfile: "engine-runtime",
    version: "1.1.4",
    releaseId: "rel-hollow-114",
    channel: "stable",
    sizeBytes: 860_000_000,
    chunkCount: 820,
    activeSeeders: 275,
    priceCents: 1999,
    discountPercent: 35,
    reviewScore: 92,
    reviewLabel: "Very Positive",
    reviewCount: 1640,
    releaseDate: "Sep 2026",
    blake3Preview: "5e12c8093b4410af...82a109ef",
    publisherKeyPreview: "ed25519:1d89c401...9a4412",
    patchNotes: [
      {
        version: "1.1.4",
        title: "Boss Rush & Shared Runtime Update",
        notes: [
          "Added Pantheon of Ash boss gauntlet mode.",
          "Switched to shared runtime/godot-4.4 blob saving 180 MiB per install."
        ]
      }
    ],
    artTheme: {
      motif: "ember-cathedral",
      bgStart: "#180b12",
      bgEnd: "#2d0f18",
      accent: "#ef4444",
      secondary: "#fb923c",
      glow: "rgba(239, 68, 68, 0.42)",
      badgeText: "METROIDVANIA"
    }
  },
  {
    id: "neural-canvas/chrono-weaver",
    publisherSlug: "neural-canvas",
    publisherName: "Neural Canvas Lab",
    slug: "chrono-weaver",
    name: "Chrono Weaver",
    tagline: "Rewind turns, split timelines, and outsmart cosmic paradoxes in this AI-published tactical deckbuilder.",
    description:
      "Built and shipped autonomously using OpenLauncher's MCP deployment pipeline as a portable Web/WASM bundle—runs identically on Windows, macOS, and Linux with instant save sync.",
    source: "showcase",
    featured: true,
    genres: ["Strategy", "Roguelike", "Free to Play", "AI-Published"],
    features: ["AI-Published via MCP", "Web/WASM Universal", "Daily Seed Challenges"],
    platforms: ["win", "mac", "linux", "web"],
    runtimeProfile: "web",
    version: "0.7.5",
    releaseId: "rel-chrono-075",
    channel: "stable",
    sizeBytes: 245_000_000,
    chunkCount: 238,
    activeSeeders: 194,
    priceCents: 0,
    reviewScore: 91,
    reviewLabel: "Very Positive",
    reviewCount: 890,
    releaseDate: "Nov 2026",
    blake3Preview: "f09b221a7741c09e...14d80e2b",
    publisherKeyPreview: "ed25519:9b21e044...67a19c",
    patchNotes: [
      {
        version: "0.7.5",
        title: "Timeline Echoes Expansion",
        notes: [
          "Added 40 new paradox cards and daily seeded leaderboard.",
          "Published autonomously via openlauncher mcp publish_release."
        ]
      }
    ],
    artTheme: {
      motif: "chrono-prism",
      bgStart: "#0c1428",
      bgEnd: "#1e1b4b",
      accent: "#a855f7",
      secondary: "#2dd4bf",
      glow: "rgba(168, 85, 247, 0.44)",
      badgeText: "AI-PUBLISHED · WASM"
    }
  },
  {
    id: "deepwater/abyssal-signal",
    publisherSlug: "deepwater",
    publisherName: "Deepwater Games",
    slug: "abyssal-signal",
    name: "Abyssal Signal",
    tagline: "Crew a rattling bathysphere 6,000 meters beneath Europa's ice in tense 4-player P2P co-op.",
    description:
      "Manage reactor pressure, sonar pings, and hull breaches together using proximity voice and Virtual LAN networking.",
    source: "showcase",
    genres: ["Action", "Co-op P2P", "Sci-Fi"],
    features: ["4-Player Co-op", "Proximity Audio", "Dynamic Flood Physics"],
    platforms: ["win", "linux"],
    runtimeProfile: "native",
    version: "1.0.3",
    releaseId: "rel-abyssal-103",
    channel: "stable",
    sizeBytes: 1_650_000_000,
    chunkCount: 1580,
    activeSeeders: 412,
    priceCents: 1499,
    reviewScore: 93,
    reviewLabel: "Very Positive",
    reviewCount: 1250,
    releaseDate: "Oct 2026",
    blake3Preview: "1c77d30a9981f420...66ea9012",
    publisherKeyPreview: "ed25519:3f01c882...55d10a",
    patchNotes: [
      {
        version: "1.0.3",
        title: "Leviathan Trench Patch",
        notes: ["Balanced sonar battery drain and improved Linux Vulkan shader cache."]
      }
    ],
    artTheme: {
      motif: "sonar-abyss",
      bgStart: "#03151e",
      bgEnd: "#072b38",
      accent: "#06b6d4",
      secondary: "#bef264",
      glow: "rgba(6, 182, 212, 0.42)",
      badgeText: "CO-OP HORROR"
    }
  },
  {
    id: "mossy-pixel/verdant-valley",
    publisherSlug: "mossy-pixel",
    publisherName: "Mossy Pixel",
    slug: "verdant-valley",
    name: "Verdant Valley",
    tagline: "Brew potions, restore terraced tea gardens, and host cozy village markets over P2P.",
    description:
      "A relaxing isometric alchemy and farming sim built with LÖVE, featuring cross-platform shared runtime support and drop-in co-op visits.",
    source: "showcase",
    genres: ["Strategy", "Co-op P2P"],
    features: ["LÖVE Shared Runtime", "Drop-in Village Co-op", "Mod Friendly"],
    platforms: ["win", "mac", "linux"],
    runtimeProfile: "engine-runtime",
    version: "1.6.0",
    releaseId: "rel-verdant-160",
    channel: "stable",
    sizeBytes: 410_000_000,
    chunkCount: 395,
    activeSeeders: 530,
    priceCents: 1199,
    reviewScore: 98,
    reviewLabel: "Overwhelmingly Positive",
    reviewCount: 2940,
    releaseDate: "Jul 2026",
    blake3Preview: "8a19c22f40b1993e...41b08823",
    publisherKeyPreview: "ed25519:6b82f119...01cd44",
    patchNotes: [
      {
        version: "1.6.0",
        title: "Autumn Lantern Festival",
        notes: ["Added lantern crafting, 14 greenhouse crops, and 2-player split co-op."]
      }
    ],
    artTheme: {
      motif: "emerald-hills",
      bgStart: "#082419",
      bgEnd: "#133a28",
      accent: "#34d399",
      secondary: "#fde047",
      glow: "rgba(52, 211, 153, 0.38)",
      badgeText: "COZY ALCHEMY"
    }
  },
  {
    id: "titan-core/mecha-protocol",
    publisherSlug: "titan-core",
    publisherName: "Titan Core",
    slug: "mecha-protocol",
    name: "Mecha Protocol Zero",
    tagline: "Customize 40-ton kinetic warframes in 8v8 arena skirmishes routed via community relay mesh.",
    description:
      "Fast vertical booster combat, destructible cover, and community-hosted dedicated or P2P relayed lobbies.",
    source: "showcase",
    genres: ["Action", "Sci-Fi", "Free to Play", "Co-op P2P"],
    features: ["16-Player P2P Relayed", "Full Replay Theater", "Zero Pay-to-Win"],
    platforms: ["win", "linux"],
    runtimeProfile: "native",
    version: "0.8.4",
    releaseId: "rel-mecha-084",
    channel: "beta",
    sizeBytes: 3_120_000_000,
    chunkCount: 2980,
    activeSeeders: 388,
    priceCents: 0,
    reviewScore: 89,
    reviewLabel: "Very Positive",
    reviewCount: 1520,
    releaseDate: "Nov 2026",
    blake3Preview: "2b44e801d92f1180...a93c001f",
    publisherKeyPreview: "ed25519:0a73b551...88ee10",
    patchNotes: [
      {
        version: "0.8.4",
        title: "Relay Mesh Stress Test",
        notes: ["Enabled automatic community relay fallback for symmetric NAT lobbies."]
      }
    ],
    artTheme: {
      motif: "mecha-visor",
      bgStart: "#171717",
      bgEnd: "#1e293b",
      accent: "#3b82f6",
      secondary: "#facc15",
      glow: "rgba(59, 130, 246, 0.44)",
      badgeText: "MECH ARENA"
    }
  },
  {
    id: "tiny-anvil/infinite-swarm",
    publisherSlug: "tiny-anvil",
    publisherName: "Tiny Anvil",
    slug: "infinite-swarm",
    name: "Pixel Dungeon: Infinite Swarm",
    tagline: "Chain absurd elemental evolutions against 10,000 on-screen monsters at locked 120fps.",
    description:
      "Pure dopamine bullet-heaven survival written in Rust + Bevy with 2-player couch & P2P online co-op.",
    source: "showcase",
    genres: ["Action", "Roguelike", "Co-op P2P"],
    features: ["Rust + Bevy Native", "10k Enemy Swarm", "Online Co-op"],
    platforms: ["win", "mac", "linux"],
    runtimeProfile: "native",
    version: "1.2.1",
    releaseId: "rel-swarm-121",
    channel: "stable",
    sizeBytes: 185_000_000,
    chunkCount: 178,
    activeSeeders: 740,
    priceCents: 499,
    discountPercent: 25,
    reviewScore: 95,
    reviewLabel: "Overwhelmingly Positive",
    reviewCount: 5110,
    releaseDate: "Jun 2026",
    blake3Preview: "77a19d0f2213b84c...11fe892a",
    publisherKeyPreview: "ed25519:c201b774...40aa9b",
    patchNotes: [
      {
        version: "1.2.1",
        title: "Co-op Synergy Evolutions",
        notes: ["Added 12 dual-player fusion weapons and Steam Deck 16:10 scaling."]
      }
    ],
    artTheme: {
      motif: "pixel-swarm",
      bgStart: "#1f0b2e",
      bgEnd: "#3b0764",
      accent: "#f43f5e",
      secondary: "#fb923c",
      glow: "rgba(244, 63, 94, 0.42)",
      badgeText: "SURVIVOR ROGUELIKE"
    }
  },
  {
    id: "helios-guild/solaris-tactics",
    publisherSlug: "helios-guild",
    publisherName: "Helios Guild",
    slug: "solaris-tactics",
    name: "Solaris Tactics",
    tagline: "Command Newtonian capital fleets in asynchronous or live P2P skirmishes.",
    description:
      "Simulate realistic orbital trajectories, point-defense lasers, and electronic warfare across a dynamic star sector.",
    source: "showcase",
    genres: ["Strategy", "Sci-Fi"],
    features: ["Newtonian Fleet Sim", "Asynchronous P2P Turns", "4K UI Scaling"],
    platforms: ["win", "mac", "linux"],
    runtimeProfile: "native",
    version: "1.0.9",
    releaseId: "rel-solaris-109",
    channel: "stable",
    sizeBytes: 1_180_000_000,
    chunkCount: 1125,
    activeSeeders: 228,
    priceCents: 2499,
    reviewScore: 90,
    reviewLabel: "Very Positive",
    reviewCount: 760,
    releaseDate: "Sep 2026",
    blake3Preview: "e12098b34ca12f08...77cb4109",
    publisherKeyPreview: "ed25519:8d14f903...12ce80",
    patchNotes: [
      {
        version: "1.0.9",
        title: "Sensor Ghosting Balance",
        notes: ["Reworked thermal decoy pods and multiplayer turn timer presets."]
      }
    ],
    artTheme: {
      motif: "solaris-fleet",
      bgStart: "#0f172a",
      bgEnd: "#1e1b4b",
      accent: "#f59e0b",
      secondary: "#818cf8",
      glow: "rgba(245, 158, 11, 0.38)",
      badgeText: "FLEET TACTICS"
    }
  },
  {
    id: "bitcraft/syntax-runner",
    publisherSlug: "bitcraft",
    publisherName: "Bitcraft Labs",
    slug: "syntax-runner",
    name: "Syntax Runner",
    tagline: "Infiltrate corporate mainframes by writing live packet exploits in a tactile cyberpunk stealth sim.",
    description:
      "Hack security cameras, spoof biometric badges, and escape before trace algorithms lock the node—shipped autonomously by an AI coding agent.",
    source: "showcase",
    genres: ["Action", "Sci-Fi", "AI-Published"],
    features: ["AI-Published via MCP", "Live Scripting Puzzle", "FastCDC < 5MB Patches"],
    platforms: ["win", "mac", "linux", "web"],
    runtimeProfile: "web",
    version: "1.3.0",
    releaseId: "rel-syntax-130",
    channel: "stable",
    sizeBytes: 315_000_000,
    chunkCount: 302,
    activeSeeders: 147,
    priceCents: 999,
    discountPercent: 50,
    reviewScore: 88,
    reviewLabel: "Very Positive",
    reviewCount: 540,
    releaseDate: "Oct 2026",
    blake3Preview: "4d1190ea8c220b71...51ca2290",
    publisherKeyPreview: "ed25519:5f20c918...73ba01",
    patchNotes: [
      {
        version: "1.3.0",
        title: "Zero-Day Gauntlet Mode",
        notes: ["Added procedural corporate vaults and WebGPU CRT post-processing."]
      }
    ],
    artTheme: {
      motif: "terminal-ghost",
      bgStart: "#04140e",
      bgEnd: "#0b291d",
      accent: "#22c55e",
      secondary: "#10b981",
      glow: "rgba(34, 197, 94, 0.42)",
      badgeText: "CYBER STEALTH"
    }
  },
  {
    id: "raincity/velvet-noir",
    publisherSlug: "raincity",
    publisherName: "Raincity Collective",
    slug: "velvet-noir",
    name: "Velvet Noir",
    tagline: "Untangle a rain-drenched jazz-era conspiracy in a reactive detective RPG.",
    description:
      "Every suspect remembers what you asked across districts, painted in atmospheric watercolor shaders.",
    source: "showcase",
    genres: ["Strategy"],
    features: ["Branching Case Board", "Full Voice Acting", "Linux Proton / Native"],
    platforms: ["win", "mac", "linux"],
    runtimeProfile: "compat-win",
    version: "1.0.1",
    releaseId: "rel-velvet-101",
    channel: "stable",
    sizeBytes: 2_190_000_000,
    chunkCount: 2090,
    activeSeeders: 183,
    priceCents: 1699,
    reviewScore: 94,
    reviewLabel: "Very Positive",
    reviewCount: 1120,
    releaseDate: "Sep 2026",
    blake3Preview: "09f12c88a712be40...88d120fa",
    publisherKeyPreview: "ed25519:e910a332...11fc98",
    patchNotes: [
      {
        version: "1.0.1",
        title: "Director's Casebook Polish",
        notes: ["Improved evidence pinboard keyboard navigation and font scaling."]
      }
    ],
    artTheme: {
      motif: "velvet-rain",
      bgStart: "#18121e",
      bgEnd: "#2e1a29",
      accent: "#fb7185",
      secondary: "#fbbf24",
      glow: "rgba(251, 113, 133, 0.36)",
      badgeText: "DETECTIVE RPG"
    }
  }
];

const NEON_PONG_BASE: Omit<
  CatalogGame,
  "activeSeeders" | "version" | "releaseId" | "sizeBytes" | "source"
> = {
  id: "openlauncher-demo/neon-pong",
  publisherSlug: "openlauncher-demo",
  publisherName: "OpenLauncher Demo",
  slug: "neon-pong",
  name: "Neon Pong",
  tagline: "Playable 60fps arcade Pong distributed live from your local OpenLauncher iroh P2P swarm.",
  description:
    "A real, verified, playable indie demo build packed with FastCDC + BLAKE3 chunks, signed with Ed25519, and actively seeded over QUIC by your local OpenLauncher node. Click P2P Install to fetch chunks directly from the swarm and Play immediately.",
  featured: true,
  genres: ["Action", "Free to Play", "AI-Published"],
  features: ["Real Live iroh Swarm", "Ed25519 Signed Manifest", "FastCDC Verified Chunks", "Instant Launch"],
  platforms: ["win", "web"],
  runtimeProfile: "native",
  channel: "stable",
  chunkCount: 3,
  priceCents: 0,
  reviewScore: 99,
  reviewLabel: "Live Verified Build",
  reviewCount: 42,
  releaseDate: "Live Today",
  blake3Preview: "127da9f6e89f93f6...af09b58",
  publisherKeyPreview: "ed25519:live-local-key",
  patchNotes: [
    {
      version: "0.1.0",
      title: "Live v0.1 Swarm Release",
      notes: [
        "Packed with FastCDC + BLAKE3 chunks and signed with PublisherKeypair.",
        "Includes 600 KiB deterministic arena.pak to demonstrate multi-chunk verified streaming."
      ]
    }
  ],
  artTheme: {
    motif: "neon-pong",
    bgStart: "#07142b",
    bgEnd: "#0c2447",
    accent: "#38bdf8",
    secondary: "#4ade80",
    glow: "rgba(56, 189, 248, 0.5)",
    badgeText: "LIVE P2P DEMO"
  }
};

const FISH_EAT_FISH_BASE: Omit<
  CatalogGame,
  "activeSeeders" | "version" | "releaseId" | "sizeBytes" | "source"
> = {
  id: "zivbental/fish-eat-fish",
  publisherSlug: "zivbental",
  publisherName: "Ziv Bentulila",
  slug: "fish-eat-fish",
  name: "Fish Eat Fish",
  tagline:
    "Explore a living 3840×2160 ocean, outswim predators, and devour smaller fish to grow into an apex leviathan.",
  description:
    "Your Godot 4.7.2 aquatic survival game from zivbental/fish-eat-fish-godot. Features naturalistic fish sprites driven by a continuous subdivided mesh swimming shader (fish_swim.gdshader), smart predator/prey AI steering, Blender coral & seaweed scenery, Easy/Normal/Hard presets, background music, and persisted audio/rendering settings—distributed over iroh and launched via OpenLauncher's managed Godot 4.7.2 Engine Runtime.",
  featured: true,
  genres: ["Action", "Roguelike", "Free to Play", "AI-Published"],
  features: [
    "Live iroh P2P Swarm",
    "Godot 4.7.2 Shared Runtime",
    "120 FPS Mesh Swimming Rig",
    "WASD / Arrow Controls",
  ],
  platforms: ["win", "mac", "linux"],
  runtimeProfile: "engine-runtime (godot-4.7.2)",
  channel: "stable",
  chunkCount: 24,
  priceCents: 0,
  reviewScore: 98,
  reviewLabel: "Your GitHub Game · Live Swarm",
  reviewCount: 128,
  releaseDate: "Live Today",
  blake3Preview: "godot-4.7.2-fish-eat-fish",
  publisherKeyPreview: "ed25519:zivbental-local",
  patchNotes: [
    {
      version: "0.1.0",
      title: "Godot 4.7.2 OpenLauncher Release",
      notes: [
        "Pre-imported .godot/imported assets packed with FastCDC + BLAKE3 verified chunks.",
        "Includes Easy, Normal, and Hard presets, pause/settings persistence, and fish_swim.gdshader animation.",
        "Launches cleanly via OpenLauncher's managed Godot 4.7.2 Engine Runtime with zero manual setup."
      ]
    }
  ],
  artTheme: {
    motif: "sonar-abyss",
    bgStart: "#041a2b",
    bgEnd: "#07344d",
    accent: "#22d3ee",
    secondary: "#fb923c",
    glow: "rgba(34, 211, 238, 0.45)",
    badgeText: "GODOT 4.7 · LIVE P2P"
  },
  images: {
    hero: "/games/fish-eat-fish/gameplay-natural.png",
    poster: "/games/fish-eat-fish/fish-showcase.png",
    shots: [
      "/games/fish-eat-fish/gameplay-natural.png",
      "/games/fish-eat-fish/fish-showcase.png",
      "/games/fish-eat-fish/start-menu.png",
      "/games/fish-eat-fish/settings-menu.png"
    ]
  }
};

export function mergeLiveAndMockCatalog(liveGames: GameSummary[]): CatalogGame[] {
  const liveMerged: CatalogGame[] = liveGames.map((g) => {
    if (g.id === "zivbental/fish-eat-fish") {
      return {
        ...FISH_EAT_FISH_BASE,
        source: "live",
        version: g.latest_version ?? "0.1.0",
        releaseId: g.latest_release_id ?? "rel-fish-live",
        sizeBytes: g.total_size || 20_000_000,
        chunkCount: Math.max(1, Math.ceil((g.total_size || 20_000_000) / (1024 * 1024))),
        activeSeeders: g.active_seeders,
      };
    }
    if (g.id === "openlauncher-demo/neon-pong") {
      return {
        ...NEON_PONG_BASE,
        source: "live",
        version: g.latest_version ?? "0.1.0",
        releaseId: g.latest_release_id ?? "rel-live",
        sizeBytes: g.total_size || 618901,
        activeSeeders: g.active_seeders,
      };
    }
    return {
      id: g.id,
      publisherSlug: g.publisher_slug,
      publisherName: g.publisher_slug,
      slug: g.slug,
      name: g.name,
      tagline: g.description || "Verified indie release published directly to your local OpenLauncher index.",
      description:
        g.description ||
        "Verified peer-to-peer game build distributed with FastCDC chunking, BLAKE3 streaming verification, and Ed25519 manifest signatures.",
      source: "live",
      featured: true,
      genres: ["Action", "Free to Play", "AI-Published"],
      features: ["Live iroh Swarm", "Ed25519 Verified", "FastCDC Chunks"],
      platforms: ["win", "linux", "mac"],
      runtimeProfile: "native",
      version: g.latest_version ?? "0.1.0",
      releaseId: g.latest_release_id ?? "rel-live",
      channel: "stable",
      sizeBytes: g.total_size,
      chunkCount: Math.max(1, Math.ceil(g.total_size / (1024 * 1024))),
      activeSeeders: g.active_seeders,
      priceCents: 0,
      reviewScore: 95,
      reviewLabel: "Live Verified Build",
      reviewCount: 1,
      releaseDate: "Live Today",
      blake3Preview: (g.latest_release_id ?? "live").slice(0, 18),
      publisherKeyPreview: `ed25519:${g.publisher_slug}`,
      patchNotes: [
        {
          version: g.latest_version ?? "0.1.0",
          title: "Live Swarm Release",
          notes: ["Published to local index-api and ready for peer-to-peer installation."]
        }
      ],
      artTheme: {
        motif: "chrono-prism",
        bgStart: "#0f172a",
        bgEnd: "#1e293b",
        accent: "#4f8cff",
        secondary: "#22c55e",
        glow: "rgba(79, 140, 255, 0.45)",
        badgeText: "LIVE P2P BUILD"
      }
    };
  });

  const liveIds = new Set(liveMerged.map((g) => g.id));
  const filteredShowcase = SHOWCASE_GAMES.filter((g) => !liveIds.has(g.id));
  return [...liveMerged, ...filteredShowcase];
}

export function formatPrice(game: CatalogGame): {
  finalText: string;
  originalText?: string;
  isFree: boolean;
} {
  if (game.priceCents === 0) {
    return { finalText: "FREE", isFree: true };
  }
  const orig = `$${(game.priceCents / 100).toFixed(2)}`;
  if (game.discountPercent && game.discountPercent > 0) {
    const discounted = Math.round(game.priceCents * (1 - game.discountPercent / 100));
    return {
      finalText: `$${(discounted / 100).toFixed(2)}`,
      originalText: orig,
      isFree: false,
    };
  }
  return { finalText: orig, isFree: false };
}
