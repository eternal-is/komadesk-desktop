import { useState, useMemo, useEffect, useRef } from "react";
import {
  Library as LibraryIcon,
  Search,
  Play,
  Heart,
  Trash2,
  LayoutGrid,
  List,
  BookOpen,
  ArrowUpDown,
  FolderOpen,
} from "lucide-react";
import { MangaCard } from "../components/MangaCard";
import { SourceBadge } from "../components/SourceBadge";
import {
  type SourceId,
  READING_STATUSES,
  STATUS_LABELS,
} from "../lib/types";
import { komaStore } from "../lib/storage";
import { parseLocalFilesToChapter } from "../lib/cbz";
import { useToast } from "../components/ToastProvider";

interface LibraryViewProps {
  onSelectManga: (sourceId: SourceId, slug: string) => void;
  onReadChapter: (sourceId: SourceId, slug: string, chapterId: string) => void;
}

export function LibraryView({ onSelectManga, onReadChapter }: LibraryViewProps) {
  const { toast } = useToast();
  const [selectedStatus, setSelectedStatus] = useState<string>("all");
  const [selectedCategory, setSelectedCategory] = useState<string>("all");
  const [searchQuery, setSearchQuery] = useState("");
  const [sortBy, setSortBy] = useState<"lastRead" | "title" | "unread" | "added">(
    "lastRead"
  );
  const [viewMode, setViewMode] = useState<"grid" | "list">("grid");

  const [library, setLibrary] = useState(komaStore.getLibrary());
  const fileInputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    return komaStore.subscribe(() => {
      setLibrary([...komaStore.getLibrary()]);
    });
  }, []);

  const handleOpenLocalFiles = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const files = e.target.files;
    if (!files || files.length === 0) return;
    try {
      const parsed = await parseLocalFilesToChapter(files);
      const res = komaStore.importLocalChapter(parsed);
      toast({
        title: "Chapter Imported",
        description: `Loaded "${parsed.title}" (${parsed.pages.length} pages).`,
        type: "success",
      });
      onReadChapter(res.sourceId, res.externalSlug, res.chapterId);
    } catch (err) {
      toast({
        title: "Import Failed",
        description: err instanceof Error ? err.message : "Could not read files.",
        type: "error",
      });
    } finally {
      if (fileInputRef.current) fileInputRef.current.value = "";
    }
  };

  // Extract unique categories
  const categories = useMemo(() => {
    const set = new Set<string>();
    library.forEach((item) => {
      if (item.category) set.add(item.category);
    });
    return Array.from(set);
  }, [library]);

  // Counts by status
  const statusCounts = useMemo(() => {
    const counts: Record<string, number> = { all: library.length, favorites: 0 };
    READING_STATUSES.forEach((st) => (counts[st] = 0));

    library.forEach((item) => {
      if (item.readingStatus) {
        counts[item.readingStatus] = (counts[item.readingStatus] || 0) + 1;
      }
      if (item.favorite) {
        counts.favorites = (counts.favorites || 0) + 1;
      }
    });

    return counts;
  }, [library]);

  // Filtered & Sorted items
  const filteredItems = useMemo(() => {
    let result = library.filter((item) => {
      if (selectedStatus === "favorites") {
        if (!item.favorite) return false;
      } else if (selectedStatus !== "all" && item.readingStatus !== selectedStatus) {
        return false;
      }

      if (selectedCategory !== "all" && item.category !== selectedCategory) {
        return false;
      }

      if (searchQuery.trim()) {
        const q = searchQuery.toLowerCase();
        return (
          item.manga.title.toLowerCase().includes(q) ||
          item.manga.author?.toLowerCase().includes(q) ||
          item.category?.toLowerCase().includes(q)
        );
      }

      return true;
    });

    result.sort((a, b) => {
      if (sortBy === "lastRead") {
        const timeA = a.lastReadAt ? new Date(a.lastReadAt).getTime() : 0;
        const timeB = b.lastReadAt ? new Date(b.lastReadAt).getTime() : 0;
        return timeB - timeA;
      }
      if (sortBy === "title") {
        return a.manga.title.localeCompare(b.manga.title);
      }
      if (sortBy === "unread") {
        return (b.unreadCount || 0) - (a.unreadCount || 0);
      }
      if (sortBy === "added") {
        return new Date(b.addedAt).getTime() - new Date(a.addedAt).getTime();
      }
      return 0;
    });

    return result;
  }, [library, selectedStatus, selectedCategory, searchQuery, sortBy]);

  const handleRemove = (sourceId: SourceId, slug: string, title: string) => {
    komaStore.removeFromLibrary(sourceId, slug);
    toast({
      title: "Removed from Library",
      description: `Removed "${title}" from your library.`,
      type: "info",
    });
  };

  return (
    <div className="p-4 sm:p-6 lg:p-8 space-y-6 max-w-7xl mx-auto">
      {/* Library Header */}
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4">
        <div>
          <div className="flex items-center gap-2">
            <LibraryIcon className="w-5 h-5 text-[#FF5722]" />
            <h1 className="text-xl sm:text-2xl font-display font-extrabold tracking-tight text-white">
              My Reading Library
            </h1>
          </div>
          <p className="text-xs sm:text-sm text-slate-400 mt-1">
            {library.length} series tracked across native SQLite / storage
          </p>
        </div>

        {/* View mode & Sort controls */}
        <div className="flex items-center gap-2">
          <input
            ref={fileInputRef}
            type="file"
            accept=".cbz,.zip,image/*"
            multiple
            className="hidden"
            onChange={handleOpenLocalFiles}
          />
          <button
            type="button"
            onClick={() => fileInputRef.current?.click()}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[#FF5722] hover:bg-[#e64a19] text-white text-xs font-semibold transition-colors shadow-sm"
            title="Open local .CBZ, .ZIP, or image files to read"
          >
            <FolderOpen className="w-3.5 h-3.5" />
            <span>Open .CBZ / Images</span>
          </button>
          <div className="flex items-center gap-1 p-1 rounded-lg bg-[#14171c] border border-[#22262e]">
            <button
              onClick={() => setViewMode("grid")}
              className={`p-1.5 rounded transition-colors ${
                viewMode === "grid"
                  ? "bg-[#1b1f27] text-white"
                  : "text-slate-500 hover:text-slate-300"
              }`}
              title="Grid View"
            >
              <LayoutGrid className="w-4 h-4" />
            </button>
            <button
              onClick={() => setViewMode("list")}
              className={`p-1.5 rounded transition-colors ${
                viewMode === "list"
                  ? "bg-[#1b1f27] text-white"
                  : "text-slate-500 hover:text-slate-300"
              }`}
              title="List View"
            >
              <List className="w-4 h-4" />
            </button>
          </div>

          <div className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[#14171c] border border-[#22262e] text-xs text-slate-300">
            <ArrowUpDown className="w-3.5 h-3.5 text-slate-500" />
            <select
              value={sortBy}
              onChange={(e) => setSortBy(e.target.value as any)}
              className="bg-transparent outline-none text-xs font-medium cursor-pointer"
            >
              <option value="lastRead" className="bg-[#14171c]">
                Sort by Last Read
              </option>
              <option value="unread" className="bg-[#14171c]">
                Sort by Unread
              </option>
              <option value="title" className="bg-[#14171c]">
                Sort by Title
              </option>
              <option value="added" className="bg-[#14171c]">
                Sort by Date Added
              </option>
            </select>
          </div>
        </div>
      </div>

      {/* Filter Tabs by Reading Status */}
      <div className="flex items-center gap-1.5 overflow-x-auto no-scrollbar pb-1 text-xs">
        <button
          onClick={() => setSelectedStatus("all")}
          className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg font-medium transition-colors shrink-0 ${
            selectedStatus === "all"
              ? "bg-[#FF5722] text-white font-semibold"
              : "bg-[#14171c] text-slate-400 hover:text-white border border-[#22262e]"
          }`}
        >
          <span>All</span>
          <span className="px-1.5 py-0.2 rounded-full bg-black/30 text-[10px] font-mono">
            {statusCounts.all || 0}
          </span>
        </button>

        <button
          onClick={() => setSelectedStatus("favorites")}
          className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg font-medium transition-colors shrink-0 ${
            selectedStatus === "favorites"
              ? "bg-rose-500 text-white font-semibold"
              : "bg-[#14171c] text-slate-400 hover:text-white border border-[#22262e]"
          }`}
        >
          <Heart className="w-3.5 h-3.5 fill-rose-500 text-rose-500" />
          <span>Favorites</span>
          <span className="px-1.5 py-0.2 rounded-full bg-black/30 text-[10px] font-mono">
            {statusCounts.favorites || 0}
          </span>
        </button>

        {READING_STATUSES.map((st) => (
          <button
            key={st}
            onClick={() => setSelectedStatus(st)}
            className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg font-medium transition-colors shrink-0 ${
              selectedStatus === st
                ? "bg-[#1b1f27] text-white font-semibold border border-slate-600"
                : "bg-[#14171c] text-slate-400 hover:text-white border border-[#22262e]"
            }`}
          >
            <span>{STATUS_LABELS[st]}</span>
            <span className="px-1.5 py-0.2 rounded-full bg-black/30 text-[10px] font-mono">
              {statusCounts[st] || 0}
            </span>
          </button>
        ))}
      </div>

      {/* Category Pills & Search Filter */}
      <div className="flex flex-col sm:flex-row items-stretch sm:items-center justify-between gap-3">
        {categories.length > 0 && (
          <div className="flex items-center gap-1.5 overflow-x-auto no-scrollbar text-xs">
            <span className="text-slate-500 font-mono text-[11px] shrink-0 mr-1">
              Category:
            </span>
            <button
              onClick={() => setSelectedCategory("all")}
              className={`px-2.5 py-1 rounded-md font-medium transition-colors shrink-0 ${
                selectedCategory === "all"
                  ? "bg-[#1b1f27] text-white border border-[#2a303c]"
                  : "text-slate-500 hover:text-slate-300"
              }`}
            >
              All
            </button>
            {categories.map((cat) => (
              <button
                key={cat}
                onClick={() => setSelectedCategory(cat)}
                className={`px-2.5 py-1 rounded-md font-medium transition-colors shrink-0 ${
                  selectedCategory === cat
                    ? "bg-[#1b1f27] text-white border border-[#2a303c]"
                    : "text-slate-500 hover:text-slate-300"
                }`}
              >
                {cat}
              </button>
            ))}
          </div>
        )}

        {/* Search inside Library */}
        <div className="relative sm:max-w-xs w-full">
          <Search className="w-3.5 h-3.5 text-slate-500 absolute left-3 top-1/2 -translate-y-1/2" />
          <input
            type="text"
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder="Search series or author..."
            className="w-full pl-9 pr-3 py-1.5 rounded-lg bg-[#14171c] border border-[#22262e] text-xs text-slate-200 placeholder:text-slate-500 outline-none focus:border-[#FF5722]"
          />
        </div>
      </div>

      {/* Library Items View */}
      {filteredItems.length === 0 ? (
        <div className="p-12 text-center rounded-2xl bg-[#14171c] border border-[#22262e] space-y-3">
          <BookOpen className="w-8 h-8 text-slate-600 mx-auto" />
          <p className="text-sm font-semibold text-slate-300">
            No manga found in this library section
          </p>
          <p className="text-xs text-slate-500 max-w-sm mx-auto">
            Try adjusting your filters, or discover new series from the Discover or
            Browse tabs.
          </p>
        </div>
      ) : viewMode === "grid" ? (
        <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-6 gap-3 sm:gap-4">
          {filteredItems.map((item) => (
            <MangaCard
              key={item.id}
              manga={item.manga}
              unreadCount={item.unreadCount}
              readingStatus={item.readingStatus}
              favorite={item.favorite}
              resumeChapterId={item.lastProgress?.chapterExternalId}
              resumeChapterLabel={item.lastProgress?.chapterLabel}
              onSelect={onSelectManga}
              onQuickRead={(src, slug, chId) =>
                onReadChapter(src, slug, chId || "chapter-1")
              }
              onToggleFavorite={(src, slug) => {
                komaStore.toggleFavorite(src, slug);
              }}
              onGenreClick={(g) => setSearchQuery(g)}
            />
          ))}
        </div>
      ) : (
        /* List View */
        <div className="space-y-2">
          {filteredItems.map((item) => {
            return (
              <div
                key={item.id}
                onClick={() => onSelectManga(item.sourceId, item.externalSlug)}
                className="flex items-center gap-4 p-3 rounded-xl bg-[#14171c] border border-[#22262e] hover:border-[#384252] transition-all cursor-pointer group"
              >
                <img
                  src={item.manga.coverUrl}
                  alt={item.manga.title}
                  className="w-12 h-16 rounded-md object-cover border border-[#22262e] shrink-0"
                />

                <div className="flex-1 min-w-0">
                  <div className="flex items-center gap-2">
                    <span className="text-sm font-semibold text-white group-hover:text-[#FF5722] transition-colors truncate">
                      {item.manga.title}
                    </span>
                    <SourceBadge sourceId={item.sourceId} size="xs" />
                    {item.favorite && (
                      <Heart className="w-3.5 h-3.5 fill-rose-500 text-rose-500 shrink-0" />
                    )}
                  </div>

                  <p className="text-xs text-slate-400 mt-0.5 truncate">
                    {item.manga.author} • Category: {item.category || "Default"}
                  </p>

                  <div className="flex items-center gap-3 mt-1.5 text-xs font-mono text-slate-500">
                    <span>{item.manga.latestChapterText}</span>
                    {item.unreadCount > 0 && (
                      <span className="text-[#FF5722] font-bold">
                        {item.unreadCount} unread
                      </span>
                    )}
                    {item.lastProgress && (
                      <span className="text-slate-400">
                        Progress: {item.lastProgress.chapterLabel} (p.{" "}
                        {item.lastProgress.pageIndex + 1})
                      </span>
                    )}
                  </div>
                </div>

                <div className="flex items-center gap-2 shrink-0">
                  <button
                    onClick={(e) => {
                      e.stopPropagation();
                      onReadChapter(
                        item.sourceId,
                        item.externalSlug,
                        item.lastProgress?.chapterExternalId || "chapter-1"
                      );
                    }}
                    className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[#FF5722] hover:bg-[#FF6E40] text-white text-xs font-semibold shadow-md transition-colors"
                  >
                    <Play className="w-3 h-3 fill-white" />
                    <span>Resume</span>
                  </button>

                  <button
                    onClick={(e) => {
                      e.stopPropagation();
                      handleRemove(item.sourceId, item.externalSlug, item.manga.title);
                    }}
                    className="p-1.5 rounded-lg text-slate-500 hover:text-rose-400 hover:bg-rose-500/10 transition-colors"
                    title="Remove from library"
                  >
                    <Trash2 className="w-4 h-4" />
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
