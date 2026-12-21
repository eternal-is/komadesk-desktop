import { useState, useMemo, useEffect } from "react";
import {
  Globe,
  Search,
  ExternalLink,
  ArrowUpDown,
  X,
} from "lucide-react";
import { MangaCard } from "../components/MangaCard";
import { SourceBadge } from "../components/SourceBadge";
import { SOURCE_META, type SourceId } from "../lib/types";
import { komaStore } from "../lib/storage";
import { searchLiveManga } from "../lib/anilist";
import { useToast } from "../components/ToastProvider";

interface BrowseViewProps {
  onSelectManga: (sourceId: SourceId, slug: string) => void;
  onReadChapter: (sourceId: SourceId, slug: string, chapterId: string) => void;
}

export function BrowseView({ onSelectManga, onReadChapter }: BrowseViewProps) {
  const { toast } = useToast();
  const [selectedSource, setSelectedSource] = useState<SourceId | "all">("all");
  const [searchQuery, setSearchQuery] = useState("");
  const [selectedFormat, setSelectedFormat] = useState<string>("all");
  const [selectedGenre, setSelectedGenre] = useState<string>("all");
  const [sortBy, setSortBy] = useState<"viewsToday" | "viewsMonth" | "rating" | "title">("viewsToday");

  const [catalog, setCatalog] = useState(komaStore.getCatalog());
  const sources = komaStore.getSources();
  const [library, setLibrary] = useState(komaStore.getLibrary());
  const [isSearching, setIsSearching] = useState(false);

  useEffect(() => {
    return komaStore.subscribe(() => {
      setCatalog([...komaStore.getCatalog()]);
      setLibrary([...komaStore.getLibrary()]);
    });
  }, []);

  useEffect(() => {
    const q = searchQuery.trim();
    if (q.length < 2) return;
    let cancelled = false;
    setIsSearching(true);
    const t = window.setTimeout(async () => {
      try {
        const results = await searchLiveManga({
          search: q,
          genre: selectedGenre !== "all" ? selectedGenre : undefined,
        });
        if (!cancelled && results.length > 0) {
          komaStore.mergeCatalogItems(results);
        }
      } catch {
        // fallback to local filter silently
      } finally {
        if (!cancelled) setIsSearching(false);
      }
    }, 350);
    return () => {
      cancelled = true;
      window.clearTimeout(t);
    };
  }, [searchQuery, selectedGenre]);

  const activeSourceMeta =
    selectedSource !== "all" ? SOURCE_META[selectedSource] : null;
  const activeSourceConfig =
    selectedSource !== "all"
      ? sources.find((s) => s.id === selectedSource)
      : null;

  // Extract unique genres for the selected source or all
  const availableGenres = useMemo(() => {
    const counts: Record<string, number> = {};
    catalog
      .filter((m) => selectedSource === "all" || m.sourceId === selectedSource)
      .forEach((m) => {
        m.genres.forEach((g) => {
          counts[g] = (counts[g] || 0) + 1;
        });
      });
    return Object.entries(counts).sort((a, b) => b[1] - a[1]);
  }, [catalog, selectedSource]);

  const filteredManga = useMemo(() => {
    let result = catalog.filter((m) => {
      if (selectedSource !== "all" && m.sourceId !== selectedSource) {
        return false;
      }
      if (selectedFormat !== "all" && m.format.toLowerCase() !== selectedFormat) {
        return false;
      }
      if (selectedGenre !== "all" && !m.genres.some((g) => g.toLowerCase() === selectedGenre.toLowerCase())) {
        return false;
      }
      if (searchQuery.trim()) {
        const q = searchQuery.toLowerCase();
        return (
          m.title.toLowerCase().includes(q) ||
          m.author?.toLowerCase().includes(q) ||
          m.genres.some((g) => g.toLowerCase().includes(q))
        );
      }
      return true;
    });

    result.sort((a, b) => {
      if (sortBy === "viewsToday") {
        return (b.viewsToday || 0) - (a.viewsToday || 0);
      }
      if (sortBy === "viewsMonth") {
        return (b.viewsMonth || 0) - (a.viewsMonth || 0);
      }
      if (sortBy === "rating") {
        return b.rating - a.rating;
      }
      if (sortBy === "title") {
        return a.title.localeCompare(b.title);
      }
      return 0;
    });

    return result;
  }, [catalog, selectedSource, selectedFormat, selectedGenre, searchQuery, sortBy]);

  return (
    <div className="p-4 sm:p-6 lg:p-8 space-y-6 max-w-7xl mx-auto">
      {/* Header */}
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4">
        <div>
          <div className="flex items-center gap-2">
            <Globe className="w-5 h-5 text-[#FF5722]" />
            <h1 className="text-xl sm:text-2xl font-display font-extrabold tracking-tight text-white">
              Browse Connectors
            </h1>
          </div>
          <p className="text-xs sm:text-sm text-slate-400 mt-1">
            MangaHub, MangaGeko, and MangaKatana concurrent native feeds
          </p>
        </div>

        {/* Source Switcher */}
        <div className="flex items-center gap-1.5 p-1 rounded-xl bg-[#14171c] border border-[#22262e]">
          <button
            onClick={() => {
              setSelectedSource("all");
              setSelectedGenre("all");
            }}
            className={`px-3 py-1.5 rounded-lg text-xs font-semibold transition-colors ${
              selectedSource === "all"
                ? "bg-[#1b1f27] text-white"
                : "text-slate-400 hover:text-white"
            }`}
          >
            All Sources
          </button>
          <button
            onClick={() => {
              setSelectedSource("mangahub");
              setSelectedGenre("all");
            }}
            className={`px-3 py-1.5 rounded-lg text-xs font-semibold transition-colors ${
              selectedSource === "mangahub"
                ? "bg-[#FF5722] text-white"
                : "text-slate-400 hover:text-white"
            }`}
          >
            MangaHub
          </button>
          <button
            onClick={() => {
              setSelectedSource("mangageko");
              setSelectedGenre("all");
            }}
            className={`px-3 py-1.5 rounded-lg text-xs font-semibold transition-colors ${
              selectedSource === "mangageko"
                ? "bg-emerald-500 text-white"
                : "text-slate-400 hover:text-white"
            }`}
          >
            MangaGeko
          </button>
          <button
            onClick={() => {
              setSelectedSource("mangakatana");
              setSelectedGenre("all");
            }}
            className={`px-3 py-1.5 rounded-lg text-xs font-semibold transition-colors ${
              selectedSource === "mangakatana"
                ? "bg-sky-500 text-white"
                : "text-slate-400 hover:text-white"
            }`}
          >
            MangaKatana
          </button>
        </div>
      </div>

      {/* Selected Source Connector Health Card */}
      {activeSourceMeta && activeSourceConfig && (
        <div className="p-4 rounded-xl bg-[#14171c] border border-[#22262e] flex flex-col sm:flex-row sm:items-center justify-between gap-3">
          <div className="flex items-center gap-3">
            <SourceBadge sourceId={activeSourceMeta.id} size="md" showName />
            <div>
              <p className="text-xs text-slate-300">
                {activeSourceMeta.description}
              </p>
              <div className="flex items-center gap-3 mt-1 text-[11px] font-mono text-slate-400">
                <span>Base: {activeSourceMeta.baseUrl}</span>
                <span>•</span>
                <span className="text-emerald-400">
                  Latency: {activeSourceConfig.lastLatencyMs || 150}ms
                </span>
              </div>
            </div>
          </div>

          <a
            href={activeSourceMeta.baseUrl}
            target="_blank"
            rel="noopener noreferrer"
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[#1b1f27] hover:bg-[#22262e] text-xs font-semibold text-slate-200 border border-[#2a303c] transition-colors shrink-0"
          >
            <span>Open {activeSourceMeta.displayAlias}</span>
            <ExternalLink className="w-3.5 h-3.5" />
          </a>
        </div>
      )}

      {/* Search, Sort, and Format Controls */}
      <div className="flex flex-col sm:flex-row items-stretch sm:items-center justify-between gap-3">
        <div className="relative flex-1 sm:max-w-md">
          <Search className="w-4 h-4 text-slate-500 absolute left-3 top-1/2 -translate-y-1/2" />
          <input
            type="text"
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder="Search live manga catalog (AniList), authors, genres..."
            className="w-full pl-9 pr-20 py-2 rounded-xl bg-[#14171c] border border-[#22262e] text-xs sm:text-sm text-slate-200 placeholder:text-slate-500 outline-none focus:border-[#FF5722]"
          />
          {isSearching && (
            <span className="absolute right-3 top-1/2 -translate-y-1/2 text-[10px] font-mono text-[#FF5722]">
              Live...
            </span>
          )}
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {/* Format buttons */}
          <div className="flex items-center gap-1 p-1 rounded-lg bg-[#14171c] border border-[#22262e] text-xs">
            {["all", "manga", "manhwa", "manhua"].map((fmt) => (
              <button
                key={fmt}
                onClick={() => setSelectedFormat(fmt)}
                className={`px-2 py-0.5 rounded capitalize text-[11px] font-mono transition-colors ${
                  selectedFormat === fmt
                    ? "bg-[#1b1f27] text-white font-semibold"
                    : "text-slate-500 hover:text-slate-300"
                }`}
              >
                {fmt}
              </button>
            ))}
          </div>

          {/* Sort selection */}
          <div className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[#14171c] border border-[#22262e] text-xs text-slate-300">
            <ArrowUpDown className="w-3.5 h-3.5 text-slate-500" />
            <select
              value={sortBy}
              onChange={(e) => setSortBy(e.target.value as any)}
              className="bg-transparent outline-none text-xs font-medium cursor-pointer"
            >
              <option value="viewsToday" className="bg-[#14171c]">
                Most Popular Today
              </option>
              <option value="viewsMonth" className="bg-[#14171c]">
                Trending This Month
              </option>
              <option value="rating" className="bg-[#14171c]">
                Highest Rating
              </option>
              <option value="title" className="bg-[#14171c]">
                Alphabetical (Title)
              </option>
            </select>
          </div>
        </div>
      </div>

      {/* Genre Filter Pills */}
      <div className="space-y-2">
        <div className="flex items-center justify-between text-xs">
          <span className="font-mono text-slate-500 text-[11px]">
            Filter by Genre ({availableGenres.length}):
          </span>
          {selectedGenre !== "all" && (
            <button
              onClick={() => setSelectedGenre("all")}
              className="flex items-center gap-1 text-[#FF5722] hover:underline"
            >
              <span>Clear Filter</span>
              <X className="w-3 h-3" />
            </button>
          )}
        </div>

        <div className="flex items-center gap-1.5 overflow-x-auto no-scrollbar pb-1 text-xs">
          <button
            onClick={() => setSelectedGenre("all")}
            className={`px-2.5 py-1 rounded-lg font-medium transition-colors shrink-0 ${
              selectedGenre === "all"
                ? "bg-[#1b1f27] text-white border border-[#384252] font-semibold"
                : "text-slate-500 hover:text-slate-300 bg-[#101216]"
            }`}
          >
            All
          </button>
          {availableGenres.map(([g, count]) => (
            <button
              key={g}
              onClick={() => setSelectedGenre(g)}
              className={`flex items-center gap-1 px-2.5 py-1 rounded-lg font-medium transition-colors shrink-0 ${
                selectedGenre.toLowerCase() === g.toLowerCase()
                  ? "bg-[#FF5722] text-white font-semibold"
                  : "text-slate-400 hover:text-slate-200 bg-[#14171c] border border-[#22262e]"
              }`}
            >
              <span>{g}</span>
              <span className="text-[10px] font-mono text-slate-400">({count})</span>
            </button>
          ))}
        </div>
      </div>

      {/* Manga Grid */}
      <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-6 gap-3 sm:gap-4">
        {filteredManga.map((m) => {
          const libEntry = library.find(
            (item) =>
              item.sourceId === m.sourceId &&
              item.externalSlug === m.externalSlug
          );

          return (
            <MangaCard
              key={`${m.sourceId}-${m.externalSlug}`}
              manga={m}
              unreadCount={libEntry?.unreadCount}
              readingStatus={libEntry?.readingStatus}
              favorite={libEntry?.favorite}
              resumeChapterId={libEntry?.lastProgress?.chapterExternalId}
              resumeChapterLabel={libEntry?.lastProgress?.chapterLabel}
              badgeType={
                sortBy === "viewsToday"
                  ? "today"
                  : sortBy === "viewsMonth"
                  ? "month"
                  : "none"
              }
              onSelect={onSelectManga}
              onQuickRead={(src, slug, chId) =>
                onReadChapter(src, slug, chId || "chapter-1")
              }
              onToggleFavorite={(src, slug) => {
                if (libEntry) {
                  komaStore.toggleFavorite(src, slug);
                } else {
                  komaStore.addToLibrary(m, "reading");
                  komaStore.toggleFavorite(src, slug);
                }
                toast({
                  title: "Favorites Updated",
                  description: `Toggled favorite for "${m.title}"`,
                  type: "success",
                });
              }}
              onGenreClick={(g) => setSelectedGenre(g)}
            />
          );
        })}
      </div>
    </div>
  );
}
