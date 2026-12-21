import { useState, useEffect, useMemo, useRef } from "react";
import {
  Search,
  Link2,
  Compass,
  Library,
  Globe,
  Bell,
  History,
  Settings,
  ArrowRight,
  Zap,
  Flame,
} from "lucide-react";
import { SourceBadge } from "./SourceBadge";
import { asset } from "../lib/types";
import { parseDirectMangaUrl, type SourceId } from "../lib/types";
import { komaStore } from "../lib/storage";
import { searchLiveManga } from "../lib/anilist";
import { useToast } from "./ToastProvider";

interface CommandPaletteProps {
  open: boolean;
  onClose: () => void;
  onNavigate: (
    view: string,
    params?: { sourceId?: SourceId; slug?: string; chapterId?: string }
  ) => void;
}

export function CommandPalette({
  open,
  onClose,
  onNavigate,
}: CommandPaletteProps) {
  const { toast } = useToast();
  const [query, setQuery] = useState("");
  const [selectedIndex, setSelectedIndex] = useState(0);

  const inputRef = useRef<HTMLInputElement>(null);

  const [catalog, setCatalog] = useState(() => komaStore.getCatalog());

  useEffect(() => {
    return komaStore.subscribe(() => {
      setCatalog([...komaStore.getCatalog()]);
    });
  }, []);

  useEffect(() => {
    const q = query.trim();
    if (!open || q.length < 2) return;
    let cancelled = false;
    const t = window.setTimeout(async () => {
      try {
        const results = await searchLiveManga({ search: q, perPage: 12 });
        if (!cancelled && results.length > 0) {
          komaStore.mergeCatalogItems(results);
        }
      } catch {
        // ignore network errors
      }
    }, 300);
    return () => {
      cancelled = true;
      window.clearTimeout(t);
    };
  }, [query, open]);

  // Detect direct URL paste
  const directUrlMatch = useMemo(() => {
    if (!query.trim()) return null;
    return parseDirectMangaUrl(query);
  }, [query]);

  // Filter items
  const filteredManga = useMemo(() => {
    if (!query.trim()) return catalog.slice(0, 8);
    const q = query.toLowerCase();
    return catalog
      .filter(
        (m) =>
          m.title.toLowerCase().includes(q) ||
          m.author?.toLowerCase().includes(q) ||
          m.genres.some((g) => g.toLowerCase().includes(q))
      )
      .slice(0, 10);
  }, [catalog, query]);

  const navItems = [
    { id: "nav-discover", label: "Discover Series", view: "discover", icon: Compass },
    { id: "nav-trending", label: "Trending & Charts", view: "trending", icon: Flame },
    { id: "nav-library", label: "My Library", view: "library", icon: Library },
    { id: "nav-browse", label: "Browse Sources", view: "browse", icon: Globe },
    { id: "nav-updates", label: "Release Updates", view: "updates", icon: Bell },
    { id: "nav-history", label: "Reading History", view: "history", icon: History },
    { id: "nav-settings", label: "Sources & Settings", view: "settings", icon: Settings },
  ];

  const filteredNav = useMemo(() => {
    if (!query.trim()) return navItems;
    const q = query.toLowerCase();
    return navItems.filter((n) => n.label.toLowerCase().includes(q));
  }, [query]);

  const popularQuickPills = [
    "Kurogane",
    "Solo Leveling",
    "Cyberpunk",
    "Isekai",
    "Seinen",
    "Action",
    "Romance",
  ];

  useEffect(() => {
    if (open) {
      setQuery("");
      setSelectedIndex(0);
      setTimeout(() => inputRef.current?.focus(), 40);
    }
  }, [open]);

  // Handle keyboard navigation (ArrowDown, ArrowUp, Enter, Escape)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (!open) return;
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      } else if (e.key === "ArrowDown") {
        e.preventDefault();
        setSelectedIndex((prev) => (prev + 1) % Math.max(1, filteredManga.length));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setSelectedIndex((prev) =>
          prev === 0 ? Math.max(0, filteredManga.length - 1) : prev - 1
        );
      } else if (e.key === "Enter") {
        e.preventDefault();
        if (directUrlMatch) {
          handleDirectUrlImport();
        } else if (filteredManga[selectedIndex]) {
          const selected = filteredManga[selectedIndex];
          handleSelectManga(selected.sourceId, selected.externalSlug);
        }
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, onClose, filteredManga, selectedIndex, directUrlMatch]);

  if (!open) return null;

  const handleSelectManga = (sourceId: SourceId, slug: string) => {
    onNavigate("detail", { sourceId, slug });
    onClose();
  };

  const handleDirectUrlImport = () => {
    if (!directUrlMatch) return;
    const existing = komaStore.getManga(
      directUrlMatch.sourceId,
      directUrlMatch.externalSlug
    );
    if (existing) {
      onNavigate("detail", {
        sourceId: directUrlMatch.sourceId,
        slug: directUrlMatch.externalSlug,
      });
      onClose();
      return;
    }

    // Auto-create imported manga
    const newManga = {
      sourceId: directUrlMatch.sourceId,
      externalSlug: directUrlMatch.externalSlug,
      sourceUrl: `https://${directUrlMatch.sourceId}.com/manga/${directUrlMatch.externalSlug}`,
      title: directUrlMatch.externalSlug
        .split(/[-._]/)
        .map((w) => w.charAt(0).toUpperCase() + w.slice(1))
        .join(" "),
      altTitles: "Imported from URL",
      author: "Direct Connector",
      artist: "Various",
      description: `Live series imported directly from ${directUrlMatch.sourceId}. Chapters and covers sync on demand.`,
      coverUrl: asset("images/cover-kurogane.png"),
      fallbackCover: asset("images/cover-kurogane.png"),
      status: "Ongoing",
      format: "Manga",
      genres: ["Imported", "Live"],
      rating: 4.8,
      year: 2025,
      latestChapterText: "Ch. 1",
      latestChapterNum: 1,
      liveFetchMode: "live" as const,
      viewsToday: 12000,
      viewsMonth: 95000,
      chapters: [
        {
          externalId: "chapter-1",
          sourceUrl: `https://${directUrlMatch.sourceId}.com/manga/${directUrlMatch.externalSlug}/chapter-1`,
          chapterNumber: 1,
          chapterLabel: "Ch. 1",
          title: "Chapter 1",
          scanlator: "Direct Live",
          publishedText: "Today",
          pageCount: 6,
          pages: [
            asset("images/manga-page-01.png"),
            asset("images/manga-page-02.png"),
            asset("images/manga-page-03.png"),
            asset("images/manga-page-04.png"),
          ],
        },
      ],
    };

    komaStore.addCustomManga(newManga);
    toast({
      title: "Manga Imported",
      description: `Loaded "${newManga.title}" from ${directUrlMatch.sourceId}`,
      type: "success",
    });
    onNavigate("detail", {
      sourceId: directUrlMatch.sourceId,
      slug: directUrlMatch.externalSlug,
    });
    onClose();
  };

  return (
    <div
      onClick={onClose}
      className="fixed inset-0 z-50 flex items-start justify-center pt-16 sm:pt-20 px-4 bg-black/80 backdrop-blur-md animate-in fade-in duration-150"
    >
      <div
        onClick={(e) => e.stopPropagation()}
        className="relative w-full max-w-2xl rounded-2xl bg-[#14171c] border border-[#22262e] shadow-2xl shadow-black overflow-hidden flex flex-col max-h-[82vh]"
      >
        {/* Search Header */}
        <div className="flex items-center gap-3 px-4 py-3.5 border-b border-[#22262e] bg-[#101216]">
          <Search className="w-5 h-5 text-slate-400 shrink-0" />
          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setSelectedIndex(0);
            }}
            placeholder="Search manga, genres, or paste direct URL..."
            className="flex-1 bg-transparent text-slate-100 placeholder:text-slate-500 text-sm outline-none font-medium"
          />
          {query && (
            <button
              onClick={() => setQuery("")}
              className="text-xs font-mono text-slate-500 hover:text-slate-300 px-1.5 py-0.5 rounded bg-[#1b1f27]"
            >
              Clear
            </button>
          )}
          <span className="hidden sm:inline-block px-1.5 py-0.5 rounded bg-[#1b1f27] border border-[#22262e] text-[10px] font-mono text-slate-400">
            ESC
          </span>
        </div>

        {/* Quick Search Tags */}
        <div className="flex items-center gap-1.5 px-4 py-2 border-b border-[#22262e] bg-[#0e1014] overflow-x-auto no-scrollbar text-xs">
          <span className="text-[11px] font-mono text-slate-500 shrink-0 mr-1">
            Suggestions:
          </span>
          {popularQuickPills.map((pill) => (
            <button
              key={pill}
              onClick={() => setQuery(pill)}
              className="px-2 py-0.5 rounded-md bg-[#14171c] hover:bg-[#1b1f27] border border-[#22262e] text-slate-400 hover:text-white text-[11px] font-medium transition-colors shrink-0"
            >
              {pill}
            </button>
          ))}
        </div>

        {/* Results List */}
        <div className="overflow-y-auto p-2 space-y-4">
          {/* Direct URL Detected Banner */}
          {directUrlMatch && (
            <div className="p-3 rounded-xl bg-[#FF5722]/10 border border-[#FF5722]/30 flex items-center justify-between">
              <div className="flex items-center gap-2.5 min-w-0">
                <div className="p-2 rounded-lg bg-[#FF5722]/20 text-[#FF5722]">
                  <Link2 className="w-4 h-4" />
                </div>
                <div className="min-w-0">
                  <div className="flex items-center gap-2">
                    <span className="text-xs font-semibold text-white">
                      Direct Manga URL Detected
                    </span>
                    <SourceBadge sourceId={directUrlMatch.sourceId} size="xs" />
                  </div>
                  <p className="text-xs font-mono text-slate-400 truncate">
                    Slug: {directUrlMatch.externalSlug}
                  </p>
                </div>
              </div>
              <button
                onClick={handleDirectUrlImport}
                className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[#FF5722] text-white text-xs font-semibold hover:bg-[#FF6E40] transition-colors shrink-0 shadow-md"
              >
                <span>Import & Read</span>
                <ArrowRight className="w-3.5 h-3.5" />
              </button>
            </div>
          )}

          {/* Manga results */}
          <div>
            <div className="px-2 py-1 text-[11px] font-mono uppercase tracking-wider text-slate-500">
              {query.trim() ? "Search Results" : "Top Suggestions & In Library"}
            </div>
            <div className="space-y-1 mt-1">
              {filteredManga.length === 0 ? (
                <div className="p-6 text-center text-slate-500 text-xs">
                  No manga matching "{query}". Try pasting a direct URL or searching another title.
                </div>
              ) : (
                filteredManga.map((m, idx) => {
                  const isSelected = idx === selectedIndex;
                  return (
                    <div
                      key={`${m.sourceId}-${m.externalSlug}`}
                      onClick={() => handleSelectManga(m.sourceId, m.externalSlug)}
                      onMouseEnter={() => setSelectedIndex(idx)}
                      className={`flex items-center gap-3 p-2 rounded-xl transition-all cursor-pointer group ${
                        isSelected
                          ? "bg-[#1b1f27] border border-[#2a303c] shadow-xs"
                          : "hover:bg-[#181c22]"
                      }`}
                    >
                      <img
                        src={m.coverUrl}
                        alt={m.title}
                        className="w-10 h-14 object-cover rounded-md border border-[#22262e] shrink-0"
                      />
                      <div className="flex-1 min-w-0">
                        <div className="flex items-center gap-2">
                          <span
                            className={`text-sm font-semibold transition-colors truncate ${
                              isSelected ? "text-[#FF5722]" : "text-slate-100"
                            }`}
                          >
                            {m.title}
                          </span>
                          <SourceBadge sourceId={m.sourceId} size="xs" />
                          {m.viewsToday && m.viewsToday > 30000 && (
                            <span className="flex items-center gap-0.5 text-[10px] font-mono text-amber-400">
                              <Flame className="w-2.5 h-2.5 fill-amber-400" />
                              <span>Hot</span>
                            </span>
                          )}
                        </div>
                        <p className="text-xs text-slate-400 truncate mt-0.5">
                          {m.author} â€¢ {m.genres.slice(0, 3).join(", ")}
                        </p>
                      </div>
                      <div className="text-right shrink-0">
                        <span className="text-xs font-mono text-slate-400 group-hover:text-slate-200">
                          {m.latestChapterText}
                        </span>
                        {isSelected && (
                          <span className="block text-[10px] font-mono text-[#FF5722]">
                            Press Enter â†µ
                          </span>
                        )}
                      </div>
                    </div>
                  );
                })
              )}
            </div>
          </div>

          {/* Quick Navigation items */}
          <div className="pt-2 border-t border-[#22262e]">
            <div className="px-2 py-1 text-[11px] font-mono uppercase tracking-wider text-slate-500">
              Jump To View
            </div>
            <div className="grid grid-cols-2 gap-1 mt-1">
              {filteredNav.map((n) => {
                const Icon = n.icon;
                return (
                  <button
                    key={n.id}
                    onClick={() => {
                      onNavigate(n.view);
                      onClose();
                    }}
                    className="flex items-center gap-2.5 px-3 py-2 rounded-xl text-left text-xs font-medium text-slate-300 hover:bg-[#1b1f27] hover:text-white transition-colors"
                  >
                    <Icon className="w-4 h-4 text-slate-400" />
                    <span>{n.label}</span>
                  </button>
                );
              })}
            </div>
          </div>

          {/* Quick Actions */}
          <div className="pt-2 border-t border-[#22262e] flex items-center justify-between px-2 text-[11px] text-slate-500">
            <span className="font-mono">
              Use <span className="text-slate-400">â†‘ / â†“</span> to navigate,{" "}
              <span className="text-slate-400">Enter</span> to select
            </span>
            <button
              onClick={() => {
                komaStore.pingSources();
                toast({
                  title: "Sources Pinged",
                  description: "All 3 live connectors latency updated.",
                  type: "info",
                });
              }}
              className="flex items-center gap-1 text-slate-400 hover:text-white transition-colors"
            >
              <Zap className="w-3 h-3 text-[#FF5722]" />
              <span>Ping Connectors</span>
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
