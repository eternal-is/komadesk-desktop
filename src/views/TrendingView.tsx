import { useState, useMemo, useEffect } from "react";
import {
  Flame,
  TrendingUp,
  Calendar,
  Crown,
  Play,
  Star,
  Bookmark,
  BarChart3,
  Award,
} from "lucide-react";
import { MangaCover } from "../components/MangaCover";
import { SourceBadge } from "../components/SourceBadge";
import { type SourceId, type NormalizedMangaDetail } from "../lib/types";
import { computeFeaturedRankings, type FeaturedTimeframe } from "../lib/featured";
import { komaStore } from "../lib/storage";
import { useToast } from "../components/ToastProvider";

interface TrendingViewProps {
  onSelectManga: (sourceId: SourceId, slug: string) => void;
  onReadChapter: (sourceId: SourceId, slug: string, chapterId: string) => void;
}

type Timeframe = "today" | "month" | "year" | "all_time";

export function TrendingView({ onSelectManga, onReadChapter }: TrendingViewProps) {
  const { toast } = useToast();
  const [timeframe, setTimeframe] = useState<Timeframe>("today");
  const [selectedSource, setSelectedSource] = useState<SourceId | "all">("all");
  const [selectedFormat, setSelectedFormat] = useState<string>("all");

  const [catalog, setCatalog] = useState(komaStore.getCatalog());
  const [library, setLibrary] = useState(komaStore.getLibrary());

  useEffect(() => {
    return komaStore.subscribe(() => {
      setCatalog([...komaStore.getCatalog()]);
      setLibrary([...komaStore.getLibrary()]);
    });
  }, []);

  // Format numbers helper
  const formatReads = (num?: number) => {
    if (!num) return "0";
    if (num >= 1000000) return `${(num / 1000000).toFixed(2)}M`;
    if (num >= 1000) return `${(num / 1000).toFixed(1)}k`;
    return num.toLocaleString();
  };

  // Filter & Rank Manga based on selected timeframe using test_build_2 featured scoring
  const rankedEntries = useMemo(() => {
    const filtered = catalog.filter((m) => {
      if (selectedSource !== "all" && m.sourceId !== selectedSource) return false;
      if (selectedFormat !== "all" && m.format.toLowerCase() !== selectedFormat.toLowerCase())
        return false;
      return true;
    });
    return computeFeaturedRankings(filtered, timeframe as FeaturedTimeframe);
  }, [catalog, timeframe, selectedSource, selectedFormat]);

  const rankedManga = useMemo(() => rankedEntries.map((e) => e.manga), [rankedEntries]);
  const rankedByKey = useMemo(() => {
    const map = new Map<string, (typeof rankedEntries)[number]>();
    for (const e of rankedEntries) {
      map.set(`${e.manga.sourceId}:${e.manga.externalSlug}`, e);
    }
    return map;
  }, [rankedEntries]);

  // Top 3 for Podium
  const topThree = useMemo(() => rankedManga.slice(0, 3), [rankedManga]);

  const getTimeframeMetric = (m: NormalizedMangaDetail) => {
    const entry = rankedByKey.get(`${m.sourceId}:${m.externalSlug}`);
    const scoreBadge = entry ? `${entry.scorePct}% score` : `★ ${m.rating.toFixed(1)}`;
    switch (timeframe) {
      case "today":
        return {
          label: "Reads Today",
          value: m.viewsToday ? formatReads(m.viewsToday) : entry?.ageLabel || "Live",
          trend: entry?.reason || `+${m.growthPercentToday || 12}%`,
        };
      case "month":
        return {
          label: "Monthly Reads",
          value: m.viewsMonth ? formatReads(m.viewsMonth) : scoreBadge,
          trend: entry?.reason || scoreBadge,
        };
      case "year":
        return {
          label: `${new Date().getFullYear()} Score`,
          value: m.viewsYear ? formatReads(m.viewsYear) : scoreBadge,
          trend: entry?.reason || scoreBadge,
        };
      case "all_time":
        return {
          label: "All Time Reads",
          value: m.viewsAllTime ? formatReads(m.viewsAllTime) : scoreBadge,
          trend: entry?.reason || scoreBadge,
        };
    }
  };

  return (
    <div className="p-4 sm:p-6 lg:p-8 space-y-8 max-w-7xl mx-auto">
      {/* Header */}
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4">
        <div>
          <div className="flex items-center gap-2.5">
            <div className="p-2 rounded-xl bg-[#FF5722]/15 text-[#FF5722]">
              <Flame className="w-5 h-5 fill-[#FF5722]" />
            </div>
            <div>
              <h1 className="text-xl sm:text-2xl font-display font-extrabold tracking-tight text-white">
                Trending & Popularity Charts
              </h1>
              <p className="text-xs sm:text-sm text-slate-400 mt-0.5">
                Aggregated reader volume across MangaHub, MangaGeko, and MangaKatana
              </p>
            </div>
          </div>
        </div>

        {/* Four Timeframe Tabs */}
        <div className="flex items-center gap-1.5 p-1 rounded-2xl bg-[#14171c] border border-[#22262e] overflow-x-auto no-scrollbar shadow-inner">
          <button
            onClick={() => setTimeframe("today")}
            className={`flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-semibold transition-all shrink-0 ${
              timeframe === "today"
                ? "bg-[#FF5722] text-white shadow-md shadow-[#FF5722]/20"
                : "text-slate-400 hover:text-white"
            }`}
          >
            <Flame className="w-3.5 h-3.5" />
            <span>Trending Today</span>
          </button>

          <button
            onClick={() => setTimeframe("month")}
            className={`flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-semibold transition-all shrink-0 ${
              timeframe === "month"
                ? "bg-emerald-500 text-black font-bold shadow-md shadow-emerald-500/20"
                : "text-slate-400 hover:text-white"
            }`}
          >
            <TrendingUp className="w-3.5 h-3.5" />
            <span>This Month</span>
          </button>

          <button
            onClick={() => setTimeframe("year")}
            className={`flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-semibold transition-all shrink-0 ${
              timeframe === "year"
                ? "bg-sky-500 text-white font-bold shadow-md shadow-sky-500/20"
                : "text-slate-400 hover:text-white"
            }`}
          >
            <Calendar className="w-3.5 h-3.5" />
            <span>This Year</span>
          </button>

          <button
            onClick={() => setTimeframe("all_time")}
            className={`flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-semibold transition-all shrink-0 ${
              timeframe === "all_time"
                ? "bg-amber-500 text-black font-bold shadow-md shadow-amber-500/20"
                : "text-slate-400 hover:text-white"
            }`}
          >
            <Crown className="w-3.5 h-3.5" />
            <span>All Time Legends</span>
          </button>
        </div>
      </div>

      {/* Filter Options (Sources & Formats) */}
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3 p-3 rounded-2xl bg-[#14171c] border border-[#22262e]">
        {/* Source Pills */}
        <div className="flex items-center gap-1.5 overflow-x-auto no-scrollbar text-xs">
          <span className="text-slate-500 font-mono text-[11px] mr-1 shrink-0">
            Source:
          </span>
          <button
            onClick={() => setSelectedSource("all")}
            className={`px-2.5 py-1 rounded-lg font-medium transition-colors shrink-0 ${
              selectedSource === "all"
                ? "bg-[#1b1f27] text-white border border-[#2a303c]"
                : "text-slate-400 hover:text-white"
            }`}
          >
            All Sources
          </button>
          <button
            onClick={() => setSelectedSource("mangahub")}
            className={`px-2.5 py-1 rounded-lg font-medium transition-colors shrink-0 ${
              selectedSource === "mangahub"
                ? "bg-[#FF5722] text-white font-semibold"
                : "text-slate-400 hover:text-white"
            }`}
          >
            MangaHub
          </button>
          <button
            onClick={() => setSelectedSource("mangageko")}
            className={`px-2.5 py-1 rounded-lg font-medium transition-colors shrink-0 ${
              selectedSource === "mangageko"
                ? "bg-emerald-500 text-white font-semibold"
                : "text-slate-400 hover:text-white"
            }`}
          >
            MangaGeko
          </button>
          <button
            onClick={() => setSelectedSource("mangakatana")}
            className={`px-2.5 py-1 rounded-lg font-medium transition-colors shrink-0 ${
              selectedSource === "mangakatana"
                ? "bg-sky-500 text-white font-semibold"
                : "text-slate-400 hover:text-white"
            }`}
          >
            MangaKatana
          </button>
        </div>

        {/* Format Selector */}
        <div className="flex items-center gap-1.5 text-xs">
          <span className="text-slate-500 font-mono text-[11px] mr-1 shrink-0">
            Format:
          </span>
          {["all", "manga", "manhwa", "manhua"].map((fmt) => (
            <button
              key={fmt}
              onClick={() => setSelectedFormat(fmt)}
              className={`px-2 py-0.5 rounded capitalize text-[11px] font-mono transition-colors ${
                selectedFormat === fmt
                  ? "bg-[#1b1f27] text-white border border-[#2a303c] font-semibold"
                  : "text-slate-500 hover:text-slate-300"
              }`}
            >
              {fmt}
            </button>
          ))}
        </div>
      </div>

      {/* PODIUM OF CHAMPIONS (TOP 3 SPOTLIGHT) */}
      {topThree.length >= 3 && (
        <section className="space-y-3">
          <div className="flex items-center gap-2">
            <Award className="w-4 h-4 text-amber-400" />
            <h2 className="text-base sm:text-lg font-display font-bold tracking-tight text-white">
              {timeframe === "today"
                ? "Today's Top 3 Leaders"
                : timeframe === "month"
                ? "Top 3 of the Month"
                : timeframe === "year"
                ? "Top 3 of the Year"
                : "All Time Top 3 Legends"}
            </h2>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
            {/* Rank #1 Gold (Center or Left depending on viewport) */}
            {topThree[0] && (
              <div
                onClick={() =>
                  onSelectManga(topThree[0].sourceId, topThree[0].externalSlug)
                }
                className="relative overflow-hidden rounded-2xl bg-gradient-to-b from-[#221a14] via-[#14171c] to-[#101216] border-2 border-amber-500/40 p-5 flex flex-col justify-between shadow-2xl shadow-amber-500/10 cursor-pointer group hover:border-amber-400 transition-all md:order-2"
              >
                <div className="absolute -top-10 -right-10 w-32 h-32 rounded-full bg-amber-500/10 blur-xl pointer-events-none" />

                <div className="flex items-start justify-between gap-3">
                  <div className="flex items-center gap-2">
                    <span className="flex items-center justify-center w-8 h-8 rounded-xl bg-amber-500 text-black font-display font-black text-base shadow-lg shadow-amber-500/30">
                      1
                    </span>
                    <Crown className="w-5 h-5 text-amber-400 fill-amber-400" />
                    <span className="text-xs font-mono uppercase tracking-wider text-amber-400 font-bold">
                      Gold Champion
                    </span>
                  </div>
                  <SourceBadge sourceId={topThree[0].sourceId} size="xs" />
                </div>

                <div className="flex items-center gap-4 my-4">
                  <div className="w-20 sm:w-24 shrink-0 shadow-xl rounded-lg overflow-hidden border border-[#22262e]">
                    <MangaCover
                      coverUrl={topThree[0].coverUrl}
                      fallbackCover={topThree[0].fallbackCover}
                      title={topThree[0].title}
                    />
                  </div>

                  <div className="flex-1 min-w-0">
                    <h3 className="text-base sm:text-lg font-bold text-white group-hover:text-amber-400 transition-colors line-clamp-2">
                      {topThree[0].title}
                    </h3>
                    <p className="text-xs text-slate-400 mt-1 line-clamp-1">
                      {topThree[0].author} • {topThree[0].format}
                    </p>
                    <div className="flex items-center gap-2 mt-2 text-xs font-mono">
                      <span className="text-amber-400 font-bold text-sm">
                        {getTimeframeMetric(topThree[0]).value}
                      </span>
                      <span className="text-emerald-400 text-[10px] px-1.5 py-0.2 rounded bg-emerald-500/15">
                        {getTimeframeMetric(topThree[0]).trend}
                      </span>
                    </div>
                  </div>
                </div>

                <div className="flex items-center justify-between pt-3 border-t border-[#22262e]">
                  <div className="flex items-center gap-1 text-amber-400 font-mono text-xs font-semibold">
                    <Star className="w-3.5 h-3.5 fill-amber-400" />
                    <span>{topThree[0].rating.toFixed(2)}</span>
                  </div>

                  <button
                    onClick={(e) => {
                      e.stopPropagation();
                      onReadChapter(
                        topThree[0].sourceId,
                        topThree[0].externalSlug,
                        topThree[0].chapters[0]?.externalId || "chapter-1"
                      );
                    }}
                    className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-amber-500 hover:bg-amber-400 text-black text-xs font-bold transition-transform hover:scale-105"
                  >
                    <Play className="w-3.5 h-3.5 fill-black" />
                    <span>Read #1</span>
                  </button>
                </div>
              </div>
            )}

            {/* Rank #2 Silver */}
            {topThree[1] && (
              <div
                onClick={() =>
                  onSelectManga(topThree[1].sourceId, topThree[1].externalSlug)
                }
                className="relative overflow-hidden rounded-2xl bg-gradient-to-b from-[#181c22] via-[#14171c] to-[#101216] border border-slate-400/30 p-5 flex flex-col justify-between shadow-xl cursor-pointer group hover:border-slate-300 transition-all md:order-1"
              >
                <div className="flex items-start justify-between gap-3">
                  <div className="flex items-center gap-2">
                    <span className="flex items-center justify-center w-7 h-7 rounded-lg bg-slate-300 text-black font-display font-black text-sm">
                      2
                    </span>
                    <span className="text-xs font-mono uppercase tracking-wider text-slate-300 font-bold">
                      Silver
                    </span>
                  </div>
                  <SourceBadge sourceId={topThree[1].sourceId} size="xs" />
                </div>

                <div className="flex items-center gap-4 my-4">
                  <div className="w-18 sm:w-20 shrink-0 shadow-lg rounded-lg overflow-hidden border border-[#22262e]">
                    <MangaCover
                      coverUrl={topThree[1].coverUrl}
                      fallbackCover={topThree[1].fallbackCover}
                      title={topThree[1].title}
                    />
                  </div>

                  <div className="flex-1 min-w-0">
                    <h3 className="text-sm sm:text-base font-bold text-white group-hover:text-slate-200 transition-colors line-clamp-2">
                      {topThree[1].title}
                    </h3>
                    <p className="text-xs text-slate-400 mt-1 line-clamp-1">
                      {topThree[1].author} • {topThree[1].format}
                    </p>
                    <div className="flex items-center gap-2 mt-2 text-xs font-mono">
                      <span className="text-slate-200 font-bold text-sm">
                        {getTimeframeMetric(topThree[1]).value}
                      </span>
                      <span className="text-emerald-400 text-[10px] px-1.5 py-0.2 rounded bg-emerald-500/15">
                        {getTimeframeMetric(topThree[1]).trend}
                      </span>
                    </div>
                  </div>
                </div>

                <div className="flex items-center justify-between pt-3 border-t border-[#22262e]">
                  <div className="flex items-center gap-1 text-amber-400 font-mono text-xs font-semibold">
                    <Star className="w-3.5 h-3.5 fill-amber-400" />
                    <span>{topThree[1].rating.toFixed(2)}</span>
                  </div>

                  <button
                    onClick={(e) => {
                      e.stopPropagation();
                      onReadChapter(
                        topThree[1].sourceId,
                        topThree[1].externalSlug,
                        topThree[1].chapters[0]?.externalId || "chapter-1"
                      );
                    }}
                    className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[#1b1f27] hover:bg-[#22262e] text-white text-xs font-semibold border border-[#2a303c]"
                  >
                    <Play className="w-3.5 h-3.5 fill-white" />
                    <span>Read</span>
                  </button>
                </div>
              </div>
            )}

            {/* Rank #3 Bronze */}
            {topThree[2] && (
              <div
                onClick={() =>
                  onSelectManga(topThree[2].sourceId, topThree[2].externalSlug)
                }
                className="relative overflow-hidden rounded-2xl bg-gradient-to-b from-[#1c1815] via-[#14171c] to-[#101216] border border-amber-700/30 p-5 flex flex-col justify-between shadow-xl cursor-pointer group hover:border-amber-600 transition-all md:order-3"
              >
                <div className="flex items-start justify-between gap-3">
                  <div className="flex items-center gap-2">
                    <span className="flex items-center justify-center w-7 h-7 rounded-lg bg-amber-700 text-white font-display font-black text-sm">
                      3
                    </span>
                    <span className="text-xs font-mono uppercase tracking-wider text-amber-600 font-bold">
                      Bronze
                    </span>
                  </div>
                  <SourceBadge sourceId={topThree[2].sourceId} size="xs" />
                </div>

                <div className="flex items-center gap-4 my-4">
                  <div className="w-18 sm:w-20 shrink-0 shadow-lg rounded-lg overflow-hidden border border-[#22262e]">
                    <MangaCover
                      coverUrl={topThree[2].coverUrl}
                      fallbackCover={topThree[2].fallbackCover}
                      title={topThree[2].title}
                    />
                  </div>

                  <div className="flex-1 min-w-0">
                    <h3 className="text-sm sm:text-base font-bold text-white group-hover:text-amber-500 transition-colors line-clamp-2">
                      {topThree[2].title}
                    </h3>
                    <p className="text-xs text-slate-400 mt-1 line-clamp-1">
                      {topThree[2].author} • {topThree[2].format}
                    </p>
                    <div className="flex items-center gap-2 mt-2 text-xs font-mono">
                      <span className="text-amber-600 font-bold text-sm">
                        {getTimeframeMetric(topThree[2]).value}
                      </span>
                      <span className="text-emerald-400 text-[10px] px-1.5 py-0.2 rounded bg-emerald-500/15">
                        {getTimeframeMetric(topThree[2]).trend}
                      </span>
                    </div>
                  </div>
                </div>

                <div className="flex items-center justify-between pt-3 border-t border-[#22262e]">
                  <div className="flex items-center gap-1 text-amber-400 font-mono text-xs font-semibold">
                    <Star className="w-3.5 h-3.5 fill-amber-400" />
                    <span>{topThree[2].rating.toFixed(2)}</span>
                  </div>

                  <button
                    onClick={(e) => {
                      e.stopPropagation();
                      onReadChapter(
                        topThree[2].sourceId,
                        topThree[2].externalSlug,
                        topThree[2].chapters[0]?.externalId || "chapter-1"
                      );
                    }}
                    className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[#1b1f27] hover:bg-[#22262e] text-white text-xs font-semibold border border-[#2a303c]"
                  >
                    <Play className="w-3.5 h-3.5 fill-white" />
                    <span>Read</span>
                  </button>
                </div>
              </div>
            )}
          </div>
        </section>
      )}

      {/* FULL RANKED LEADERBOARD TABLE */}
      <section className="space-y-3">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2">
            <BarChart3 className="w-4 h-4 text-[#FF5722]" />
            <h2 className="text-base sm:text-lg font-display font-bold tracking-tight text-white">
              Complete Ranked Leaderboard ({rankedManga.length} series)
            </h2>
          </div>
          <span className="text-xs font-mono text-slate-500">
            Sorted by {timeframe.replace("_", " ").toUpperCase()}
          </span>
        </div>

        <div className="rounded-2xl bg-[#14171c] border border-[#22262e] overflow-hidden divide-y divide-[#22262e]">
          {rankedManga.map((m, idx) => {
            const rank = idx + 1;
            const metric = getTimeframeMetric(m);
            const inLibrary = library.some(
              (item) =>
                item.sourceId === m.sourceId && item.externalSlug === m.externalSlug
            );

            return (
              <div
                key={`${m.sourceId}-${m.externalSlug}`}
                onClick={() => onSelectManga(m.sourceId, m.externalSlug)}
                className="flex items-center gap-3 sm:gap-4 p-3.5 hover:bg-[#181c22] transition-colors cursor-pointer group"
              >
                {/* Rank Number */}
                <div className="w-8 sm:w-10 text-center shrink-0">
                  <span
                    className={`font-display font-black text-sm sm:text-base ${
                      rank === 1
                        ? "text-amber-400"
                        : rank === 2
                        ? "text-slate-300"
                        : rank === 3
                        ? "text-amber-600"
                        : "text-slate-500"
                    }`}
                  >
                    #{rank}
                  </span>
                </div>

                {/* Cover art */}
                <img
                  src={m.coverUrl}
                  alt={m.title}
                  className="w-11 h-15 rounded-md object-cover border border-[#22262e] shrink-0"
                />

                {/* Main Info */}
                <div className="flex-1 min-w-0">
                  <div className="flex items-center gap-2">
                    <span className="text-xs sm:text-sm font-semibold text-white group-hover:text-[#FF5722] transition-colors truncate">
                      {m.title}
                    </span>
                    <SourceBadge sourceId={m.sourceId} size="xs" />
                    <span className="hidden sm:inline-block px-1.5 py-0.2 rounded bg-[#1b1f27] text-[10px] font-mono text-slate-400">
                      {m.format}
                    </span>
                  </div>

                  <p className="text-xs text-slate-400 mt-0.5 truncate">
                    {m.author} • {m.genres.slice(0, 3).join(", ")}
                  </p>

                  <div className="flex items-center gap-2 mt-1 text-[11px] font-mono text-slate-500 sm:hidden">
                    <span className="text-[#FF5722] font-semibold">{metric.value}</span>
                    <span>•</span>
                    <span className="text-amber-400">★ {m.rating.toFixed(1)}</span>
                  </div>
                </div>

                {/* Readership Metric */}
                <div className="hidden sm:flex flex-col items-end text-right shrink-0 min-w-[120px]">
                  <span className="text-sm font-mono font-bold text-white">
                    {metric.value}
                  </span>
                  <span className="text-[11px] font-mono text-slate-400">
                    {metric.label}
                  </span>
                </div>

                {/* Growth / Trend Tag */}
                <div className="hidden md:flex flex-col items-end text-right shrink-0 min-w-[80px]">
                  <span className="text-xs font-mono font-semibold text-emerald-400">
                    {metric.trend}
                  </span>
                  <span className="text-[10px] font-mono text-slate-500">
                    Velocity
                  </span>
                </div>

                {/* Rating */}
                <div className="hidden lg:flex items-center gap-1 text-amber-400 font-mono text-xs font-semibold shrink-0">
                  <Star className="w-3.5 h-3.5 fill-amber-400" />
                  <span>{m.rating.toFixed(2)}</span>
                </div>

                {/* Actions */}
                <div className="flex items-center gap-1.5 shrink-0 ml-2">
                  <button
                    onClick={(e) => {
                      e.stopPropagation();
                      if (inLibrary) {
                        komaStore.removeFromLibrary(m.sourceId, m.externalSlug);
                        toast({
                          title: "Removed from Library",
                          description: `Removed "${m.title}"`,
                          type: "info",
                        });
                      } else {
                        komaStore.addToLibrary(m, "reading");
                        toast({
                          title: "Added to Library",
                          description: `Added "${m.title}" to reading list.`,
                          type: "success",
                        });
                      }
                    }}
                    className={`p-1.5 rounded-lg border transition-colors ${
                      inLibrary
                        ? "bg-[#FF5722]/15 border-[#FF5722]/30 text-[#FF5722]"
                        : "bg-[#1b1f27] border-[#2a303c] text-slate-400 hover:text-white"
                    }`}
                    title={inLibrary ? "In Library" : "Add to Library"}
                  >
                    <Bookmark className="w-3.5 h-3.5" />
                  </button>

                  <button
                    onClick={(e) => {
                      e.stopPropagation();
                      onReadChapter(
                        m.sourceId,
                        m.externalSlug,
                        m.chapters[0]?.externalId || "chapter-1"
                      );
                    }}
                    className="flex items-center gap-1 px-3 py-1.5 rounded-lg bg-[#FF5722] hover:bg-[#FF6E40] text-white text-xs font-semibold shadow-md transition-colors"
                  >
                    <Play className="w-3 h-3 fill-white" />
                    <span className="hidden sm:inline">Read</span>
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      </section>
    </div>
  );
}
