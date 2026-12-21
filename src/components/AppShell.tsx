import React, { useState, useEffect } from "react";
import {
  Compass,
  Flame,
  Library,
  Globe,
  Bell,
  History,
  Settings,
  Search,
  PanelLeftClose,
  PanelLeftOpen,
  Menu,
  X,
  Zap,
  Minus,
  Square,
} from "lucide-react";
import { CommandPalette } from "./CommandPalette";
import { SourceBadge } from "./SourceBadge";
import { type SourceId } from "../lib/types";
import { komaStore } from "../lib/storage";

interface AppShellProps {
  currentView: string;
  onNavigate: (
    view: string,
    params?: { sourceId?: SourceId; slug?: string; chapterId?: string }
  ) => void;
  children: React.ReactNode;
  isReaderMode?: boolean;
}

const NAV_ITEMS = [
  { id: "discover", label: "Discover", icon: Compass },
  { id: "trending", label: "Trending Charts", icon: Flame },
  { id: "library", label: "Library", icon: Library },
  { id: "browse", label: "Browse Sources", icon: Globe },
  { id: "updates", label: "Updates", icon: Bell },
  { id: "history", label: "History", icon: History },
  { id: "settings", label: "Sources & Settings", icon: Settings },
];

export function KomaLogo({ compact }: { compact?: boolean }) {
  return (
    <div className="flex items-center gap-2.5 min-w-0 select-none group cursor-pointer">
      <div className="relative flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-[#0B0D10] border border-[#262B34] shadow-lg shadow-[#FF5722]/20 transition-transform group-hover:scale-[1.04]">
        {/* Orange double-comma (,,) brand mark */}
        <svg
          width="20"
          height="20"
          viewBox="0 0 64 64"
          fill="none"
          xmlns="http://www.w3.org/2000/svg"
          aria-hidden="true"
        >
          <path
            d="M22.5 17C17.8 17 14 20.8 14 25.5C14 29.8 17.2 33.4 21.4 33.9C21.1 38.2 18.6 42.1 14.8 44.8C13.9 45.4 14.5 46.8 15.6 46.4C23.5 43.4 28.5 36.1 28.5 26.2C28.5 20.6 26.1 17 22.5 17Z"
            fill="#FF5722"
          />
          <path
            d="M42.5 17C37.8 17 34 20.8 34 25.5C34 29.8 37.2 33.4 41.4 33.9C41.1 38.2 38.6 42.1 34.8 44.8C33.9 45.4 34.5 46.8 35.6 46.4C43.5 43.4 48.5 36.1 48.5 26.2C48.5 20.6 46.1 17 42.5 17Z"
            fill="#FF5722"
          />
        </svg>
      </div>
      {!compact && (
        <div className="flex flex-col min-w-0">
          <span className="font-display text-[15px] font-bold tracking-tight text-white leading-none">
            Koma<span className="text-[#FF5722]">Desk</span>
          </span>
          <span className="text-[10px] font-mono uppercase tracking-widest text-slate-500 mt-0.5">
            Desktop Reader
          </span>
        </div>
      )}
    </div>
  );
}

