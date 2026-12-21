import { useState, useMemo } from "react";
import {
  ArrowLeft,
  Play,
  Heart,
  Bookmark,
  CheckCircle2,
  Circle,
  ExternalLink,
  Star,
  Search,
  ArrowUpDown,
  BookOpen,
  CheckCheck,
  User,
  ChevronDown,
  Flame,
  Sparkles,
} from "lucide-react";
import { MangaCover } from "../components/MangaCover";
import { MangaCard } from "../components/MangaCard";
import { SourceBadge } from "../components/SourceBadge";
import {
  type SourceId,
  type ReadingStatus,
  READING_STATUSES,
  STATUS_LABELS,
} from "../lib/types";
import { komaStore } from "../lib/storage";
import { useToast } from "../components/ToastProvider";

interface MangaDetailViewProps {
  sourceId: SourceId;
  slug: string;
  onBack: () => void;
  onSelectManga?: (sourceId: SourceId, slug: string) => void;
  onReadChapter: (sourceId: SourceId, slug: string, chapterId: string) => void;
}

export function MangaDetailView({
  sourceId,
  slug,
  onBack,
  onSelectManga,
  onReadChapter,
}: MangaDetailViewProps) {
  const { toast } = useToast();
  const [chapterQuery, setChapterQuery] = useState("");
  const [sortAsc, setSortAsc] = useState(false);
  const [statusMenuOpen, setStatusMenuOpen] = useState(false);

  const manga = komaStore.getManga(sourceId, slug);
  const libraryEntry = komaStore.getLibraryEntry(sourceId, slug);
  const allCatalog = komaStore.getCatalog();

  // Recommendations with match percentage & shared genres
  const recommendations = useMemo(() => {
    if (!manga) return [];
    const currentGenres = new Set(manga.genres.map((g) => g.toLowerCase()));

    const scored = allCatalog
      .filter((m) => !(m.sourceId === sourceId && m.externalSlug === slug))
      .map((item) => {
        let score = 0;
        const shared: string[] = [];
        item.genres.forEach((g) => {
          if (currentGenres.has(g.toLowerCase())) {
            score += 3;
            shared.push(g);
          }
        });
        if (item.sourceId === sourceId) score += 1;
        if (item.format === manga.format) score += 2;
        if (item.isPopularToday || item.isPopularMonth) score += 1;

        // Base match percentage from 75% to 99%
        const maxScore = 15;
        const pct = Math.min(99, Math.max(76, Math.round(75 + (score / maxScore) * 24)));

        return { item, score, shared, matchPct: pct };
      })
      .sort((a, b) => b.score - a.score);

    return scored.slice(0, 6);
  }, [allCatalog, manga, sourceId, slug]);

  if (!manga) {
    return (
      <div className="p-8 text-center space-y-4 max-w-lg mx-auto">
        <p className="text-slate-400">Manga not found or loading...</p>
        <button
          onClick={onBack}
          className="px-4 py-2 rounded-xl bg-[#1b1f27] text-white text-xs font-semibold"
        >
          Return Back
        </button>
      </div>
    );
  }

  // Filter and sort chapters
  const filteredChapters = useMemo(() => {
    let list = [...manga.chapters];
    if (chapterQuery.trim()) {
      const q = chapterQuery.toLowerCase();
      list = list.filter(
        (c) =>
          c.chapterLabel.toLowerCase().includes(q) ||
          c.title.toLowerCase().includes(q) ||
          c.chapterNumber.toString().includes(q)
      );
    }

    list.sort((a, b) =>
      sortAsc
        ? a.chapterNumber - b.chapterNumber
        : b.chapterNumber - a.chapterNumber
    );
    return list;
  }, [manga.chapters, chapterQuery, sortAsc]);

  const readChaptersCount = manga.chapters.filter((c) => c.isRead).length;

  const handleStatusChange = (status: ReadingStatus) => {
    if (libraryEntry) {
      komaStore.updateLibraryStatus(sourceId, slug, status);
    } else {
      komaStore.addToLibrary(manga, status);
    }
    setStatusMenuOpen(false);
    toast({
      title: "Library Updated",
      description: `Set status to "${STATUS_LABELS[status]}" for ${manga.title}`,
      type: "success",
    });
  };

  const handleToggleFavorite = () => {
    if (libraryEntry) {
      komaStore.toggleFavorite(sourceId, slug);
    } else {
      komaStore.addToLibrary(manga, "reading");
      komaStore.toggleFavorite(sourceId, slug);
    }
    toast({
      title: "Favorites Updated",
      description: `Toggled favorite for ${manga.title}`,
      type: "success",
    });
  };

  const handleToggleChapterRead = (chapterId: string, currentRead: boolean) => {
    komaStore.markChapterRead(sourceId, slug, chapterId, !currentRead);
    toast({
      title: !currentRead ? "Marked as Read" : "Marked as Unread",
      description: `Updated chapter read state.`,
      type: "info",
    });
  };

  const handleMarkAllRead = (isRead: boolean) => {
    komaStore.markAllChaptersRead(sourceId, slug, isRead);
    toast({
      title: isRead ? "All Chapters Marked Read" : "All Chapters Marked Unread",
      description: `Updated all ${manga.chapters.length} chapters.`,
      type: "success",
    });
  };

  const resumeChapter =
    libraryEntry?.lastProgress?.chapterExternalId ||
    manga.chapters[0]?.externalId ||
    "chapter-1";

  const resumeLabel =
    libraryEntry?.lastProgress?.chapterLabel ||
    manga.chapters[0]?.chapterLabel ||
    "Ch. 1";

  return (
    <div className="min-h-full pb-16">
      {/* Top Panoramic Backdrop Header */}
      <div className="relative min-h-[260px] sm:min-h-[320px] bg-[#14171c] overflow-hidden flex items-end p-4 sm:p-8 border-b border-[#22262e]">
        {/* Blurred Cover Art Background */}
        <div className="absolute inset-0 z-0">
          <img
            src={manga.coverUrl}
            alt={manga.title}
            className="w-full h-full object-cover object-center filter blur-2xl scale-110 opacity-25"
          />
          <div className="absolute inset-0 bg-gradient-to-t from-[#0B0D10] via-[#0B0D10]/80 to-transparent" />
        </div>

        {/* Back Button */}
        <button
          onClick={onBack}
          className="absolute top-4 left-4 z-20 flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-black/60 hover:bg-black/90 backdrop-blur-md text-xs font-semibold text-slate-200 transition-colors border border-white/10"
        >
          <ArrowLeft className="w-4 h-4" />
          <span>Back</span>
        </button>

        {/* Series Banner Hero Info */}
        <div className="relative z-10 flex flex-col sm:flex-row items-start sm:items-end gap-5 max-w-7xl mx-auto w-full pt-10">
          {/* Cover */}
          <div className="w-28 sm:w-44 shrink-0 shadow-2xl rounded-xl overflow-hidden border border-[#22262e]">
            <MangaCover
              coverUrl={manga.coverUrl}
              fallbackCover={manga.fallbackCover}
              title={manga.title}
              aspectRatio="2/3"
            />
          </div>

          {/* Metadata */}
          <div className="flex-1 min-w-0 space-y-2">
            <div className="flex flex-wrap items-center gap-2">
              <SourceBadge sourceId={manga.sourceId} size="sm" showName />
              <span className="px-2 py-0.5 rounded bg-[#1b1f27] border border-[#22262e] text-[11px] font-mono text-slate-300">
                {manga.format}
              </span>
              <span className="px-2 py-0.5 rounded bg-[#1b1f27] border border-[#22262e] text-[11px] font-mono text-emerald-400">
                {manga.status}
              </span>
              {manga.year && (
                <span className="text-xs font-mono text-slate-400">
                  {manga.year}
                </span>
              )}
              {manga.viewsToday && (
                <span className="flex items-center gap-1 px-2 py-0.5 rounded bg-amber-500/15 border border-amber-500/30 text-[11px] font-mono text-amber-400 font-semibold">
                  <Flame className="w-3 h-3 fill-amber-400" />
                  <span>{(manga.viewsToday / 1000).toFixed(1)}k today</span>
                </span>
              )}
            </div>

            <h1 className="text-2xl sm:text-4xl font-display font-extrabold tracking-tight text-white leading-tight">
              {manga.title}
            </h1>

            {manga.altTitles && (
              <p className="text-xs font-mono text-slate-400 line-clamp-1">
                {manga.altTitles}
              </p>
            )}

            <div className="flex flex-wrap items-center gap-3 pt-1 text-xs text-slate-300">
              {manga.author && (
                <div className="flex items-center gap-1.5">
                  <User className="w-3.5 h-3.5 text-slate-500" />
                  <span>Author: {manga.author}</span>
                </div>
              )}
              {manga.artist && manga.artist !== manga.author && (
                <span>• Artist: {manga.artist}</span>
              )}
              <div className="flex items-center gap-1 text-amber-400 font-mono font-semibold">
                <Star className="w-3.5 h-3.5 fill-amber-400" />
                <span>{manga.rating.toFixed(2)}</span>
              </div>
            </div>

            {/* Action Bar */}
            <div className="flex flex-wrap items-center gap-3 pt-3">
              {/* Start/Resume Reading Button */}
              <button
                onClick={() => onReadChapter(sourceId, slug, resumeChapter)}
                className="flex items-center gap-2 px-5 py-2.5 rounded-xl bg-[#FF5722] hover:bg-[#FF6E40] text-white text-xs sm:text-sm font-semibold shadow-lg shadow-[#FF5722]/30 transition-transform hover:scale-105"
              >
                <Play className="w-4 h-4 fill-white" />
                <span>
                  {libraryEntry?.lastProgress
                    ? `Resume ${resumeLabel}`
                    : `Start Reading (${manga.chapters[0]?.chapterLabel || "Ch. 1"})`}
                </span>
              </button>

              {/* In Library Status Dropdown */}
              <div className="relative">
                <button
                  onClick={() => setStatusMenuOpen((prev) => !prev)}
                  className={`flex items-center gap-2 px-4 py-2.5 rounded-xl text-xs sm:text-sm font-semibold border transition-colors ${
                    libraryEntry
                      ? "bg-[#1b1f27] text-emerald-400 border-emerald-500/40 hover:bg-[#22262e]"
                      : "bg-[#14171c] text-slate-300 border-[#22262e] hover:bg-[#1b1f27]"
                  }`}
                >
                  <Bookmark className="w-4 h-4" />
                  <span>
                    {libraryEntry
                      ? STATUS_LABELS[libraryEntry.readingStatus]
                      : "Add to Library"}
                  </span>
                  <ChevronDown className="w-3.5 h-3.5" />
                </button>

                {statusMenuOpen && (
                  <div className="absolute left-0 mt-1 w-44 rounded-xl bg-[#14171c] border border-[#22262e] shadow-2xl py-1 z-30 animate-in fade-in duration-100">
                    {READING_STATUSES.map((st) => (
                      <button
                        key={st}
                        onClick={() => handleStatusChange(st)}
                        className={`flex items-center justify-between w-full px-3 py-2 text-xs text-left hover:bg-[#1b1f27] transition-colors ${
                          libraryEntry?.readingStatus === st
                            ? "text-[#FF5722] font-bold"
                            : "text-slate-300"
                        }`}
                      >
                        <span>{STATUS_LABELS[st]}</span>
                        {libraryEntry?.readingStatus === st && (
                          <CheckCircle2 className="w-3.5 h-3.5" />
                        )}
                      </button>
                    ))}
                    {libraryEntry && (
                      <div className="pt-1 border-t border-[#22262e]">
                        <button
                          onClick={() => {
                            komaStore.removeFromLibrary(sourceId, slug);
                            setStatusMenuOpen(false);
                            toast({
                              title: "Removed from Library",
                              description: `Removed ${manga.title}`,
                              type: "info",
                            });
                          }}
                          className="w-full px-3 py-1.5 text-xs text-left text-rose-400 hover:bg-rose-500/10 transition-colors"
                        >
                          Remove Series
                        </button>
                      </div>
                    )}
                  </div>
                )}
              </div>

              {/* Favorite Toggle Button */}
              <button
                onClick={handleToggleFavorite}
                className={`p-2.5 rounded-xl border transition-colors ${
                  libraryEntry?.favorite
                    ? "bg-rose-500/20 border-rose-500/40 text-rose-400"
                    : "bg-[#14171c] border-[#22262e] text-slate-400 hover:text-white"
                }`}
                title={libraryEntry?.favorite ? "In Favorites" : "Add to Favorites"}
              >
                <Heart
                  className={`w-4 h-4 ${
                    libraryEntry?.favorite ? "fill-rose-500" : ""
                  }`}
                />
              </button>

              {/* External source link */}
              {manga.sourceUrl && (
                <a
                  href={manga.sourceUrl}
                  target="_blank"
                  rel="noopener noreferrer"
                  className="p-2.5 rounded-xl bg-[#14171c] border border-[#22262e] text-slate-400 hover:text-white transition-colors"
                  title="Open on Source Website"
                >
                  <ExternalLink className="w-4 h-4" />
                </a>
              )}
            </div>
          </div>
        </div>
      </div>

      {/* Main Details Body */}
      <div className="p-4 sm:p-8 max-w-7xl mx-auto space-y-8">
        {/* Synopsis & Genres */}
        <div className="p-5 rounded-2xl bg-[#14171c] border border-[#22262e] space-y-3">
          <h2 className="text-sm font-mono uppercase tracking-wider text-slate-400 font-semibold">
            Synopsis
          </h2>
          <p className="text-xs sm:text-sm text-slate-300 leading-relaxed">
            {manga.description}
          </p>

          <div className="pt-2 flex flex-wrap items-center gap-1.5">
            {manga.genres.map((g) => (
              <span
                key={g}
                className="px-2.5 py-1 rounded-lg bg-[#1b1f27] border border-[#2a303c] text-xs font-medium text-slate-300"
              >
                {g}
              </span>
            ))}
          </div>
        </div>

        {/* SUGGESTIONS & SIMILAR TO THIS (DIRECTLY BELOW DESCRIPTION) */}
        {recommendations.length > 0 && (
          <div className="p-5 rounded-2xl bg-[#14171c] border border-[#22262e] space-y-4">
            <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-2">
              <div className="flex items-center gap-2">
                <Sparkles className="w-4 h-4 text-[#FF5722]" />
                <h2 className="text-sm font-display font-bold text-white tracking-tight uppercase">
                  Suggestions & Similar to this Series
                </h2>
                <span className="px-2 py-0.5 rounded bg-[#FF5722]/15 text-[#FF7A50] border border-[#FF5722]/30 text-[10px] font-mono font-bold">
                  {manga.genres.slice(0, 2).join(" • ")}
                </span>
              </div>
              <span className="text-xs font-mono text-slate-400">
                AI Match Score & Shared DNA
              </span>
            </div>

            {manga.similarReason && (
              <p className="text-xs text-slate-300 bg-[#101216] p-2.5 rounded-xl border border-[#22262e] leading-relaxed">
                <span className="text-[#FF5722] font-semibold font-mono">STORY MATCH: </span>
                {manga.similarReason}
              </p>
            )}

            <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-6 gap-3">
              {recommendations.map(({ item: rec, matchPct, shared }) => (
                <div
                  key={`inline-sim-${rec.sourceId}-${rec.externalSlug}`}
                  onClick={() => {
                    if (onSelectManga) onSelectManga(rec.sourceId, rec.externalSlug);
                  }}
                  className="group relative flex flex-col rounded-xl bg-[#101216] border border-[#22262e] p-2 hover:border-slate-500 hover:bg-[#181c22] transition-all cursor-pointer"
                >
                  <div className="relative mb-2">
                    <MangaCover
                      coverUrl={rec.coverUrl}
                      fallbackCover={rec.fallbackCover}
                      title={rec.title}
                    />
                    <div className="absolute top-1.5 left-1.5 z-10">
                      <SourceBadge sourceId={rec.sourceId} size="xs" />
                    </div>
                    <div className="absolute top-1.5 right-1.5 z-10 px-1.5 py-0.2 rounded bg-emerald-500 text-black text-[10px] font-mono font-bold shadow-md">
                      {matchPct}% Match
                    </div>
                  </div>

                  <h3 className="text-xs font-semibold text-slate-100 group-hover:text-[#FF5722] transition-colors line-clamp-1">
                    {rec.title}
                  </h3>
                  <p className="text-[10px] font-mono text-slate-400 truncate mt-0.5">
                    {shared.slice(0, 2).join(", ") || rec.genres.slice(0, 2).join(", ")}
                  </p>

                  <div className="mt-2 pt-2 border-t border-[#22262e] flex items-center justify-between text-[10px] font-mono">
                    <span className="text-amber-400">★ {rec.rating.toFixed(1)}</span>
                    <button
                      onClick={(e) => {
                        e.stopPropagation();
                        onReadChapter(
                          rec.sourceId,
                          rec.externalSlug,
                          rec.chapters[0]?.externalId || "chapter-1"
                        );
                      }}
                      className="flex items-center gap-1 text-[#FF5722] hover:text-[#FF7A50] font-semibold"
                    >
                      <Play className="w-2.5 h-2.5 fill-current" />
                      <span>Read</span>
                    </button>
                  </div>
                </div>
              ))}
            </div>
          </div>
        )}

        {/* Chapters Section */}
        <div className="space-y-4">
          <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4">
            <div>
              <div className="flex items-center gap-2">
                <BookOpen className="w-4 h-4 text-[#FF5722]" />
                <h2 className="text-base sm:text-lg font-display font-bold text-white">
                  Chapters ({manga.chapters.length})
                </h2>
              </div>
              <p className="text-xs font-mono text-slate-500 mt-0.5">
                {readChaptersCount} of {manga.chapters.length} chapters read
              </p>
            </div>

            {/* Chapter list actions */}
            <div className="flex flex-wrap items-center gap-2">
              {/* Search Chapters */}
              <div className="relative">
                <Search className="w-3.5 h-3.5 text-slate-500 absolute left-2.5 top-1/2 -translate-y-1/2" />
                <input
                  type="text"
                  value={chapterQuery}
                  onChange={(e) => setChapterQuery(e.target.value)}
                  placeholder="Filter chapter number or title..."
                  className="pl-8 pr-3 py-1.5 rounded-lg bg-[#14171c] border border-[#22262e] text-xs text-slate-200 placeholder:text-slate-500 outline-none focus:border-[#FF5722] w-44 sm:w-56"
                />
              </div>

              {/* Sort Asc/Desc */}
              <button
                onClick={() => setSortAsc((prev) => !prev)}
                className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[#14171c] hover:bg-[#1b1f27] border border-[#22262e] text-xs text-slate-300 transition-colors"
                title="Toggle chapter sorting"
              >
                <ArrowUpDown className="w-3.5 h-3.5 text-slate-400" />
                <span>{sortAsc ? "Oldest First" : "Newest First"}</span>
              </button>

              {/* Mark All Read / Unread */}
              <button
                onClick={() => handleMarkAllRead(readChaptersCount < manga.chapters.length)}
                className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[#14171c] hover:bg-[#1b1f27] border border-[#22262e] text-xs text-slate-300 transition-colors"
              >
                <CheckCheck className="w-3.5 h-3.5 text-slate-400" />
                <span>
                  {readChaptersCount < manga.chapters.length
                    ? "Mark All Read"
                    : "Mark All Unread"}
                </span>
              </button>
            </div>
          </div>

          {/* Chapters Table */}
          <div className="rounded-xl bg-[#14171c] border border-[#22262e] overflow-hidden divide-y divide-[#22262e]">
            {filteredChapters.length === 0 ? (
              <div className="p-8 text-center text-xs text-slate-500">
                No chapters matching "{chapterQuery}"
              </div>
            ) : (
              filteredChapters.map((ch) => {
                const isRead = !!ch.isRead;
                const hasProgress =
                  ch.pageIndex !== undefined &&
                  ch.pageIndex > 0 &&
                  !ch.completed;

                return (
                  <div
                    key={ch.externalId}
                    className={`flex items-center justify-between p-3.5 transition-colors hover:bg-[#181c22] ${
                      isRead ? "opacity-60" : "opacity-100"
                    }`}
                  >
                    <div className="flex items-center gap-3 min-w-0">
                      {/* Read toggle checkmark button */}
                      <button
                        onClick={() =>
                          handleToggleChapterRead(ch.externalId, isRead)
                        }
                        className="text-slate-500 hover:text-[#FF5722] transition-colors"
                        title={isRead ? "Mark as unread" : "Mark as read"}
                      >
                        {isRead ? (
                          <CheckCircle2 className="w-4 h-4 text-emerald-400" />
                        ) : (
                          <Circle className="w-4 h-4 text-slate-600" />
                        )}
                      </button>

                      <div className="min-w-0">
                        <div className="flex items-center gap-2">
                          <span
                            onClick={() =>
                              onReadChapter(sourceId, slug, ch.externalId)
                            }
                            className="text-xs sm:text-sm font-semibold text-slate-100 hover:text-[#FF5722] cursor-pointer transition-colors truncate"
                          >
                            {ch.chapterLabel}: {ch.title}
                          </span>
                          {hasProgress && (
                            <span className="px-1.5 py-0.2 rounded bg-amber-500/15 text-amber-400 border border-amber-500/30 text-[10px] font-mono">
                              p. {(ch.pageIndex || 0) + 1}/{ch.totalPages || 6}
                            </span>
                          )}
                        </div>

                        <div className="flex items-center gap-2 text-[11px] font-mono text-slate-500 mt-0.5">
                          <span>{ch.scanlator || "KomaDesk"}</span>
                          <span>•</span>
                          <span>{ch.publishedText}</span>
                        </div>
                      </div>
                    </div>

                    <button
                      onClick={() =>
                        onReadChapter(sourceId, slug, ch.externalId)
                      }
                      className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[#1b1f27] hover:bg-[#FF5722] hover:text-white text-slate-300 text-xs font-semibold border border-[#2a303c] hover:border-[#FF5722] transition-all shrink-0 ml-2"
                    >
                      <Play className="w-3 h-3 fill-current" />
                      <span>Read</span>
                    </button>
                  </div>
                );
              })
            )}
          </div>
        </div>

        {/* YOU MIGHT ALSO LIKE / SIMILAR RECOMMENDATIONS SHELF */}
        {recommendations.length > 0 && (
          <div className="space-y-4 pt-4 border-t border-[#22262e]">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2">
                <Sparkles className="w-4 h-4 text-[#FF5722]" />
                <h2 className="text-base sm:text-lg font-display font-bold text-white">
                  You Might Also Like
                </h2>
              </div>
              <span className="text-xs font-mono text-slate-500">
                Recommended based on shared genres & formats
              </span>
            </div>

            <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-6 gap-3 sm:gap-4">
              {recommendations.map(({ item: rec }) => (
                <MangaCard
                  key={`rec-${rec.sourceId}-${rec.externalSlug}`}
                  manga={rec}
                  onSelect={(src, sl) => {
                    if (onSelectManga) {
                      onSelectManga(src, sl);
                    } else {
                      window.location.hash = `#/manga/${src}/${sl}`;
                      window.scrollTo({ top: 0, behavior: "smooth" });
                    }
                  }}
                  onQuickRead={(src, sl, chId) =>
                    onReadChapter(src, sl, chId || "chapter-1")
                  }
                  onToggleFavorite={(src, sl) => {
                    komaStore.addToLibrary(rec, "reading");
                    komaStore.toggleFavorite(src, sl);
                    toast({
                      title: "Added to Favorites",
                      description: `Saved "${rec.title}" to favorites.`,
                      type: "success",
                    });
                  }}
                />
              ))}
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
