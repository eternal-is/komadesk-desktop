import { useState, useEffect, useRef, useMemo, useCallback } from "react";
import {
  ArrowLeft,
  ChevronLeft,
  ChevronRight,
  Settings2,
  Columns2,
  RectangleVertical,
  ScrollText,
  Keyboard,
  X,
  Sun,
  CheckCircle2,
  HelpCircle,
  ArrowUp,
  ArrowDown,
  FolderOpen,
} from "lucide-react";
import { parseLocalFilesToChapter } from "../lib/cbz";
import {
  fetchLiveChapterPagesViaProxy,
  isLocalProxyAvailable,
} from "../lib/localProxy";
import {
  type SourceId,
  type ReadingMode,
  type ReadingDirection,
  type FitMode,
  type ReaderSettingsDTO,
  type NormalizedChapter,
} from "../lib/types";
import { komaStore } from "../lib/storage";
import { useToast } from "../components/ToastProvider";

interface ReaderViewProps {
  sourceId: SourceId;
  slug: string;
  chapterId: string;
  onBackToDetail: () => void;
  onNavigateChapter: (newChapterId: string) => void;
}

export function ReaderView({
  sourceId,
  slug,
  chapterId,
  onBackToDetail,
  onNavigateChapter,
}: ReaderViewProps) {
  const { toast } = useToast();
  const manga = komaStore.getManga(sourceId, slug);

  // Settings from store
  const [settings, setSettings] = useState<ReaderSettingsDTO>(komaStore.getSettings());
  const [hudVisible, setHudVisible] = useState(true);
  const [settingsDrawerOpen, setSettingsDrawerOpen] = useState(false);
  const [shortcutsOverlayOpen, setShortcutsOverlayOpen] = useState(false);
  const localFileRef = useRef<HTMLInputElement>(null);

  const handleLoadLocalIntoReader = async (files: FileList | null) => {
    if (!files || files.length === 0) return;
    try {
      const parsed = await parseLocalFilesToChapter(files);
      const res = komaStore.importLocalChapter(parsed, {
        sourceId,
        externalSlug: slug,
      });
      toast({
        title: "Chapter Loaded",
        description: `Reading "${parsed.title}" (${parsed.pages.length} pages).`,
        type: "success",
      });
      onNavigateChapter(res.chapterId);
    } catch (err) {
      toast({
        title: "Load Failed",
        description: err instanceof Error ? err.message : "Could not load archive.",
        type: "error",
      });
    } finally {
      if (localFileRef.current) localFileRef.current.value = "";
    }
  };
  const [currentPageIndex, setCurrentPageIndex] = useState(0);

  const containerRef = useRef<HTMLDivElement>(null);
  const pageRefs = useRef<(HTMLDivElement | null)[]>([]);
  const hudTimeoutRef = useRef<NodeJS.Timeout | null>(null);
  const isScrollingFromSlider = useRef(false);

  // Current chapter & adjacent chapters
  const currentChapterIndex = useMemo(() => {
    if (!manga) return 0;
    const idx = manga.chapters.findIndex((c) => c.externalId === chapterId);
    return idx !== -1 ? idx : 0;
  }, [manga, chapterId]);

  const currentChapter: NormalizedChapter | null =
    manga?.chapters[currentChapterIndex] || null;

  // Next and Previous Chapters
  const nextChapter =
    manga && currentChapterIndex < manga.chapters.length - 1
      ? manga.chapters[currentChapterIndex + 1]
      : null;

  const prevChapter =
    manga && currentChapterIndex > 0
      ? manga.chapters[currentChapterIndex - 1]
      : null;

  // Pages array — real local CBZ pages or live proxy pages (no hardcoded ink fallback)
  const [proxyPages, setProxyPages] = useState<string[]>([]);
  const [proxyLoading, setProxyLoading] = useState(false);

  useEffect(() => {
    setProxyPages([]);
    if (!manga || !currentChapter) return;
    if (currentChapter.pages && currentChapter.pages.length > 0) return;

    let cancelled = false;
    setProxyLoading(true);
    (async () => {
      try {
        const up = await isLocalProxyAvailable();
        if (!up || cancelled) return;
        const live = await fetchLiveChapterPagesViaProxy(
          manga.title,
          currentChapter.chapterNumber
        );
        if (!cancelled && live.length > 0) {
          setProxyPages(live);
        }
      } catch {
        // ignore proxy errors
      } finally {
        if (!cancelled) setProxyLoading(false);
      }
    })();

    return () => {
      cancelled = true;
    };
  }, [manga, currentChapter]);

  const pages: string[] = useMemo(() => {
    if (currentChapter?.pages && currentChapter.pages.length > 0) {
      return currentChapter.pages;
    }
    return proxyPages;
  }, [currentChapter, proxyPages]);

  const totalPages = pages.length;

  // Reset page index on chapter change
  useEffect(() => {
    if (currentChapter?.pageIndex !== undefined && currentChapter.pageIndex > 0) {
      const initialIdx = Math.min(currentChapter.pageIndex, totalPages - 1);
      setCurrentPageIndex(initialIdx);
    } else {
      setCurrentPageIndex(0);
    }
    // Auto scroll top
    if (containerRef.current) {
      containerRef.current.scrollTop = 0;
    }
  }, [chapterId, totalPages]);

  // Save progress whenever page changes
  const saveProgress = useCallback(
    (pageIdx: number, completed = false) => {
      komaStore.saveReadingProgress(
        sourceId,
        slug,
        chapterId,
        pageIdx,
        totalPages,
        completed
      );
    },
    [sourceId, slug, chapterId, totalPages]
  );

  // Scroll position tracking in Long Strip mode
  const handleScroll = useCallback(() => {
    if (settings.readingMode !== "long_strip") return;
    if (isScrollingFromSlider.current) return;
    if (!containerRef.current) return;

    const viewportMiddle = containerRef.current.scrollTop + containerRef.current.clientHeight / 2;

    let closestIdx = 0;
    let minDiff = Infinity;

    pageRefs.current.forEach((el, idx) => {
      if (!el) return;
      const elMiddle = el.offsetTop + el.clientHeight / 2;
      const diff = Math.abs(viewportMiddle - elMiddle);
      if (diff < minDiff) {
        minDiff = diff;
        closestIdx = idx;
      }
    });

    if (closestIdx !== currentPageIndex) {
      setCurrentPageIndex(closestIdx);
      saveProgress(closestIdx, closestIdx >= totalPages - 1);
    }
  }, [settings.readingMode, currentPageIndex, totalPages, saveProgress]);

  // Auto-hide HUD on inactivity if autoHideHud is enabled
  const resetHudTimer = useCallback(() => {
    if (!settings.autoHideHud) return;
    setHudVisible(true);
    if (hudTimeoutRef.current) clearTimeout(hudTimeoutRef.current);
    hudTimeoutRef.current = setTimeout(() => {
      setHudVisible(false);
    }, 4500);
  }, [settings.autoHideHud]);

  useEffect(() => {
    window.addEventListener("mousemove", resetHudTimer);
    return () => {
      window.removeEventListener("mousemove", resetHudTimer);
      if (hudTimeoutRef.current) clearTimeout(hudTimeoutRef.current);
    };
  }, [resetHudTimer]);

  // Update setting helper
  const updateSetting = <K extends keyof ReaderSettingsDTO>(
    key: K,
    val: ReaderSettingsDTO[K]
  ) => {
    const updated = { ...settings, [key]: val };
    setSettings(updated);
    komaStore.updateSettings({ [key]: val });
  };

  const scrollToPageIndex = (idx: number) => {
    setCurrentPageIndex(idx);
    saveProgress(idx, idx >= totalPages - 1);

    if (settings.readingMode === "long_strip") {
      const targetEl = pageRefs.current[idx];
      if (targetEl && containerRef.current) {
        isScrollingFromSlider.current = true;
        targetEl.scrollIntoView({ behavior: "smooth", block: "start" });
        setTimeout(() => {
          isScrollingFromSlider.current = false;
        }, 500);
      }
    }
  };

  const handleNextPage = () => {
    if (settings.readingMode === "double_page") {
      const step = 2;
      const nextIdx = Math.min(currentPageIndex + step, totalPages - 1);
      setCurrentPageIndex(nextIdx);
      saveProgress(nextIdx, nextIdx >= totalPages - 1);
    } else if (settings.readingMode === "single_page") {
      if (currentPageIndex < totalPages - 1) {
        const nextIdx = currentPageIndex + 1;
        setCurrentPageIndex(nextIdx);
        saveProgress(nextIdx, nextIdx >= totalPages - 1);
      } else if (nextChapter) {
        toast({
          title: `Starting ${nextChapter.chapterLabel}`,
          description: nextChapter.title,
          type: "info",
        });
        onNavigateChapter(nextChapter.externalId);
      }
    } else {
      // Long strip scroll down
      if (containerRef.current) {
        containerRef.current.scrollBy({ top: 450, behavior: "smooth" });
      }
    }
  };

  const handlePrevPage = () => {
    if (settings.readingMode === "double_page") {
      const step = 2;
      const prevIdx = Math.max(0, currentPageIndex - step);
      setCurrentPageIndex(prevIdx);
      saveProgress(prevIdx, false);
    } else if (settings.readingMode === "single_page") {
      if (currentPageIndex > 0) {
        const prevIdx = currentPageIndex - 1;
        setCurrentPageIndex(prevIdx);
        saveProgress(prevIdx, false);
      } else if (prevChapter) {
        toast({
          title: `Loading ${prevChapter.chapterLabel}`,
          description: prevChapter.title,
          type: "info",
        });
        onNavigateChapter(prevChapter.externalId);
      }
    } else {
      // Long strip scroll up
      if (containerRef.current) {
        containerRef.current.scrollBy({ top: -450, behavior: "smooth" });
      }
    }
  };

  // Keyboard Navigation
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      // Don't trigger if typing in an input
      if (
        e.target instanceof HTMLInputElement ||
        e.target instanceof HTMLTextAreaElement
      ) {
        return;
      }

      switch (e.key) {
        case "ArrowRight":
        case "d":
        case "D":
          e.preventDefault();
          if (settings.readingDirection === "rtl") {
            handlePrevPage();
          } else {
            handleNextPage();
          }
          break;

        case "ArrowLeft":
        case "a":
        case "A":
          e.preventDefault();
          if (settings.readingDirection === "rtl") {
            handleNextPage();
          } else {
            handlePrevPage();
          }
          break;

        case "[":
          e.preventDefault();
          if (prevChapter) onNavigateChapter(prevChapter.externalId);
          break;

        case "]":
          e.preventDefault();
          if (nextChapter) onNavigateChapter(nextChapter.externalId);
          break;

        case "m":
        case "M":
          e.preventDefault();
          const modes: ReadingMode[] = ["long_strip", "single_page", "double_page"];
          const nextMode =
            modes[(modes.indexOf(settings.readingMode) + 1) % modes.length];
          updateSetting("readingMode", nextMode);
          toast({
            title: `Mode: ${nextMode.replace("_", " ").toUpperCase()}`,
            duration: 1800,
          });
          break;

        case "r":
        case "R":
          e.preventDefault();
          const nextDir: ReadingDirection =
            settings.readingDirection === "rtl" ? "ltr" : "rtl";
          updateSetting("readingDirection", nextDir);
          toast({
            title: `Direction: ${nextDir.toUpperCase()} (${
              nextDir === "rtl" ? "Manga" : "Webtoon"
            })`,
            duration: 1800,
          });
          break;

        case "v":
        case "V":
          e.preventDefault();
          const fits: FitMode[] = ["fit_width", "fit_height", "original"];
          const nextFit = fits[(fits.indexOf(settings.fitMode) + 1) % fits.length];
          updateSetting("fitMode", nextFit);
          toast({
            title: `Fit: ${nextFit.replace("_", " ").toUpperCase()}`,
            duration: 1800,
          });
          break;

        case "h":
        case "H":
          e.preventDefault();
          setHudVisible((prev) => !prev);
          break;

        case "o":
        case "O":
          e.preventDefault();
          setSettingsDrawerOpen((prev) => !prev);
          break;

        case "f":
        case "F":
          e.preventDefault();
          if (!document.fullscreenElement) {
            document.documentElement.requestFullscreen().catch(() => {});
          } else {
            document.exitFullscreen().catch(() => {});
          }
          break;

        case "?":
          e.preventDefault();
          setShortcutsOverlayOpen((prev) => !prev);
          break;

        case "Escape":
          e.preventDefault();
          if (shortcutsOverlayOpen) {
            setShortcutsOverlayOpen(false);
          } else if (settingsDrawerOpen) {
            setSettingsDrawerOpen(false);
          } else {
            onBackToDetail();
          }
          break;
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    settings,
    currentPageIndex,
    totalPages,
    prevChapter,
    nextChapter,
    shortcutsOverlayOpen,
    settingsDrawerOpen,
  ]);

  // Double spread calculation
  const doublePagePair = useMemo(() => {
    if (settings.readingMode !== "double_page") return [];
    if (currentPageIndex === 0 && settings.doublePageOffset) {
      // Standalone cover page
      return [pages[0]];
    }
    const p1 = pages[currentPageIndex];
    const p2 = pages[currentPageIndex + 1];
    return [p1, p2].filter(Boolean);
  }, [settings.readingMode, settings.doublePageOffset, currentPageIndex, pages]);

  // Compute scale and style for pages
  const zoomScale = settings.zoomPercent / 100;
  const brightnessStyle = {
    filter: `brightness(${settings.brightness}%)`,
  };

  return (
    <div
      ref={containerRef}
      onScroll={handleScroll}
      className={`relative min-h-screen max-h-screen overflow-y-auto bg-[#0B0D10] text-slate-100 select-none ${
        settings.warmTint ? "reader-warm-tint" : ""
      }`}
      style={brightnessStyle}
    >
      {/* ================= FLOATING TOP CINEMA HUD ================= */}
      <div
        className={`fixed top-0 left-0 right-0 z-40 transition-all duration-300 ${
          hudVisible
            ? "translate-y-0 opacity-100"
            : "-translate-y-full opacity-0 pointer-events-none"
        }`}
      >
        <div className="bg-[#101216]/95 backdrop-blur-md border-b border-[#22262e] px-3 sm:px-4 py-2.5 flex items-center justify-between shadow-2xl">
          {/* Left: Back & Title Info */}
          <div className="flex items-center gap-3 min-w-0">
            <button
              onClick={onBackToDetail}
              className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-[#14171c] hover:bg-[#1b1f27] border border-[#22262e] text-xs font-semibold text-slate-300 transition-colors shrink-0"
              title="Return to series overview (Esc)"
            >
              <ArrowLeft className="w-4 h-4" />
              <span className="hidden sm:inline">Series</span>
            </button>

            <div className="min-w-0">
              <p className="text-xs sm:text-sm font-semibold text-white truncate">
                {manga?.title}
              </p>
              <p className="text-[11px] font-mono text-slate-400 truncate">
                {currentChapter?.chapterLabel}: {currentChapter?.title}
              </p>
            </div>
          </div>

          {/* Center: Chapter Selector Dropdown & Page Count */}
          {manga && (
            <div className="hidden md:flex items-center gap-2">
              <select
                value={chapterId}
                onChange={(e) => onNavigateChapter(e.target.value)}
                className="px-2.5 py-1 rounded-lg bg-[#14171c] border border-[#22262e] text-xs text-slate-200 outline-none font-mono cursor-pointer"
              >
                {manga.chapters.map((ch) => (
                  <option
                    key={ch.externalId}
                    value={ch.externalId}
                    className="bg-[#14171c]"
                  >
                    {ch.chapterLabel}: {ch.title}
                  </option>
                ))}
              </select>

              <span className="px-2 py-0.5 rounded bg-[#1b1f27] border border-[#22262e] text-[11px] font-mono text-[#FF5722] font-semibold">
                p. {currentPageIndex + 1}/{totalPages}
              </span>
            </div>
          )}

          {/* Right: Quick Reader Mode Controls, Scroll to Top/Bottom & Drawers */}
          <div className="flex items-center gap-1.5 sm:gap-2">
            {/* Quick Scroll to Top / Bottom */}
            {settings.readingMode === "long_strip" && (
              <div className="flex items-center p-0.5 rounded-lg bg-[#14171c] border border-[#22262e]">
                <button
                  onClick={() =>
                    containerRef.current?.scrollTo({ top: 0, behavior: "smooth" })
                  }
                  className="p-1.5 rounded text-slate-400 hover:text-white transition-colors"
                  title="Scroll to Top"
                >
                  <ArrowUp className="w-3.5 h-3.5" />
                </button>
                <button
                  onClick={() =>
                    containerRef.current?.scrollTo({
                      top: containerRef.current.scrollHeight,
                      behavior: "smooth",
                    })
                  }
                  className="p-1.5 rounded text-slate-400 hover:text-white transition-colors"
                  title="Scroll to Bottom"
                >
                  <ArrowDown className="w-3.5 h-3.5" />
                </button>
              </div>
            )}

            {/* Reading Mode Switcher */}
            <div className="flex items-center p-0.5 rounded-lg bg-[#14171c] border border-[#22262e]">
              <button
                onClick={() => updateSetting("readingMode", "long_strip")}
                className={`p-1.5 rounded transition-colors ${
                  settings.readingMode === "long_strip"
                    ? "bg-[#FF5722] text-white"
                    : "text-slate-400 hover:text-white"
                }`}
                title="Long Strip Mode (Continuous scroll)"
              >
                <ScrollText className="w-3.5 h-3.5" />
              </button>
              <button
                onClick={() => updateSetting("readingMode", "single_page")}
                className={`p-1.5 rounded transition-colors ${
                  settings.readingMode === "single_page"
                    ? "bg-[#FF5722] text-white"
                    : "text-slate-400 hover:text-white"
                }`}
                title="Single Page Mode"
              >
                <RectangleVertical className="w-3.5 h-3.5" />
              </button>
              <button
                onClick={() => updateSetting("readingMode", "double_page")}
                className={`p-1.5 rounded transition-colors ${
                  settings.readingMode === "double_page"
                    ? "bg-[#FF5722] text-white"
                    : "text-slate-400 hover:text-white"
                }`}
                title="Double Page Mode (Manga spread)"
              >
                <Columns2 className="w-3.5 h-3.5" />
              </button>
            </div>

            {/* Direction Toggle (RTL / LTR) */}
            <button
              onClick={() =>
                updateSetting(
                  "readingDirection",
                  settings.readingDirection === "rtl" ? "ltr" : "rtl"
                )
              }
              className="px-2 py-1.5 rounded-lg bg-[#14171c] border border-[#22262e] text-[11px] font-mono font-bold text-slate-300 hover:text-white transition-colors"
              title={`Toggle Direction: currently ${settings.readingDirection.toUpperCase()}`}
            >
              {settings.readingDirection.toUpperCase()}
            </button>

            {/* Load local CBZ / ZIP / Images */}
            <input
              ref={localFileRef}
              type="file"
              accept=".cbz,.zip,image/*"
              multiple
              className="hidden"
              onChange={(e) => void handleLoadLocalIntoReader(e.target.files)}
            />
            <button
              type="button"
              onClick={() => localFileRef.current?.click()}
              className="inline-flex items-center gap-1 px-2 py-1.5 rounded-lg bg-[#14171c] border border-[#22262e] text-[11px] font-semibold text-slate-300 hover:text-white hover:border-[#FF5722]/60 transition-colors"
              title="Open .CBZ, .ZIP, or image files into this chapter"
            >
              <FolderOpen className="w-3.5 h-3.5 text-[#FF5722]" />
              <span className="hidden md:inline">Load .CBZ</span>
            </button>

            {/* Warm Paper Tint Toggle */}
            <button
              onClick={() => updateSetting("warmTint", !settings.warmTint)}
              className={`p-1.5 rounded-lg border transition-colors ${
                settings.warmTint
                  ? "bg-amber-500/20 border-amber-500/40 text-amber-400"
                  : "bg-[#14171c] border-[#22262e] text-slate-400 hover:text-white"
              }`}
              title="Warm Paper Tint (Late-Night sepia filter)"
            >
              <Sun className="w-4 h-4" />
            </button>

            {/* Shortcuts Help */}
            <button
              onClick={() => setShortcutsOverlayOpen((prev) => !prev)}
              className="p-1.5 rounded-lg bg-[#14171c] border border-[#22262e] text-slate-400 hover:text-white transition-colors"
              title="Keyboard Shortcuts (?)"
            >
              <HelpCircle className="w-4 h-4" />
            </button>

            {/* Settings Drawer Button */}
            <button
              onClick={() => setSettingsDrawerOpen((prev) => !prev)}
              className={`p-1.5 rounded-lg border transition-colors ${
                settingsDrawerOpen
                  ? "bg-[#FF5722] text-white border-[#FF5722]"
                  : "bg-[#14171c] border-[#22262e] text-slate-400 hover:text-white"
              }`}
              title="Reader Display Settings (O)"
            >
              <Settings2 className="w-4 h-4" />
            </button>
          </div>
        </div>
      </div>

      {/* ================= READER CANVAS CONTENT ================= */}
      <div
        className="pt-16 pb-24 min-h-screen flex flex-col items-center justify-center"
        onDragOver={(e) => e.preventDefault()}
        onDrop={(e) => {
          e.preventDefault();
          void handleLoadLocalIntoReader(e.dataTransfer.files);
        }}
      >
        {pages.length === 0 ? (
          <div className="max-w-lg mx-4 p-6 sm:p-8 rounded-2xl bg-[#14171c] border border-[#22262e] text-center space-y-4 shadow-2xl">
            <div className="w-12 h-12 mx-auto rounded-xl bg-[#FF5722]/15 text-[#FF5722] flex items-center justify-center">
              <FolderOpen className="w-6 h-6" />
            </div>
            <h2 className="text-lg font-display font-bold text-white">
              {proxyLoading ? "Fetching Live Chapter Pages..." : "Load Real Chapter Pages"}
            </h2>
            <p className="text-xs sm:text-sm text-slate-400 leading-relaxed">
              {proxyLoading
                ? "Connecting to your local KomaDesk proxy (127.0.0.1:4173) to fetch live pages..."
                : <>Open or drop a <code className="text-[#FF5722]">.cbz</code>, <code className="text-[#FF5722]">.zip</code>, or image folder here to read real pages. To fetch live MangaKatana pages right in the browser, run <code className="text-[#FF5722]">npm run proxy</code> locally — or use <code className="text-[#FF5722]">komadesk.exe</code> on Windows.</>}
            </p>
            <div className="flex flex-wrap items-center justify-center gap-3 pt-2">
              <button
                type="button"
                onClick={() => localFileRef.current?.click()}
                className="inline-flex items-center gap-2 px-4 py-2.5 rounded-xl bg-[#FF5722] hover:bg-[#e64a19] text-white text-xs font-semibold transition-colors"
              >
                <FolderOpen className="w-4 h-4" />
                Open .CBZ / .ZIP / Images
              </button>
              <a
                href="https://github.com/eternal-is/komadesk-desktop/releases/tag/v3.0.0"
                target="_blank"
                rel="noopener noreferrer"
                className="inline-flex items-center gap-2 px-4 py-2.5 rounded-xl bg-[#1b1f27] hover:bg-[#22262e] border border-[#2a303c] text-slate-200 text-xs font-semibold transition-colors"
              >
                Download komadesk.exe (Windows)
              </a>
            </div>
          </div>
        ) : (
        <>
        {/* MODE 1: LONG STRIP MODE */}
        {settings.readingMode === "long_strip" && (
          <div
            className="flex flex-col items-center w-full px-2"
            style={{
              gap: `${settings.pageGapPx}px`,
              maxWidth: `${Math.round(settings.maxWidthPx * zoomScale)}px`,
            }}
          >
            {pages.map((pageUrl, idx) => (
              <div
                key={idx}
                ref={(el) => {
                  pageRefs.current[idx] = el;
                }}
                className="relative w-full overflow-hidden shadow-2xl bg-[#14171c] rounded-xs"
              >
                <img
                  src={pageUrl}
                  alt={`Page ${idx + 1}`}
                  loading={idx < 3 ? "eager" : "lazy"}
                  className="w-full h-auto object-contain mx-auto transition-transform"
                />

                {/* Page number badge */}
                {settings.showPageNumberBadge && (
                  <div className="absolute bottom-2 right-2 px-2 py-0.5 rounded bg-black/75 backdrop-blur-xs text-[10px] font-mono text-slate-400">
                    p. {idx + 1}/{totalPages}
                  </div>
                )}
              </div>
            ))}

            {/* Next Chapter Card at bottom of strip */}
            <div className="w-full my-8 p-6 rounded-2xl bg-[#14171c] border border-[#22262e] text-center space-y-3">
              <CheckCircle2 className="w-8 h-8 text-emerald-400 mx-auto" />
              <h3 className="text-sm sm:text-base font-semibold text-white">
                End of {currentChapter?.chapterLabel}
              </h3>
              <p className="text-xs text-slate-400">
                You've completed this chapter.
              </p>

              <div className="flex items-center justify-center gap-3 pt-2">
                {prevChapter && (
                  <button
                    onClick={() => onNavigateChapter(prevChapter.externalId)}
                    className="px-4 py-2 rounded-xl bg-[#1b1f27] hover:bg-[#22262e] text-xs font-semibold text-slate-300 border border-[#2a303c]"
                  >
                    Previous Chapter
                  </button>
                )}

                {nextChapter ? (
                  <button
                    onClick={() => onNavigateChapter(nextChapter.externalId)}
                    className="px-5 py-2 rounded-xl bg-[#FF5722] hover:bg-[#FF6E40] text-xs font-semibold text-white shadow-lg shadow-[#FF5722]/30"
                  >
                    Next Chapter ({nextChapter.chapterLabel})
                  </button>
                ) : (
                  <button
                    onClick={onBackToDetail}
                    className="px-5 py-2 rounded-xl bg-[#FF5722] text-xs font-semibold text-white"
                  >
                    Return to Series
                  </button>
                )}
              </div>
            </div>
          </div>
        )}

        {/* MODE 2: SINGLE PAGE MODE */}
        {settings.readingMode === "single_page" && (
          <div className="relative flex items-center justify-center w-full max-w-5xl px-4 min-h-[75vh]">
            {/* Click navigation overlays */}
            <div
              onClick={
                settings.readingDirection === "rtl"
                  ? handleNextPage
                  : handlePrevPage
              }
              className="absolute left-0 top-0 bottom-0 w-1/4 z-20 cursor-w-resize"
              title="Previous Page (A / â†)"
            />
            <div
              onClick={
                settings.readingDirection === "rtl"
                  ? handlePrevPage
                  : handleNextPage
              }
              className="absolute right-0 top-0 bottom-0 w-1/4 z-20 cursor-e-resize"
              title="Next Page (D / â†’)"
            />

            {/* Current Page Image */}
            <div
              className="relative shadow-2xl overflow-hidden rounded-md bg-[#14171c]"
              style={{
                maxWidth: `${Math.round(settings.maxWidthPx * zoomScale)}px`,
              }}
            >
              <img
                src={pages[currentPageIndex]}
                alt={`Page ${currentPageIndex + 1}`}
                className="max-h-[84vh] w-auto mx-auto object-contain"
              />

              {settings.showPageNumberBadge && (
                <div className="absolute bottom-3 right-3 px-2 py-0.5 rounded bg-black/80 backdrop-blur-xs text-xs font-mono text-slate-300">
                  {currentPageIndex + 1} / {totalPages}
                </div>
              )}
            </div>
          </div>
        )}

        {/* MODE 3: DOUBLE SPREAD MODE (Authentic Manga Spread) */}
        {settings.readingMode === "double_page" && (
          <div className="relative flex items-center justify-center w-full max-w-7xl px-4 min-h-[75vh]">
            {/* Click navigation overlays */}
            <div
              onClick={
                settings.readingDirection === "rtl"
                  ? handleNextPage
                  : handlePrevPage
              }
              className="absolute left-0 top-0 bottom-0 w-1/4 z-20 cursor-w-resize"
              title="Previous Spread"
            />
            <div
              onClick={
                settings.readingDirection === "rtl"
                  ? handlePrevPage
                  : handleNextPage
              }
              className="absolute right-0 top-0 bottom-0 w-1/4 z-20 cursor-e-resize"
              title="Next Spread"
            />

            {/* Double pages side-by-side */}
            <div
              className={`flex items-center justify-center gap-1 ${
                settings.readingDirection === "rtl"
                  ? "flex-row-reverse"
                  : "flex-row"
              }`}
            >
              {doublePagePair.map((pUrl, idx) => (
                <div
                  key={idx}
                  className="shadow-2xl overflow-hidden rounded-xs bg-[#14171c]"
                >
                  <img
                    src={pUrl}
                    alt="Spread Page"
                    className="max-h-[84vh] w-auto object-contain"
                  />
                </div>
              ))}
            </div>
          </div>
        )}
        </>
        )}
      </div>

      {/* ================= FLOATING BOTTOM SCRUBBER HUD ================= */}
      <div
        className={`fixed bottom-0 left-0 right-0 z-40 transition-all duration-300 ${
          hudVisible
            ? "translate-y-0 opacity-100"
            : "translate-y-full opacity-0 pointer-events-none"
        }`}
      >
        <div className="bg-[#101216]/95 backdrop-blur-md border-t border-[#22262e] px-4 py-2.5 max-w-3xl mx-auto rounded-t-2xl shadow-2xl flex items-center justify-between gap-4">
          {/* Prev Chapter */}
          <button
            onClick={() => prevChapter && onNavigateChapter(prevChapter.externalId)}
            disabled={!prevChapter}
            className={`flex items-center gap-1 px-3 py-1.5 rounded-lg text-xs font-semibold border transition-colors shrink-0 ${
              prevChapter
                ? "bg-[#14171c] hover:bg-[#1b1f27] text-slate-200 border-[#22262e]"
                : "bg-[#14171c]/50 text-slate-600 border-transparent cursor-not-allowed"
            }`}
            title="Previous Chapter ([)"
          >
            <ChevronLeft className="w-4 h-4" />
            <span className="hidden sm:inline">Prev Ch</span>
          </button>

          {/* Interactive Page Scrubber Slider */}
          <div className="flex-1 flex items-center gap-3 min-w-0">
            <span className="text-xs font-mono font-semibold text-[#FF5722] shrink-0">
              {totalPages > 0 ? `p. ${currentPageIndex + 1}` : "p. 0"}
            </span>

            <input
              type="range"
              min={0}
              max={Math.max(0, totalPages - 1)}
              disabled={totalPages === 0}
              value={totalPages > 0 ? currentPageIndex : 0}
              onChange={(e) => {
                const idx = parseInt(e.target.value, 10);
                scrollToPageIndex(idx);
              }}
              className="koma-slider w-full"
            />

            <span className="text-xs font-mono text-slate-400 shrink-0">
              {totalPages}
            </span>
          </div>

          {/* Next Chapter */}
          <button
            onClick={() => nextChapter && onNavigateChapter(nextChapter.externalId)}
            disabled={!nextChapter}
            className={`flex items-center gap-1 px-3 py-1.5 rounded-lg text-xs font-semibold border transition-colors shrink-0 ${
              nextChapter
                ? "bg-[#14171c] hover:bg-[#1b1f27] text-slate-200 border-[#22262e]"
                : "bg-[#14171c]/50 text-slate-600 border-transparent cursor-not-allowed"
            }`}
            title="Next Chapter (])"
          >
            <span className="hidden sm:inline">Next Ch</span>
            <ChevronRight className="w-4 h-4" />
          </button>
        </div>
      </div>

      {/* ================= SETTINGS DRAWER OVERLAY ================= */}
      {settingsDrawerOpen && (
        <div
          onClick={() => setSettingsDrawerOpen(false)}
          className="fixed inset-0 z-50 bg-black/70 backdrop-blur-xs flex justify-end"
        >
          <div
            onClick={(e) => e.stopPropagation()}
            className="w-full max-w-sm bg-[#14171c] border-l border-[#22262e] h-full p-5 overflow-y-auto space-y-6 shadow-2xl"
          >
            <div className="flex items-center justify-between pb-3 border-b border-[#22262e]">
              <div className="flex items-center gap-2">
                <Settings2 className="w-4 h-4 text-[#FF5722]" />
                <h2 className="text-sm font-display font-bold text-white">
                  Reader Settings
                </h2>
              </div>
              <button
                onClick={() => setSettingsDrawerOpen(false)}
                className="p-1 rounded text-slate-400 hover:text-white"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            {/* Reading Mode */}
            <div className="space-y-2">
              <label className="text-xs font-mono uppercase tracking-wider text-slate-400">
                Reading Layout
              </label>
              <div className="grid grid-cols-3 gap-1.5">
                {(["long_strip", "single_page", "double_page"] as const).map(
                  (m) => (
                    <button
                      key={m}
                      onClick={() => updateSetting("readingMode", m)}
                      className={`px-2 py-1.5 rounded-lg text-xs font-semibold capitalize transition-colors ${
                        settings.readingMode === m
                          ? "bg-[#FF5722] text-white"
                          : "bg-[#1b1f27] text-slate-400 hover:text-white"
                      }`}
                    >
                      {m.replace("_", " ")}
                    </button>
                  )
                )}
              </div>
            </div>

            {/* Reading Direction */}
            <div className="space-y-2">
              <label className="text-xs font-mono uppercase tracking-wider text-slate-400">
                Reading Direction
              </label>
              <div className="grid grid-cols-2 gap-2">
                <button
                  onClick={() => updateSetting("readingDirection", "rtl")}
                  className={`px-3 py-1.5 rounded-lg text-xs font-semibold transition-colors ${
                    settings.readingDirection === "rtl"
                      ? "bg-[#FF5722] text-white"
                      : "bg-[#1b1f27] text-slate-400 hover:text-white"
                  }`}
                >
                  RTL (Manga / Japanese)
                </button>
                <button
                  onClick={() => updateSetting("readingDirection", "ltr")}
                  className={`px-3 py-1.5 rounded-lg text-xs font-semibold transition-colors ${
                    settings.readingDirection === "ltr"
                      ? "bg-[#FF5722] text-white"
                      : "bg-[#1b1f27] text-slate-400 hover:text-white"
                  }`}
                >
                  LTR (Webtoon / West)
                </button>
              </div>
            </div>

            {/* Fit Mode */}
            <div className="space-y-2">
              <label className="text-xs font-mono uppercase tracking-wider text-slate-400">
                Fit Mode
              </label>
              <div className="grid grid-cols-3 gap-1.5">
                {(["fit_width", "fit_height", "original"] as const).map((f) => (
                  <button
                    key={f}
                    onClick={() => updateSetting("fitMode", f)}
                    className={`px-2 py-1.5 rounded-lg text-xs font-semibold capitalize transition-colors ${
                      settings.fitMode === f
                        ? "bg-[#FF5722] text-white"
                        : "bg-[#1b1f27] text-slate-400 hover:text-white"
                    }`}
                  >
                    {f.replace("_", " ")}
                  </button>
                ))}
              </div>
            </div>

            {/* Max Width Slider */}
            <div className="space-y-1.5">
              <div className="flex items-center justify-between text-xs">
                <span className="font-mono text-slate-400">Max Width</span>
                <span className="font-mono font-bold text-slate-200">
                  {settings.maxWidthPx}px
                </span>
              </div>
              <input
                type="range"
                min={480}
                max={1600}
                step={40}
                value={settings.maxWidthPx}
                onChange={(e) =>
                  updateSetting("maxWidthPx", parseInt(e.target.value, 10))
                }
                className="koma-slider w-full"
              />
            </div>

            {/* Zoom Slider */}
            <div className="space-y-1.5">
              <div className="flex items-center justify-between text-xs">
                <span className="font-mono text-slate-400">Zoom</span>
                <span className="font-mono font-bold text-slate-200">
                  {settings.zoomPercent}%
                </span>
              </div>
              <input
                type="range"
                min={60}
                max={160}
                step={5}
                value={settings.zoomPercent}
                onChange={(e) =>
                  updateSetting("zoomPercent", parseInt(e.target.value, 10))
                }
                className="koma-slider w-full"
              />
            </div>

            {/* Page Gap Slider (Long strip) */}
            <div className="space-y-1.5">
              <div className="flex items-center justify-between text-xs">
                <span className="font-mono text-slate-400">Page Gap</span>
                <span className="font-mono font-bold text-slate-200">
                  {settings.pageGapPx}px
                </span>
              </div>
              <input
                type="range"
                min={0}
                max={40}
                step={2}
                value={settings.pageGapPx}
                onChange={(e) =>
                  updateSetting("pageGapPx", parseInt(e.target.value, 10))
                }
                className="koma-slider w-full"
              />
            </div>

            {/* Brightness */}
            <div className="space-y-1.5">
              <div className="flex items-center justify-between text-xs">
                <span className="font-mono text-slate-400">Brightness</span>
                <span className="font-mono font-bold text-slate-200">
                  {settings.brightness}%
                </span>
              </div>
              <input
                type="range"
                min={40}
                max={120}
                step={5}
                value={settings.brightness}
                onChange={(e) =>
                  updateSetting("brightness", parseInt(e.target.value, 10))
                }
                className="koma-slider w-full"
              />
            </div>

            {/* Toggles */}
            <div className="space-y-3 pt-2 border-t border-[#22262e]">
              <label className="flex items-center justify-between cursor-pointer text-xs">
                <span className="text-slate-300">Warm Paper Tint</span>
                <input
                  type="checkbox"
                  checked={settings.warmTint}
                  onChange={(e) => updateSetting("warmTint", e.target.checked)}
                  className="rounded text-[#FF5722] focus:ring-0"
                />
              </label>

              <label className="flex items-center justify-between cursor-pointer text-xs">
                <span className="text-slate-300">Auto-hide Cinema HUD</span>
                <input
                  type="checkbox"
                  checked={settings.autoHideHud}
                  onChange={(e) => updateSetting("autoHideHud", e.target.checked)}
                  className="rounded text-[#FF5722] focus:ring-0"
                />
              </label>

              <label className="flex items-center justify-between cursor-pointer text-xs">
                <span className="text-slate-300">Show Page Number Overlay</span>
                <input
                  type="checkbox"
                  checked={settings.showPageNumberBadge}
                  onChange={(e) =>
                    updateSetting("showPageNumberBadge", e.target.checked)
                  }
                  className="rounded text-[#FF5722] focus:ring-0"
                />
              </label>

              <label className="flex items-center justify-between cursor-pointer text-xs">
                <span className="text-slate-300">Double Spread Cover Offset</span>
                <input
                  type="checkbox"
                  checked={settings.doublePageOffset}
                  onChange={(e) =>
                    updateSetting("doublePageOffset", e.target.checked)
                  }
                  className="rounded text-[#FF5722] focus:ring-0"
                />
              </label>
            </div>
          </div>
        </div>
      )}

      {/* ================= KEYBOARD SHORTCUTS OVERLAY ================= */}
      {shortcutsOverlayOpen && (
        <div
          onClick={() => setShortcutsOverlayOpen(false)}
          className="fixed inset-0 z-50 bg-black/80 backdrop-blur-md flex items-center justify-center p-4 animate-in fade-in"
        >
          <div
            onClick={(e) => e.stopPropagation()}
            className="w-full max-w-lg rounded-2xl bg-[#14171c] border border-[#22262e] p-6 space-y-4 shadow-2xl"
          >
            <div className="flex items-center justify-between border-b border-[#22262e] pb-3">
              <div className="flex items-center gap-2">
                <Keyboard className="w-5 h-5 text-[#FF5722]" />
                <h3 className="text-base font-display font-bold text-white">
                  Cinema Reader Shortcuts
                </h3>
              </div>
              <button
                onClick={() => setShortcutsOverlayOpen(false)}
                className="p-1 rounded text-slate-400 hover:text-white"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <div className="grid grid-cols-2 gap-2 text-xs">
              <div className="p-2 rounded-lg bg-[#1b1f27] border border-[#22262e] flex items-center justify-between">
                <span className="text-slate-400">Page Forward/Back</span>
                <kbd className="font-mono text-white">â† / â†’ or A / D</kbd>
              </div>
              <div className="p-2 rounded-lg bg-[#1b1f27] border border-[#22262e] flex items-center justify-between">
                <span className="text-slate-400">Prev / Next Chapter</span>
                <kbd className="font-mono text-white">[ / ]</kbd>
              </div>
              <div className="p-2 rounded-lg bg-[#1b1f27] border border-[#22262e] flex items-center justify-between">
                <span className="text-slate-400">Cycle Reading Mode</span>
                <kbd className="font-mono text-white">M</kbd>
              </div>
              <div className="p-2 rounded-lg bg-[#1b1f27] border border-[#22262e] flex items-center justify-between">
                <span className="text-slate-400">Toggle RTL â†” LTR</span>
                <kbd className="font-mono text-white">R</kbd>
              </div>
              <div className="p-2 rounded-lg bg-[#1b1f27] border border-[#22262e] flex items-center justify-between">
                <span className="text-slate-400">Cycle Fit Mode</span>
                <kbd className="font-mono text-white">V</kbd>
              </div>
              <div className="p-2 rounded-lg bg-[#1b1f27] border border-[#22262e] flex items-center justify-between">
                <span className="text-slate-400">Toggle Cinema HUD</span>
                <kbd className="font-mono text-white">H</kbd>
              </div>
              <div className="p-2 rounded-lg bg-[#1b1f27] border border-[#22262e] flex items-center justify-between">
                <span className="text-slate-400">Open Settings Drawer</span>
                <kbd className="font-mono text-white">O</kbd>
              </div>
              <div className="p-2 rounded-lg bg-[#1b1f27] border border-[#22262e] flex items-center justify-between">
                <span className="text-slate-400">Toggle Fullscreen</span>
                <kbd className="font-mono text-white">F / F11</kbd>
              </div>
              <div className="p-2 rounded-lg bg-[#1b1f27] border border-[#22262e] flex items-center justify-between">
                <span className="text-slate-400">Spotlight Search</span>
                <kbd className="font-mono text-white">Ctrl+K</kbd>
              </div>
              <div className="p-2 rounded-lg bg-[#1b1f27] border border-[#22262e] flex items-center justify-between">
                <span className="text-slate-400">Exit / Close</span>
                <kbd className="font-mono text-white">Esc</kbd>
              </div>
            </div>

            <p className="text-[11px] text-slate-500 font-mono text-center pt-2">
              Press Esc or click outside to dismiss
            </p>
          </div>
        </div>
      )}
    </div>
  );
}