export function AppShell({
  currentView,
  onNavigate,
  children,
  isReaderMode = false,
}: AppShellProps) {
  const [collapsed, setCollapsed] = useState(false);
  const [mobileOpen, setMobileOpen] = useState(false);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [sources, setSources] = useState(komaStore.getSources());
  const [library, setLibrary] = useState(komaStore.getLibrary());

  useEffect(() => {
    const unsub = komaStore.subscribe(() => {
      setSources([...komaStore.getSources()]);
      setLibrary([...komaStore.getLibrary()]);
    });
    return unsub;
  }, []);

  // Global shortcuts
  useEffect(() => {
    if (isReaderMode) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setPaletteOpen((prev) => !prev);
      } else if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "b") {
        e.preventDefault();
        setCollapsed((prev) => !prev);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isReaderMode]);

  const totalUnread = library.reduce((acc, item) => acc + (item.unreadCount || 0), 0);

  // If inside reader mode, render children directly in cinema view
  if (isReaderMode) {
    return <div className="min-h-screen bg-[#0B0D10]">{children}</div>;
  }

  return (
    <div className="flex flex-col min-h-screen bg-[#0B0D10] text-slate-100 font-sans selection:bg-[#FF5722]/30 selection:text-white">
      {/* Native Desktop Window Bar */}
      <header className="sticky top-0 z-40 h-10 border-b border-[#22262e] bg-[#101216]/95 backdrop-blur-md flex items-center justify-between px-3 select-none">
        {/* Left: Window identity and mobile menu toggle */}
        <div className="flex items-center gap-3">
          <button
            onClick={() => setMobileOpen((prev) => !prev)}
            className="md:hidden text-slate-400 hover:text-white p-1 rounded hover:bg-[#1b1f27]"
            title="Menu"
          >
            {mobileOpen ? <X className="w-4 h-4" /> : <Menu className="w-4 h-4" />}
          </button>

          <div
            onClick={() => onNavigate("discover")}
            className="flex items-center gap-2 cursor-pointer"
          >
            <div className="w-4 h-4 rounded bg-[#FF5722] flex items-center justify-center">
              <span className="text-[10px] font-bold text-black font-display">K</span>
            </div>
            <span className="text-xs font-semibold tracking-tight text-slate-200 hidden sm:inline">
              KomaDesk Native
            </span>
            <span className="text-[10px] font-mono px-1.5 py-0.2 rounded bg-[#1b1f27] text-slate-400 border border-[#22262e] hidden md:inline">
              v1.0.0 (Rust/Web)
            </span>
          </div>
        </div>

        {/* Center: Global Search Bar Trigger (Ctrl+K) */}
        <button
          onClick={() => setPaletteOpen(true)}
          className="flex items-center gap-2 px-3 py-1 rounded-md bg-[#14171c] hover:bg-[#1b1f27] border border-[#22262e] text-xs text-slate-400 hover:text-slate-200 transition-all max-w-xs sm:max-w-md w-full mx-3 justify-between group shadow-xs"
        >
          <div className="flex items-center gap-2 min-w-0">
            <Search className="w-3.5 h-3.5 text-slate-500 group-hover:text-[#FF5722] transition-colors shrink-0" />
            <span className="truncate">Search Manga or paste direct URL...</span>
          </div>
          <kbd className="hidden sm:inline-flex items-center px-1.5 py-0.5 text-[10px] font-mono font-semibold rounded bg-[#101216] border border-[#22262e] text-slate-500">
            Ctrl+K
          </kbd>
        </button>

        {/* Right: Live Connector Latency Chips & Native Window Controls */}
        <div className="flex items-center gap-2 sm:gap-3">
          {/* Connector latencies */}
          <div className="hidden lg:flex items-center gap-2 text-[11px] font-mono">
            {sources.map((s) => (
              <div
                key={s.id}
                onClick={() => onNavigate("settings")}
                className="flex items-center gap-1.5 px-2 py-0.5 rounded bg-[#14171c] border border-[#22262e] hover:border-slate-600 transition-colors cursor-pointer"
                title={`${s.name}: ${s.lastLatencyMs || 150}ms (${s.status})`}
              >
                <span
                  className={`w-1.5 h-1.5 rounded-full ${
                    s.status === "online" ? "bg-emerald-400" : "bg-amber-400"
                  }`}
                />
                <span className="text-slate-400 font-bold">{s.badgeCode}</span>
                <span className="text-slate-500">{s.lastLatencyMs || 150}ms</span>
              </div>
            ))}
          </div>

          {/* Window action buttons simulation */}
          <div className="flex items-center gap-1.5 pl-2 border-l border-[#22262e]">
            <button
              onClick={() =>
                window.scrollTo({ top: 0, behavior: "smooth" })
              }
              className="p-1 rounded text-slate-500 hover:text-slate-300 hover:bg-[#1b1f27]"
              title="Minimize"
            >
              <Minus className="w-3 h-3" />
            </button>
            <button
              onClick={() => {
                if (!document.fullscreenElement) {
                  document.documentElement.requestFullscreen().catch(() => {});
                } else {
                  document.exitFullscreen().catch(() => {});
                }
              }}
              className="p-1 rounded text-slate-500 hover:text-slate-300 hover:bg-[#1b1f27]"
              title="Fullscreen (F)"
            >
              <Square className="w-2.5 h-2.5" />
            </button>
          </div>
        </div>
      </header>

      {/* Body: Sidebar + Main Content View */}
      <div className="flex flex-1 min-h-0">
        {/* Desktop Sidebar */}
        <aside
          className={`hidden md:flex flex-col border-r border-[#22262e] bg-[#101216] transition-all duration-200 select-none ${
            collapsed ? "w-16" : "w-60"
          }`}
        >
          {/* Logo & Toggle Header */}
          <div className="flex items-center justify-between p-3.5 border-b border-[#22262e]">
            <div onClick={() => onNavigate("discover")}>
              <KomaLogo compact={collapsed} />
            </div>
            <button
              onClick={() => setCollapsed((prev) => !prev)}
              className="text-slate-500 hover:text-slate-200 p-1.5 rounded-lg hover:bg-[#1b1f27] transition-colors"
              title={collapsed ? "Expand sidebar (Ctrl+B)" : "Collapse sidebar (Ctrl+B)"}
            >
              {collapsed ? (
                <PanelLeftOpen className="w-4 h-4" />
              ) : (
                <PanelLeftClose className="w-4 h-4" />
              )}
            </button>
          </div>

          {/* Navigation Links */}
          <nav className="flex-1 p-2 space-y-1 overflow-y-auto">
            {NAV_ITEMS.map((item) => {
              const Icon = item.icon;
              const isActive = currentView === item.id;
              const isLibrary = item.id === "library";
              const isUpdates = item.id === "updates";
              const isTrending = item.id === "trending";

              return (
                <button
                  key={item.id}
                  onClick={() => onNavigate(item.id)}
                  className={`relative flex items-center w-full gap-3 px-3 py-2.5 rounded-xl text-xs font-semibold transition-all ${
                    isActive
                      ? "bg-[#1b1f27] text-white border border-[#2a303c] shadow-xs"
                      : "text-slate-400 hover:text-slate-100 hover:bg-[#14171c]"
                  }`}
                  title={collapsed ? item.label : undefined}
                >
                  <Icon
                    className={`w-4 h-4 shrink-0 transition-colors ${
                      isActive ? "text-[#FF5722]" : "text-slate-400"
                    }`}
                  />
                  {!collapsed && (
                    <span className="flex-1 text-left truncate">{item.label}</span>
                  )}

                  {/* Active bar */}
                  {isActive && (
                    <div className="absolute left-0 top-1.5 bottom-1.5 w-1 rounded-r bg-[#FF5722]" />
                  )}

                  {/* Badges */}
                  {!collapsed && isLibrary && totalUnread > 0 && (
                    <span className="px-1.5 py-0.2 text-[10px] font-mono font-bold rounded-full bg-[#FF5722] text-white">
                      {totalUnread}
                    </span>
                  )}

                  {!collapsed && isTrending && (
                    <span className="px-1.5 py-0.2 text-[9px] font-mono font-bold rounded bg-amber-500/15 text-amber-400 border border-amber-500/30">
                      HOT
                    </span>
                  )}

                  {!collapsed && isUpdates && (
                    <span className="w-2 h-2 rounded-full bg-[#FF5722] animate-pulse" />
                  )}
                </button>
              );
            })}
          </nav>

          {/* Bottom Sidebar: Sources Quick Status & Ping */}
          <div className="p-3 border-t border-[#22262e] bg-[#0d0f13]">
            {!collapsed ? (
              <div className="space-y-2">
                <div className="flex items-center justify-between text-[11px] font-mono text-slate-500">
                  <span>LIVE CONNECTORS</span>
                  <button
                    onClick={() => komaStore.pingSources()}
                    className="flex items-center gap-1 text-[#FF5722] hover:text-[#FF7A50] transition-colors"
                    title="Ping endpoints now"
                  >
                    <Zap className="w-3 h-3" />
                    <span>Ping</span>
                  </button>
                </div>

                <div className="space-y-1.5">
                  {sources.map((s) => (
                    <div
                      key={s.id}
                      onClick={() => onNavigate("settings")}
                      className="flex items-center justify-between p-1.5 rounded-lg bg-[#14171c] border border-[#22262e] hover:border-slate-600 transition-colors cursor-pointer text-xs"
                    >
                      <div className="flex items-center gap-1.5 min-w-0">
                        <SourceBadge sourceId={s.id} size="xs" showName={false} />
                        <span className="text-slate-300 truncate font-medium">
                          {s.name}
                        </span>
                      </div>
                      <span className="text-[10px] font-mono text-slate-500">
                        {s.lastLatencyMs || 150}ms
                      </span>
                    </div>
                  ))}
                </div>

                <div className="pt-2 text-center text-[10px] text-slate-500 font-mono">
                  Offline SQLite & Catalog Ready
                </div>
              </div>
            ) : (
              <div className="flex flex-col items-center gap-2">
                <button
                  onClick={() => komaStore.pingSources()}
                  className="p-2 rounded-lg bg-[#14171c] text-[#FF5722] hover:bg-[#1b1f27]"
                  title="Ping Connectors"
                >
                  <Zap className="w-3.5 h-3.5" />
                </button>
              </div>
            )}
          </div>
        </aside>

        {/* Mobile Sidebar Drawer */}
        {mobileOpen && (
          <div
            onClick={() => setMobileOpen(false)}
            className="md:hidden fixed inset-0 z-50 bg-black/80 backdrop-blur-xs flex"
          >
            <div
              onClick={(e) => e.stopPropagation()}
              className="w-64 bg-[#101216] border-r border-[#22262e] flex flex-col h-full p-4"
            >
              <div className="flex items-center justify-between pb-4 border-b border-[#22262e]">
                <KomaLogo />
                <button
                  onClick={() => setMobileOpen(false)}
                  className="text-slate-400 hover:text-white p-1"
                >
                  <X className="w-5 h-5" />
                </button>
              </div>

              <nav className="flex-1 py-4 space-y-1 overflow-y-auto">
                {NAV_ITEMS.map((item) => {
                  const Icon = item.icon;
                  const isActive = currentView === item.id;
                  return (
                    <button
                      key={item.id}
                      onClick={() => {
                        onNavigate(item.id);
                        setMobileOpen(false);
                      }}
                      className={`flex items-center w-full gap-3 px-3 py-2.5 rounded-xl text-sm font-semibold ${
                        isActive
                          ? "bg-[#1b1f27] text-white border border-[#2a303c]"
                          : "text-slate-400 hover:bg-[#14171c] hover:text-white"
                      }`}
                    >
                      <Icon
                        className={`w-4 h-4 ${
                          isActive ? "text-[#FF5722]" : "text-slate-400"
                        }`}
                      />
                      <span>{item.label}</span>
                    </button>
                  );
                })}
              </nav>

              <div className="pt-4 border-t border-[#22262e] text-xs text-slate-500 font-mono">
                KomaDesk Native v1.0.0
              </div>
            </div>
          </div>
        )}

        {/* Main Content Viewport */}
        <main className="flex-1 min-w-0 overflow-y-auto">{children}</main>
      </div>

      {/* Global Command Palette */}
      <CommandPalette
        open={paletteOpen}
        onClose={() => setPaletteOpen(false)}
        onNavigate={onNavigate}
      />
    </div>
  );
}
