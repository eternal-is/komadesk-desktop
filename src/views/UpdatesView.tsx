import { useState } from "react";
import {
  Bell,
  Play,
  CheckCircle2,
  Clock,
} from "lucide-react";
import { SourceBadge } from "../components/SourceBadge";
import { type SourceId, type ReleaseUpdate } from "../lib/types";
import { komaStore } from "../lib/storage";
import { useToast } from "../components/ToastProvider";

interface UpdatesViewProps {
  onSelectManga: (sourceId: SourceId, slug: string) => void;
  onReadChapter: (sourceId: SourceId, slug: string, chapterId: string) => void;
}

export function UpdatesView({ onSelectManga, onReadChapter }: UpdatesViewProps) {
  const { toast } = useToast();
  const [updates, setUpdates] = useState<ReleaseUpdate[]>(komaStore.getUpdates());

  const handleMarkRead = (id: string, e: React.MouseEvent) => {
    e.stopPropagation();
    setUpdates((prev) =>
      prev.map((u) => (u.id === id ? { ...u, isRead: true } : u))
    );
    toast({
      title: "Marked as Read",
      description: "Release update cleared.",
      type: "info",
    });
  };

  return (
    <div className="p-4 sm:p-6 lg:p-8 space-y-6 max-w-5xl mx-auto">
      {/* Header */}
      <div className="flex items-center justify-between">
        <div>
          <div className="flex items-center gap-2">
            <Bell className="w-5 h-5 text-[#FF5722]" />
            <h1 className="text-xl sm:text-2xl font-display font-extrabold tracking-tight text-white">
              Release Updates
            </h1>
          </div>
          <p className="text-xs sm:text-sm text-slate-400 mt-1">
            New chapter updates detected across tracked connectors and library
          </p>
        </div>

        <button
          onClick={() => {
            setUpdates((prev) => prev.map((u) => ({ ...u, isRead: true })));
            toast({
              title: "All Marked Read",
              description: "All notifications marked as read.",
              type: "success",
            });
          }}
          className="px-3.5 py-1.5 rounded-lg bg-[#14171c] hover:bg-[#1b1f27] border border-[#22262e] text-xs font-semibold text-slate-300 transition-colors"
        >
          Mark All Read
        </button>
      </div>

      {/* Updates List */}
      <div className="space-y-2.5">
        {updates.map((item) => (
          <div
            key={item.id}
            onClick={() => onSelectManga(item.sourceId, item.externalSlug)}
            className={`flex items-center justify-between p-3.5 rounded-xl bg-[#14171c] border border-[#22262e] hover:border-slate-600 transition-all cursor-pointer group ${
              item.isRead ? "opacity-60" : "opacity-100 shadow-md"
            }`}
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
                  {!item.isRead && (
                    <span className="w-2 h-2 rounded-full bg-[#FF5722] shrink-0 animate-pulse" />
                  )}
                </div>

                <p className="text-xs text-slate-300 font-mono mt-0.5 truncate">
                  {item.chapterLabel}: {item.chapterTitle}
                </p>

                <div className="flex items-center gap-2 text-[11px] font-mono text-slate-500 mt-1">
                  <Clock className="w-3 h-3" />
                  <span>{item.timeText}</span>
                </div>
              </div>
            </div>

            <div className="flex items-center gap-2 shrink-0 ml-3">
              {!item.isRead && (
                <button
                  onClick={(e) => handleMarkRead(item.id, e)}
                  className="p-1.5 rounded-lg text-slate-500 hover:text-slate-300 hover:bg-[#1b1f27] transition-colors"
                  title="Mark as read"
                >
                  <CheckCircle2 className="w-4 h-4" />
                </button>
              )}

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
                <span>Read</span>
              </button>
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}
