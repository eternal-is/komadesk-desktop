import { useState, useEffect } from "react";
import { History as HistoryIcon, Play, Trash2, Clock, BookOpen } from "lucide-react";
import { SourceBadge } from "../components/SourceBadge";
import { type SourceId, type HistoryEntry } from "../lib/types";
import { komaStore } from "../lib/storage";
import { useToast } from "../components/ToastProvider";

interface HistoryViewProps {
  onSelectManga: (sourceId: SourceId, slug: string) => void;
  onReadChapter: (sourceId: SourceId, slug: string, chapterId: string) => void;
}

export function HistoryView({ onSelectManga, onReadChapter }: HistoryViewProps) {
  const { toast } = useToast();
  const [history, setHistory] = useState<HistoryEntry[]>(komaStore.getHistory());

  useEffect(() => {
    const unsub = komaStore.subscribe(() => {
      setHistory([...komaStore.getHistory()]);
    });
    return unsub;
  }, []);

  const formatTime = (ts: number) => {
    const diff = Date.now() - ts;
    const mins = Math.floor(diff / 60000);
    if (mins < 1) return "Just now";
    if (mins < 60) return `${mins}m ago`;
    const hours = Math.floor(mins / 60);
    if (hours < 24) return `${hours}h ago`;
    const days = Math.floor(hours / 24);
    return `${days}d ago`;
  };

  const handleClearAll = () => {
    komaStore.clearHistory();
    toast({
      title: "History Cleared",
      description: "Cleared all recorded reading sessions.",
      type: "info",
    });
  };

  const handleRemove = (id: string, e: React.MouseEvent) => {
    e.stopPropagation();
    komaStore.removeHistoryItem(id);
  };

  return (
    <div className="p-4 sm:p-6 lg:p-8 space-y-6 max-w-5xl mx-auto">
      {/* Header */}
      <div className="flex items-center justify-between">
        <div>
          <div className="flex items-center gap-2">
            <HistoryIcon className="w-5 h-5 text-[#FF5722]" />
            <h1 className="text-xl sm:text-2xl font-display font-extrabold tracking-tight text-white">
              Reading History
            </h1>
          </div>
          <p className="text-xs sm:text-sm text-slate-400 mt-1">
            Persisted reading progress, last viewed chapters and exact pages
          </p>
        </div>

        {history.length > 0 && (
          <button
            onClick={handleClearAll}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[#14171c] hover:bg-rose-500/15 text-slate-400 hover:text-rose-400 border border-[#22262e] text-xs font-semibold transition-colors"
          >
            <Trash2 className="w-3.5 h-3.5" />
            <span>Clear History</span>
          </button>
        )}
      </div>

      {/* History List */}
      {history.length === 0 ? (
        <div className="p-12 text-center rounded-2xl bg-[#14171c] border border-[#22262e] space-y-3">
          <BookOpen className="w-8 h-8 text-slate-600 mx-auto" />
          <p className="text-sm font-semibold text-slate-300">
            No reading history yet
          </p>
          <p className="text-xs text-slate-500 max-w-sm mx-auto">
            Chapters you read will automatically be saved here with page progress
            and timestamps.
          </p>
        </div>
      ) : (
        <div className="space-y-2.5">
          {history.map((item) => {
            const progressPct = Math.round(
              ((item.pageIndex + 1) / item.totalPages) * 100
            );

            return (
              <div
                key={item.id}
                onClick={() => onSelectManga(item.sourceId, item.externalSlug)}
                className="flex items-center justify-between p-3.5 rounded-xl bg-[#14171c] border border-[#22262e] hover:border-slate-600 transition-all cursor-pointer group"
              >
                <div className="flex items-center gap-3.5 min-w-0">
                  <img
                    src={item.coverUrl}
                    alt={item.mangaTitle}
                    className="w-12 h-16 rounded-md object-cover border border-[#22262e] shrink-0"
                  />

                  <div className="min-w-0">
                    <div className="flex items-center gap-2">
                      <span className="text-xs sm:text-sm font-semibold text-white group-hover:text-[#FF5722] transition-colors truncate">
                        {item.mangaTitle}
                      </span>
                      <SourceBadge sourceId={item.sourceId} size="xs" />
                    </div>

                    <p className="text-xs text-slate-300 font-mono mt-0.5 truncate">
                      {item.chapterLabel}: {item.chapterTitle}
                    </p>

                    <div className="flex items-center gap-3 mt-1.5 text-[11px] font-mono text-slate-400">
                      <div className="flex items-center gap-1">
                        <Clock className="w-3 h-3 text-slate-500" />
                        <span>{formatTime(item.timestamp)}</span>
                      </div>
                      <span>•</span>
                      <span>
                        Page {item.pageIndex + 1} of {item.totalPages} (
                        {progressPct}%)
                      </span>
                    </div>

                    {/* Progress line */}
                    <div className="w-44 sm:w-60 h-1 bg-[#1b1f27] rounded-full overflow-hidden mt-1.5">
                      <div
                        className="h-full bg-[#FF5722] rounded-full"
                        style={{ width: `${progressPct}%` }}
                      />
                    </div>
                  </div>
                </div>

                <div className="flex items-center gap-2 shrink-0 ml-3">
                  <button
                    onClick={(e) => handleRemove(item.id, e)}
                    className="p-1.5 rounded-lg text-slate-500 hover:text-rose-400 hover:bg-rose-500/10 transition-colors"
                    title="Remove from history"
                  >
                    <Trash2 className="w-4 h-4" />
                  </button>

                  <button
                    onClick={(e) => {
                      e.stopPropagation();
                      onReadChapter(
                        item.sourceId,
                        item.externalSlug,
                        item.chapterExternalId
                      );
                    }}
                    className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[#FF5722] hover:bg-[#FF6E40] text-white text-xs font-semibold shadow-md transition-colors"
                  >
                    <Play className="w-3 h-3 fill-white" />
                    <span>Resume</span>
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
