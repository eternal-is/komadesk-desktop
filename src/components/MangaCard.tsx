import { Star, Play, Heart, Flame, TrendingUp } from "lucide-react";
import { MangaCover } from "./MangaCover";
import { SourceBadge } from "./SourceBadge";
import {
  type NormalizedMangaSummary,
  type SourceId,
  type ReadingStatus,
  STATUS_LABELS,
} from "../lib/types";

interface MangaCardProps {
  manga: NormalizedMangaSummary;
  unreadCount?: number;
  readingStatus?: ReadingStatus | null;
  favorite?: boolean;
  resumeChapterId?: string;
  resumeChapterLabel?: string;
  badgeType?: "today" | "month" | "rank" | "none";
  onSelect: (sourceId: SourceId, slug: string) => void;
  onQuickRead?: (sourceId: SourceId, slug: string, chapterId?: string) => void;
  onToggleFavorite?: (sourceId: SourceId, slug: string) => void;
  onGenreClick?: (genre: string) => void;
}

export function MangaCard({
  manga,
  unreadCount = 0,
  readingStatus,
  favorite = false,
  resumeChapterId,
  resumeChapterLabel,
  badgeType = "none",
  onSelect,
  onQuickRead,
  onToggleFavorite,
  onGenreClick,
}: MangaCardProps) {
  const formatViews = (num?: number) => {
    if (!num) return null;
    if (num >= 1000000) return `${(num / 1000000).toFixed(1)}M`;
    if (num >= 1000) return `${(num / 1000).toFixed(1)}k`;
    return num.toString();
  };

  return (
    <div
      onClick={() => onSelect(manga.sourceId, manga.externalSlug)}
      className="group relative flex flex-col rounded-xl bg-[#14171c] border border-[#22262e] p-2.5 transition-all duration-200 hover:border-[#384252] hover:bg-[#181c22] hover:shadow-xl hover:shadow-black/50 cursor-pointer"
    >
      {/* Cover container */}
      <div className="relative mb-2.5">
        <MangaCover
          coverUrl={manga.coverUrl}
          fallbackCover={manga.fallbackCover}
          title={manga.title}
        />

        {/* Source Badge on Top-Left */}
        <div className="absolute top-2 left-2 z-10">
          <SourceBadge sourceId={manga.sourceId} size="xs" />
        </div>

        {/* Popularity / Rank Badge on Top-Right */}
        {badgeType === "rank" && manga.popularityRank && (
          <div className="absolute top-2 right-2 z-10 flex items-center gap-1 px-2 py-0.5 rounded-md bg-[#FF5722] text-white text-[10px] font-mono font-bold shadow-md">
            <Flame className="w-3 h-3 fill-white" />
            <span>#{manga.popularityRank}</span>
          </div>
        )}

        {badgeType === "today" && manga.viewsToday && (
          <div className="absolute top-2 right-2 z-10 flex items-center gap-1 px-2 py-0.5 rounded-md bg-amber-500/90 backdrop-blur-xs text-black text-[10px] font-mono font-bold shadow-md">
            <Flame className="w-3 h-3 fill-black" />
            <span>{formatViews(manga.viewsToday)} today</span>
          </div>
        )}

        {badgeType === "month" && manga.viewsMonth && (
          <div className="absolute top-2 right-2 z-10 flex items-center gap-1 px-2 py-0.5 rounded-md bg-emerald-500/90 backdrop-blur-xs text-black text-[10px] font-mono font-bold shadow-md">
            <TrendingUp className="w-3 h-3" />
            <span>{formatViews(manga.viewsMonth)} /mo</span>
          </div>
        )}

        {/* Unread badge on Top-Right if not showing rank */}
        {badgeType === "none" && unreadCount > 0 && (
          <div className="absolute top-2 right-2 z-10 px-1.5 py-0.5 rounded bg-[#FF5722] text-white text-[10px] font-mono font-bold shadow-md">
            {unreadCount} new
          </div>
        )}

        {/* Format badge on Bottom-Left */}
        <div className="absolute bottom-2 left-2 z-10 px-1.5 py-0.5 rounded bg-black/75 backdrop-blur-xs text-[10px] font-mono font-semibold text-slate-300">
          {manga.format}
        </div>

        {/* Quick Read Overlay on Hover */}
        <div className="absolute inset-0 z-20 flex items-center justify-center opacity-0 group-hover:opacity-100 transition-opacity bg-black/40 rounded-lg backdrop-blur-[2px]">
          <button
            onClick={(e) => {
              e.stopPropagation();
              if (onQuickRead) {
                onQuickRead(
                  manga.sourceId,
                  manga.externalSlug,
                  resumeChapterId || "chapter-1"
                );
              } else {
                onSelect(manga.sourceId, manga.externalSlug);
              }
            }}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[#FF5722] text-white text-xs font-semibold shadow-lg shadow-[#FF5722]/30 hover:bg-[#FF6E40] transition-transform hover:scale-105"
          >
            <Play className="w-3.5 h-3.5 fill-white" />
            <span>{resumeChapterLabel ? `Resume ${resumeChapterLabel}` : "Read"}</span>
          </button>
        </div>

        {/* Favorite Heart Button */}
        {onToggleFavorite && (
          <button
            onClick={(e) => {
              e.stopPropagation();
              onToggleFavorite(manga.sourceId, manga.externalSlug);
            }}
            className={`absolute bottom-2 right-2 z-20 p-1.5 rounded-lg bg-black/60 backdrop-blur-xs transition-colors ${
              favorite
                ? "text-rose-500 hover:text-rose-400"
                : "text-slate-400 hover:text-white"
            }`}
            title={favorite ? "In Favorites" : "Add to Favorites"}
          >
            <Heart className={`w-3.5 h-3.5 ${favorite ? "fill-rose-500" : ""}`} />
          </button>
        )}
      </div>

      {/* Info */}
      <div className="flex flex-col flex-1 justify-between min-w-0">
        <div>
          <h3 className="text-xs sm:text-sm font-semibold tracking-tight text-slate-100 line-clamp-1 group-hover:text-[#FF5722] transition-colors">
            {manga.title}
          </h3>
          <p className="text-[11px] text-slate-500 line-clamp-1 mt-0.5">
            {manga.author || manga.genres?.slice(0, 2).join(", ") || "Manga"}
          </p>
        </div>

        {/* Genres Preview Chips */}
        {manga.genres && manga.genres.length > 0 && (
          <div className="flex items-center gap-1 mt-1.5 overflow-hidden">
            {manga.genres.slice(0, 2).map((g) => (
              <span
                key={g}
                onClick={(e) => {
                  if (onGenreClick) {
                    e.stopPropagation();
                    onGenreClick(g);
                  }
                }}
                className={`text-[9px] font-mono px-1 py-0.2 rounded bg-[#1b1f27] text-slate-400 truncate hover:text-[#FF5722] hover:bg-[#22262e] transition-colors ${
                  onGenreClick ? "cursor-pointer" : ""
                }`}
                title={`Filter by ${g}`}
              >
                {g}
              </span>
            ))}
          </div>
        )}

        <div className="flex items-center justify-between mt-2 pt-2 border-t border-[#22262e] text-[11px]">
          <span className="text-slate-400 font-mono text-[10px] sm:text-[11px]">
            {manga.latestChapterText}
          </span>
          <div className="flex items-center gap-1 text-amber-400 font-mono font-medium">
            <Star className="w-3 h-3 fill-amber-400" />
            <span>{manga.rating.toFixed(1)}</span>
          </div>
        </div>

        {readingStatus && (
          <div className="mt-1.5">
            <span className="inline-block px-1.5 py-0.5 text-[10px] rounded bg-slate-800/80 text-slate-300 font-medium">
              {STATUS_LABELS[readingStatus]}
            </span>
          </div>
        )}
      </div>
    </div>
  );
}
