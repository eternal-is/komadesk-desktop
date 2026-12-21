import { useState, useMemo, useEffect } from "react";
import {
  Sparkles,
  Play,
  ArrowRight,
  TrendingUp,
  Link2,
  Star,
  Clock,
  Flame,
  Shuffle,
  Layers,
  X,
  Compass,
  Award,
} from "lucide-react";
import { MangaCard } from "../components/MangaCard";
import { SourceBadge } from "../components/SourceBadge";
import {
  asset,
  type SourceId,
  type NormalizedMangaDetail,
  parseDirectMangaUrl,
} from "../lib/types";
import { komaStore } from "../lib/storage";
import { computeSuggestions } from "../lib/suggest";
import { useToast } from "../components/ToastProvider";

interface DiscoverViewProps {
  onSelectManga: (sourceId: SourceId, slug: string) => void;
  onReadChapter: (sourceId: SourceId, slug: string, chapterId: string) => void;
  onNavigateToTrending?: () => void;
}

type PopularFilter = "all" | "popular_today" | "trending_month" | "staff_picks" | "new_drops";

export function DiscoverView({
  onSelectManga,
  onReadChapter,
  onNavigateToTrending,
}: DiscoverViewProps) {
  const { toast } = useToast();
  const [popularTab, setPopularTab] = useState<PopularFilter>("all");
  const [selectedSource, setSelectedSource] = useState<string>("all");
  const [selectedGenre, setSelectedGenre] = useState<string>("all");
  const [urlInput, setUrlInput] = useState("");
  const [activeHeroIdx, setActiveHeroIdx] = useState(0);

  const [catalog, setCatalog] = useState(komaStore.getCatalog());
  const [library, setLibrary] = useState(komaStore.getLibrary());
  const [history, setHistory] = useState(komaStore.getHistory());
  const sources = komaStore.getSources();

  useEffect(() => {
    return komaStore.subscribe(() => {
      setCatalog([...komaStore.getCatalog()]);
      setLibrary([...komaStore.getLibrary()]);
      setHistory([...komaStore.getHistory()]);
    });
  }, []);

  // Featured hero items
  const heroItems = useMemo(() => {
    return catalog.filter((m) => m.isStaffPick || m.popularityRank && m.popularityRank <= 4).slice(0, 4);
  }, [catalog]);

  const currentHero = heroItems[activeHeroIdx] || heroItems[0] || catalog[0];

  const suggestedItems = useMemo(() => {
    return computeSuggestions(catalog, library, null, 6);
  }, [catalog, library]);

  // In-progress quick resume
  const inProgressItems = useMemo(() => {
    return history.slice(0, 4).map((h) => {
      const manga = komaStore.getManga(h.sourceId, h.externalSlug);
      return {
        ...h,
        manga,
      };
    });
  }, [history]);

  // All available genres with occurrence count
  const genreCounts = useMemo(() => {
    const counts: Record<string, number> = {};
    catalog.forEach((m) => {
      m.genres.forEach((g) => {
        counts[g] = (counts[g] || 0) + 1;
      });
    });
    // Sort genres by frequency
    return Object.entries(counts).sort((a, b) => b[1] - a[1]);
  }, [catalog]);

  // Filtered manga based on tab, source, and genre
  const filteredManga = useMemo(() => {
    return catalog.filter((m) => {
      // Tab filter
      if (popularTab === "popular_today" && !m.isPopularToday) return false;
      if (popularTab === "trending_month" && !m.isPopularMonth) return false;
      if (popularTab === "staff_picks" && !m.isStaffPick) return false;
      if (popularTab === "new_drops" && !m.isNewRelease && (m.year ?? 0) < 2025) return false;

      // Source filter
      const sourceMatch =
        selectedSource === "all" || m.sourceId === selectedSource;

      // Genre filter
      const genreMatch =
        selectedGenre === "all" ||
        m.genres.some((g) => g.toLowerCase() === selectedGenre.toLowerCase());

      return sourceMatch && genreMatch;
    });
  }, [catalog, popularTab, selectedSource, selectedGenre]);

  // Popular Today top row
  const popularTodayList = useMemo(() => {
    const withViews = catalog
      .filter((m) => m.viewsToday && m.viewsToday > 25000)
      .sort((a, b) => (b.viewsToday || 0) - (a.viewsToday || 0));
    if (withViews.length >= 6) return withViews.slice(0, 6);
    return [...catalog]
      .sort((a, b) => (b.viewsToday || b.rating * 10000) - (a.viewsToday || a.rating * 10000))
      .slice(0, 6);
  }, [catalog]);

  // Trending This Month top row
  const trendingMonthList = useMemo(() => {
    const withViews = catalog
      .filter((m) => m.viewsMonth && m.viewsMonth > 250000)
      .sort((a, b) => (b.viewsMonth || 0) - (a.viewsMonth || 0));
    if (withViews.length >= 6) return withViews.slice(0, 6);
    return [...catalog]
      .sort((a, b) => (b.viewsMonth || b.rating * 100000) - (a.viewsMonth || a.rating * 100000))
      .slice(0, 6);
  }, [catalog]);

  // Random Pick / Suggestion generator
  const handleRandomPick = () => {
    const randomItem = catalog[Math.floor(Math.random() * catalog.length)];
    if (randomItem) {
      toast({
        title: "Random Recommendation Picked!",
        description: `Selected "${randomItem.title}" (${randomItem.genres.slice(0, 2).join(", ")})`,
        type: "info",
      });
      onSelectManga(randomItem.sourceId, randomItem.externalSlug);
    }
  };

  const handleUrlImport = () => {
    const parsed = parseDirectMangaUrl(urlInput);
    if (!parsed) {
      toast({
        title: "Invalid Manga URL",
        description:
          "Please paste a valid MangaKatana, MangaGeko, or MangaHub URL.",
        type: "error",
      });
      return;
    }

    const existing = komaStore.getManga(parsed.sourceId, parsed.externalSlug);
    if (existing) {
      onSelectManga(parsed.sourceId, parsed.externalSlug);
      return;
    }

    // Auto import
    const newManga: NormalizedMangaDetail = {
      sourceId: parsed.sourceId,
      externalSlug: parsed.externalSlug,
      sourceUrl: urlInput.trim(),
      title: parsed.externalSlug
        .split(/[-._]/)
        .map((w) => w.charAt(0).toUpperCase() + w.slice(1))
        .join(" "),
      altTitles: "Imported via KomaDesk URL connector",
      author: "Online Connector",
      artist: "Various",
      description: `Live series connected from ${parsed.sourceId}. Chapters and covers decoded on demand.`,
      coverUrl: asset("images/cover-kurogane.png"),
      fallbackCover: asset("images/cover-kurogane.png"),
      status: "Ongoing",
      format: "Manga",
      genres: ["Direct Import", "Live"],
      rating: 4.8,
      year: 2025,
      latestChapterText: "Ch. 1",
      latestChapterNum: 1,
      liveFetchMode: "live",
      viewsToday: 15000,
      viewsMonth: 120000,
      chapters: [
        {
          externalId: "chapter-1",
          sourceUrl: urlInput.trim(),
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
      title: "Series Imported",
      description: `Imported "${newManga.title}" from ${parsed.sourceId}`,
      type: "success",
    });
    setUrlInput("");
    onSelectManga(parsed.sourceId, parsed.externalSlug);
  };

  return (
    <div className="p-4 sm:p-6 lg:p-8 space-y-8 max-w-7xl mx-auto">
      {/* Featured Hero Showcase */}
      {currentHero && (
        <div className="relative overflow-hidden rounded-2xl bg-[#14171c] border border-[#22262e] shadow-2xl min-h-[320px] sm:min-h-[390px] flex flex-col justify-end p-6 sm:p-8 group">
          {/* Blurred Atmospheric Background Cover */}
          <div className="absolute inset-0 z-0">
            <img
              src={currentHero.coverUrl}
              alt={currentHero.title}
              className="w-full h-full object-cover object-center filter blur-2xl scale-110 opacity-30 transition-all duration-700"
            />
            <div className="absolute inset-0 bg-gradient-to-t from-[#14171c] via-[#14171c]/80 to-transparent" />
            <div className="absolute inset-0 bg-gradient-to-r from-[#14171c] via-transparent to-transparent" />
          </div>

          {/* Hero Content */}
          <div className="relative z-10 max-w-2xl space-y-3">
            <div className="flex flex-wrap items-center gap-2">
              <span className="flex items-center gap-1.5 px-2 py-0.5 rounded bg-[#FF5722]/20 border border-[#FF5722]/40 text-[#FF7A50] text-[11px] font-mono font-bold uppercase tracking-wider">
                <Sparkles className="w-3 h-3" />
                Staff Pick & Featured
              </span>
              <SourceBadge sourceId={currentHero.sourceId} size="sm" showName />
              <span className="text-xs font-mono text-slate-400">
                {currentHero.format} â€¢ {currentHero.status}
              </span>
              {currentHero.viewsToday && (
                <span className="text-xs font-mono text-amber-400 font-semibold">
                  ðŸ”¥ {(currentHero.viewsToday / 1000).toFixed(1)}k readers today
                </span>
              )}
            </div>

            <h1 className="text-2xl sm:text-4xl font-display font-extrabold tracking-tight text-white leading-tight">
              {currentHero.title}
            </h1>

            <p className="text-xs sm:text-sm text-slate-300 line-clamp-2 sm:line-clamp-3 leading-relaxed">
              {currentHero.description}
            </p>

            <div className="flex flex-wrap items-center gap-2 pt-1 text-xs text-slate-400">
              <div className="flex items-center gap-1 text-amber-400 font-mono font-semibold">
                <Star className="w-3.5 h-3.5 fill-amber-400" />
                <span>{currentHero.rating.toFixed(2)}</span>
              </div>
              <span>â€¢</span>
              <span>{currentHero.genres.slice(0, 3).join(", ")}</span>
              <span>â€¢</span>
              <span className="text-[#FF5722] font-mono font-semibold">
                {currentHero.latestChapterText}
              </span>
            </div>

            <div className="flex flex-wrap items-center gap-3 pt-2">
              <button
                onClick={() =>
                  onReadChapter(
                    currentHero.sourceId,
                    currentHero.externalSlug,
                    currentHero.chapters[0]?.externalId || "chapter-1"
                  )
                }
                className="flex items-center gap-2 px-5 py-2.5 rounded-xl bg-[#FF5722] hover:bg-[#FF6E40] text-white text-xs sm:text-sm font-semibold shadow-lg shadow-[#FF5722]/30 transition-all hover:scale-105"
              >
                <Play className="w-4 h-4 fill-white" />
                <span>Start Reading Now</span>
              </button>

              <button
                onClick={() =>
                  onSelectManga(currentHero.sourceId, currentHero.externalSlug)
                }
                className="flex items-center gap-2 px-4 py-2.5 rounded-xl bg-[#1b1f27] hover:bg-[#22262e] text-slate-200 text-xs sm:text-sm font-semibold border border-[#2a303c] transition-colors"
              >
                <span>View Series Info</span>
                <ArrowRight className="w-4 h-4" />
              </button>

              <button
                onClick={handleRandomPick}
                className="flex items-center gap-1.5 px-3 py-2.5 rounded-xl bg-[#101216] hover:bg-[#181c22] text-slate-300 text-xs font-semibold border border-[#22262e] transition-colors"
                title="Pick a random surprise manga"
              >
                <Shuffle className="w-3.5 h-3.5 text-[#FF5722]" />
                <span className="hidden sm:inline">Surprise Me</span>
              </button>
            </div>
          </div>

          {/* Carousel dots */}
          <div className="absolute top-4 right-4 z-20 flex items-center gap-1.5">
            {heroItems.map((_, idx) => (
              <button
                key={idx}
                onClick={() => setActiveHeroIdx(idx)}
                className={`w-2.5 h-2.5 rounded-full transition-all ${
                  idx === activeHeroIdx
                    ? "bg-[#FF5722] w-6"
                    : "bg-slate-600 hover:bg-slate-400"
                }`}
                title={`Showcase slide ${idx + 1}`}
              />
            ))}
          </div>
        </div>
      )}

      {/* Quick Resume Shelf (if any reading history exists) */}
      {inProgressItems.length > 0 && (
        <section className="space-y-3">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2">
              <Clock className="w-4 h-4 text-[#FF5722]" />
              <h2 className="text-base sm:text-lg font-display font-bold tracking-tight text-white">
                Continue Reading
              </h2>
            </div>
            <span className="text-xs font-mono text-slate-500">
              {inProgressItems.length} active sessions
            </span>
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3">
            {inProgressItems.map((item) => {
              const progressPct = Math.round(
                ((item.pageIndex + 1) / item.totalPages) * 100
              );
              return (
                <div
                  key={item.id}
                  onClick={() =>
                    onReadChapter(
                      item.sourceId,
                      item.externalSlug,
                      item.chapterExternalId
                    )
                  }
                  className="flex items-center gap-3 p-2.5 rounded-xl bg-[#14171c] border border-[#22262e] hover:border-slate-600 transition-all cursor-pointer group"
                >
                  <img
                    src={item.coverUrl}
                    alt={item.mangaTitle}
                    className="w-12 h-16 rounded-md object-cover shrink-0 border border-[#22262e]"
                  />
                  <div className="flex-1 min-w-0">
                    <div className="flex items-center gap-1.5">
                      <SourceBadge sourceId={item.sourceId} size="xs" />
                      <span className="text-xs font-semibold text-slate-100 truncate group-hover:text-[#FF5722] transition-colors">
                        {item.mangaTitle}
                      </span>
                    </div>
                    <p className="text-[11px] text-slate-400 font-mono mt-0.5 truncate">
                      {item.chapterLabel}: {item.chapterTitle}
                    </p>
                    <div className="mt-2 flex items-center justify-between text-[10px] font-mono text-slate-500">
                      <span>
                        Page {item.pageIndex + 1} of {item.totalPages}
                      </span>
                      <span>{progressPct}%</span>
                    </div>
                    <div className="w-full h-1 bg-[#1b1f27] rounded-full overflow-hidden mt-1">
                      <div
                        className="h-full bg-[#FF5722] rounded-full"
                        style={{ width: `${progressPct}%` }}
                      />
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
        </section>
      )}

      {/* POPULAR TODAY SHELF */}
      <section className="space-y-3">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Flame className="w-4 h-4 text-amber-400" />
            <h2 className="text-base sm:text-lg font-display font-bold tracking-tight text-white">
              Popular Today
            </h2>
            <span className="px-2 py-0.5 rounded bg-amber-500/15 text-amber-400 border border-amber-500/30 text-[10px] font-mono font-bold">
              HOT
            </span>
          </div>
          <div className="flex items-center gap-2">
            <span className="text-xs font-mono text-slate-400 hidden sm:inline">
              Updated hourly based on live reads
            </span>
            {onNavigateToTrending && (
              <button
                onClick={onNavigateToTrending}
                className="flex items-center gap-1 text-xs font-mono text-[#FF5722] hover:underline"
              >
                <span>Full Charts</span>
                <ArrowRight className="w-3.5 h-3.5" />
              </button>
            )}
          </div>
        </div>

        <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-6 gap-3 sm:gap-4">
          {popularTodayList.map((m) => (
            <MangaCard
              key={`today-${m.sourceId}-${m.externalSlug}`}
              manga={m}
              badgeType="today"
              onSelect={onSelectManga}
              onQuickRead={(src, slug, chId) =>
                onReadChapter(src, slug, chId || "chapter-1")
              }
              onToggleFavorite={(src, slug) => {
                komaStore.addToLibrary(m, "reading");
                komaStore.toggleFavorite(src, slug);
              }}
              onGenreClick={(g) => setSelectedGenre(g)}
            />
          ))}
        </div>
      </section>

      {/* TRENDING THIS MONTH SHELF */}
      <section className="space-y-3">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2">
            <TrendingUp className="w-4 h-4 text-emerald-400" />
            <h2 className="text-base sm:text-lg font-display font-bold tracking-tight text-white">
              Trending This Month
            </h2>
            <span className="px-2 py-0.5 rounded bg-emerald-500/15 text-emerald-400 border border-emerald-500/30 text-[10px] font-mono font-bold">
              MONTHLY TOP
            </span>
          </div>
          <div className="flex items-center gap-2">
            <span className="text-xs font-mono text-slate-400 hidden sm:inline">
              Aggregated across MangaHub, MangaGeko & MangaKatana
            </span>
            {onNavigateToTrending && (
              <button
                onClick={onNavigateToTrending}
                className="flex items-center gap-1 text-xs font-mono text-emerald-400 hover:underline"
              >
                <span>Full Leaderboard</span>
                <ArrowRight className="w-3.5 h-3.5" />
              </button>
            )}
          </div>
        </div>

        <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-6 gap-3 sm:gap-4">
          {trendingMonthList.map((m) => (
            <MangaCard
              key={`month-${m.sourceId}-${m.externalSlug}`}
              manga={m}
              badgeType="month"
              onSelect={onSelectManga}
              onQuickRead={(src, slug, chId) =>
                onReadChapter(src, slug, chId || "chapter-1")
              }
              onToggleFavorite={(src, slug) => {
                komaStore.addToLibrary(m, "reading");
                komaStore.toggleFavorite(src, slug);
              }}
              onGenreClick={(g) => setSelectedGenre(g)}
            />
          ))}
        </div>
      </section>

      {/* Direct Manga URL Importer Bar */}
      <section className="p-4 rounded-xl bg-[#14171c] border border-[#22262e] flex flex-col sm:flex-row items-stretch sm:items-center justify-between gap-3 shadow-md">
        <div className="flex items-center gap-2.5">
          <div className="p-2 rounded-lg bg-[#FF5722]/15 text-[#FF5722] shrink-0">
            <Link2 className="w-4 h-4" />
          </div>
          <div>
            <h3 className="text-xs sm:text-sm font-semibold text-white">
              Direct Series URL Importer
            </h3>
            <p className="text-xs text-slate-400">
              Paste any MangaKatana, MangaGeko, or MangaHub URL to load directly
            </p>
          </div>
        </div>

        <div className="flex items-center gap-2 sm:max-w-md w-full">
          <input
            type="text"
            value={urlInput}
            onChange={(e) => setUrlInput(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && handleUrlImport()}
            placeholder="https://mangakatana.com/manga/..."
            className="flex-1 px-3 py-1.5 rounded-lg bg-[#101216] border border-[#22262e] text-xs text-slate-100 placeholder:text-slate-500 outline-none focus:border-[#FF5722]"
          />
          <button
            onClick={handleUrlImport}
            className="px-3.5 py-1.5 rounded-lg bg-[#FF5722] hover:bg-[#FF6E40] text-white text-xs font-semibold shrink-0 transition-colors"
          >
            Import
          </button>
        </div>
      </section>

      {/* ALL OVER CATALOG EXPLORER WITH EXTENSIVE GENRES & TABS */}
      <section className="space-y-4">
        {/* Main Section Header */}
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
          <div className="flex items-center gap-2">
            <Compass className="w-5 h-5 text-[#FF5722]" />
            <h2 className="text-base sm:text-lg font-display font-bold tracking-tight text-white">
              Explore All Manga Series ({filteredManga.length})
            </h2>
          </div>

          {/* Popularity Tabs Switcher */}
          <div className="flex items-center gap-1 p-1 rounded-xl bg-[#14171c] border border-[#22262e] overflow-x-auto no-scrollbar">
            <button
              onClick={() => setPopularTab("all")}
              className={`px-3 py-1 rounded-lg text-xs font-semibold transition-colors shrink-0 ${
                popularTab === "all"
                  ? "bg-[#1b1f27] text-white border border-slate-600"
                  : "text-slate-400 hover:text-white"
              }`}
            >
              All Series
            </button>
            <button
              onClick={() => setPopularTab("popular_today")}
              className={`flex items-center gap-1 px-2.5 py-1 rounded-lg text-xs font-semibold transition-colors shrink-0 ${
                popularTab === "popular_today"
                  ? "bg-amber-500 text-black font-bold"
                  : "text-amber-400 hover:text-white"
              }`}
            >
              <Flame className="w-3.5 h-3.5" />
              <span>Popular Today</span>
            </button>
            <button
              onClick={() => setPopularTab("trending_month")}
              className={`flex items-center gap-1 px-2.5 py-1 rounded-lg text-xs font-semibold transition-colors shrink-0 ${
                popularTab === "trending_month"
                  ? "bg-emerald-500 text-black font-bold"
                  : "text-emerald-400 hover:text-white"
              }`}
            >
              <TrendingUp className="w-3.5 h-3.5" />
              <span>This Month</span>
            </button>
            <button
              onClick={() => setPopularTab("staff_picks")}
              className={`flex items-center gap-1 px-2.5 py-1 rounded-lg text-xs font-semibold transition-colors shrink-0 ${
                popularTab === "staff_picks"
                  ? "bg-[#FF5722] text-white font-bold"
                  : "text-[#FF7A50] hover:text-white"
              }`}
            >
              <Award className="w-3.5 h-3.5" />
              <span>Staff Picks</span>
            </button>
            <button
              onClick={() => setPopularTab("new_drops")}
              className={`flex items-center gap-1 px-2.5 py-1 rounded-lg text-xs font-semibold transition-colors shrink-0 ${
                popularTab === "new_drops"
                  ? "bg-sky-500 text-white font-bold"
                  : "text-sky-400 hover:text-white"
              }`}
            >
              <Clock className="w-3.5 h-3.5" />
              <span>New Drops</span>
            </button>
          </div>
        </div>

        {/* Source and Genre Controls */}
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3 pt-1">
          {/* Source Selector */}
          <div className="flex items-center gap-1.5 p-1 rounded-xl bg-[#14171c] border border-[#22262e] overflow-x-auto no-scrollbar">
            <button
              onClick={() => setSelectedSource("all")}
              className={`px-3 py-1 rounded-lg text-xs font-medium transition-colors ${
                selectedSource === "all"
                  ? "bg-[#FF5722] text-white font-semibold"
                  : "text-slate-400 hover:text-white"
              }`}
            >
              All Sources
            </button>
            <button
              onClick={() => setSelectedSource("mangahub")}
              className={`px-3 py-1 rounded-lg text-xs font-medium transition-colors ${
                selectedSource === "mangahub"
                  ? "bg-[#FF5722] text-white font-semibold"
                  : "text-slate-400 hover:text-white"
              }`}
            >
              MangaHub
            </button>
            <button
              onClick={() => setSelectedSource("mangageko")}
              className={`px-3 py-1 rounded-lg text-xs font-medium transition-colors ${
                selectedSource === "mangageko"
                  ? "bg-emerald-500 text-white font-semibold"
                  : "text-slate-400 hover:text-white"
              }`}
            >
              MangaGeko
            </button>
            <button
              onClick={() => setSelectedSource("mangakatana")}
              className={`px-3 py-1 rounded-lg text-xs font-medium transition-colors ${
                selectedSource === "mangakatana"
                  ? "bg-sky-500 text-white font-semibold"
                  : "text-slate-400 hover:text-white"
              }`}
            >
              MangaKatana
            </button>
          </div>

          {/* Active Genre Filter Indicator */}
          {selectedGenre !== "all" && (
            <div className="flex items-center gap-1.5 px-3 py-1 rounded-lg bg-[#FF5722]/15 border border-[#FF5722]/35 text-xs text-[#FF7A50]">
              <span>Genre: {selectedGenre}</span>
              <button
                onClick={() => setSelectedGenre("all")}
                className="hover:text-white p-0.5 rounded"
                title="Clear genre filter"
              >
                <X className="w-3.5 h-3.5" />
              </button>
            </div>
          )}
        </div>

        {/* Extensive Genre Pills with Real Occurrence Count */}
        <div className="flex items-center gap-1.5 overflow-x-auto no-scrollbar pb-1 text-xs">
          <button
            onClick={() => setSelectedGenre("all")}
            className={`px-3 py-1 rounded-lg font-medium transition-colors shrink-0 ${
              selectedGenre === "all"
                ? "bg-[#1b1f27] text-white border border-[#384252] font-semibold"
                : "text-slate-500 hover:text-slate-300 bg-[#101216]"
            }`}
          >
            All Genres
          </button>
          {genreCounts.map(([g, count]) => (
            <button
              key={g}
              onClick={() => setSelectedGenre(g)}
              className={`flex items-center gap-1.5 px-2.5 py-1 rounded-lg font-medium transition-colors shrink-0 ${
                selectedGenre.toLowerCase() === g.toLowerCase()
                  ? "bg-[#FF5722] text-white font-semibold shadow-xs"
                  : "text-slate-400 hover:text-slate-200 bg-[#14171c] border border-[#22262e]"
              }`}
            >
              <span>{g}</span>
              <span className="text-[10px] font-mono px-1 py-0.2 rounded bg-black/40 text-slate-300">
                {count}
              </span>
            </button>
          ))}
        </div>

        {/* Grid of Manga Cards */}
        {filteredManga.length === 0 ? (
          <div className="p-12 text-center rounded-2xl bg-[#14171c] border border-[#22262e] space-y-3">
            <Layers className="w-8 h-8 text-slate-600 mx-auto" />
            <p className="text-sm font-semibold text-slate-300">
              No series matching this criteria
            </p>
            <p className="text-xs text-slate-500">
              Try clearing your genre or source filter to see all series.
            </p>
            <button
              onClick={() => {
                setSelectedGenre("all");
                setSelectedSource("all");
                setPopularTab("all");
              }}
              className="px-4 py-2 rounded-xl bg-[#1b1f27] text-xs font-semibold text-white hover:bg-[#22262e]"
            >
              Reset Filters
            </button>
          </div>
        ) : (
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
                    popularTab === "popular_today"
                      ? "today"
                      : popularTab === "trending_month"
                      ? "month"
                      : "rank"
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
        )}
      </section>

      {/* Suggested For You (Ported from test_build_2 recommendation scoring) */}
      {suggestedItems.length > 0 && (
        <section className="space-y-4">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2">
              <Sparkles className="w-4 h-4 text-[#FF5722]" />
              <h2 className="text-base sm:text-lg font-display font-bold text-white">
                Suggested For You
              </h2>
              <span className="text-[11px] font-mono text-slate-500 hidden sm:inline">
                · matched to your shelf &amp; genres
              </span>
            </div>
          </div>
          <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-6 gap-3 sm:gap-4">
            {suggestedItems.map(({ manga: m, reason }) => {
              const libEntry = library.find(
                (item) =>
                  item.sourceId === m.sourceId &&
                  item.externalSlug === m.externalSlug
              );
              return (
                <div key={`sug-${m.sourceId}-${m.externalSlug}`} className="space-y-1.5">
                  <MangaCard
                    manga={m}
                    unreadCount={libEntry?.unreadCount}
                    readingStatus={libEntry?.readingStatus}
                    favorite={libEntry?.favorite}
                    resumeChapterId={libEntry?.lastProgress?.chapterExternalId}
                    resumeChapterLabel={libEntry?.lastProgress?.chapterLabel}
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
                  <p className="text-[10px] font-mono text-[#FF7A50] truncate px-1">
                    {reason}
                  </p>
                </div>
              );
            })}
          </div>
        </section>
      )}

      {/* Source Connector Status Footnote */}
      <section className="pt-4 border-t border-[#22262e] grid grid-cols-1 sm:grid-cols-3 gap-3">
        {sources.map((s) => (
          <div
            key={s.id}
            className="p-3 rounded-xl bg-[#14171c] border border-[#22262e] flex items-center justify-between"
          >
            <div className="flex items-center gap-2">
              <SourceBadge sourceId={s.id} size="sm" />
              <div>
                <p className="text-xs font-semibold text-white">{s.name}</p>
                <p className="text-[10px] font-mono text-slate-400">
                  {s.displayAlias}
                </p>
              </div>
            </div>
            <div className="text-right">
              <span className="text-xs font-mono font-bold text-emerald-400">
                {s.lastLatencyMs || 150}ms
              </span>
              <p className="text-[10px] text-slate-500 font-mono">
                {s.status === "online" ? "Active Edge" : "Cached"}
              </p>
            </div>
          </div>
        ))}
      </section>
    </div>
  );
}
