import { useState, useEffect } from "react";
import { komaStore } from "./lib/storage";
import { AppShell } from "./components/AppShell";
import { ToastProvider } from "./components/ToastProvider";
import { DiscoverView } from "./views/DiscoverView";
import { TrendingView } from "./views/TrendingView";
import { LibraryView } from "./views/LibraryView";
import { BrowseView } from "./views/BrowseView";
import { UpdatesView } from "./views/UpdatesView";
import { HistoryView } from "./views/HistoryView";
import { SettingsView } from "./views/SettingsView";
import { MangaDetailView } from "./views/MangaDetailView";
import { ReaderView } from "./views/ReaderView";
import { type SourceId } from "./lib/types";

export default function App() {
  const [currentView, setCurrentView] = useState<string>("discover");
  const [selectedSourceId, setSelectedSourceId] = useState<SourceId>("mangahub");
  const [selectedSlug, setSelectedSlug] = useState<string>(
    "kurogane-rain-protocol"
  );
  const [selectedChapterId, setSelectedChapterId] = useState<string>("chapter-1");

  useEffect(() => {
    void komaStore.syncLiveCatalog();
  }, []);

  // Allow URL hash navigation if user visits #/library, #/read/..., etc.
  useEffect(() => {
    const handleHash = () => {
      const hash = window.location.hash.replace(/^#\/?/, "");
      if (!hash) return;
      const parts = hash.split("/");
      if (parts[0] === "read" && parts[1] && parts[2] && parts[3]) {
        setSelectedSourceId(parts[1] as SourceId);
        setSelectedSlug(parts[2]);
        setSelectedChapterId(parts[3]);
        setCurrentView("reader");
      } else if (parts[0] === "manga" && parts[1] && parts[2]) {
        setSelectedSourceId(parts[1] as SourceId);
        setSelectedSlug(parts[2]);
        setCurrentView("detail");
      } else if (
        [
          "discover",
          "trending",
          "library",
          "browse",
          "updates",
          "history",
          "settings",
        ].includes(parts[0])
      ) {
        setCurrentView(parts[0]);
      }
    };

    handleHash();
    window.addEventListener("hashchange", handleHash);
    return () => window.removeEventListener("hashchange", handleHash);
  }, []);

  const handleNavigate = (
    view: string,
    params?: { sourceId?: SourceId; slug?: string; chapterId?: string }
  ) => {
    if (params?.sourceId) setSelectedSourceId(params.sourceId);
    if (params?.slug) setSelectedSlug(params.slug);
    if (params?.chapterId) setSelectedChapterId(params.chapterId);

    setCurrentView(view);
    window.scrollTo({ top: 0, behavior: "smooth" });

    // Update hash
    if (view === "reader" && params?.sourceId && params?.slug && params?.chapterId) {
      window.location.hash = `#/read/${params.sourceId}/${params.slug}/${params.chapterId}`;
    } else if (view === "detail" && params?.sourceId && params?.slug) {
      window.location.hash = `#/manga/${params.sourceId}/${params.slug}`;
    } else if (view !== "reader" && view !== "detail") {
      window.location.hash = `#/${view}`;
    }
  };

  const handleSelectManga = (sourceId: SourceId, slug: string) => {
    setSelectedSourceId(sourceId);
    setSelectedSlug(slug);
    setCurrentView("detail");
    window.location.hash = `#/manga/${sourceId}/${slug}`;
    window.scrollTo({ top: 0, behavior: "smooth" });
  };

  const handleReadChapter = (
    sourceId: SourceId,
    slug: string,
    chapterId: string
  ) => {
    setSelectedSourceId(sourceId);
    setSelectedSlug(slug);
    setSelectedChapterId(chapterId);
    setCurrentView("reader");
    window.location.hash = `#/read/${sourceId}/${slug}/${chapterId}`;
    window.scrollTo({ top: 0, behavior: "smooth" });
  };

  const isReaderMode = currentView === "reader";

  return (
    <ToastProvider>
      <AppShell
        currentView={currentView}
        onNavigate={handleNavigate}
        isReaderMode={isReaderMode}
      >
        {currentView === "discover" && (
          <DiscoverView
            onSelectManga={handleSelectManga}
            onReadChapter={handleReadChapter}
            onNavigateToTrending={() => handleNavigate("trending")}
          />
        )}

        {currentView === "trending" && (
          <TrendingView
            onSelectManga={handleSelectManga}
            onReadChapter={handleReadChapter}
          />
        )}

        {currentView === "library" && (
          <LibraryView
            onSelectManga={handleSelectManga}
            onReadChapter={handleReadChapter}
          />
        )}

        {currentView === "browse" && (
          <BrowseView
            onSelectManga={handleSelectManga}
            onReadChapter={handleReadChapter}
          />
        )}

        {currentView === "updates" && (
          <UpdatesView
            onSelectManga={handleSelectManga}
            onReadChapter={handleReadChapter}
          />
        )}

        {currentView === "history" && (
          <HistoryView
            onSelectManga={handleSelectManga}
            onReadChapter={handleReadChapter}
          />
        )}

        {currentView === "settings" && <SettingsView />}

        {currentView === "detail" && (
          <MangaDetailView
            sourceId={selectedSourceId}
            slug={selectedSlug}
            onBack={() => handleNavigate("discover")}
            onSelectManga={handleSelectManga}
            onReadChapter={handleReadChapter}
          />
        )}

        {currentView === "reader" && (
          <ReaderView
            sourceId={selectedSourceId}
            slug={selectedSlug}
            chapterId={selectedChapterId}
            onBackToDetail={() => handleNavigate("detail")}
            onNavigateChapter={(newChapterId) =>
              handleReadChapter(selectedSourceId, selectedSlug, newChapterId)
            }
          />
        )}
      </AppShell>
    </ToastProvider>
  );
}
