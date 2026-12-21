import {
  asset,
  type SourceId,
  type ReadingStatus,
  type ReaderSettingsDTO,
  type LibraryEntry,
  type HistoryEntry,
  type ReleaseUpdate,
  type SourceConfig,
  type NormalizedMangaDetail,
  DEFAULT_READER_SETTINGS,
} from "./types";
import { INITIAL_SOURCES } from "./data";
import { fetchLiveCatalog } from "./anilist";

const STORAGE_KEYS = {
  LIBRARY: "komadesk_library_v2",
  HISTORY: "komadesk_history_v2",
  SETTINGS: "komadesk_settings_v2",
  SOURCES: "komadesk_sources_v2",
  CUSTOM_MANGA: "komadesk_custom_manga_v2",
  UPDATES: "komadesk_updates_v2",
};

export function getInitialLibrary(): LibraryEntry[] {
  return [];
}

export function getInitialHistory(): HistoryEntry[] {
  return [];
}

export function getInitialUpdates(): ReleaseUpdate[] {
  return [];
}

// Storage helpers
export function loadFromStorage<T>(key: string, fallback: T): T {
  if (typeof window === "undefined") return fallback;
  try {
    const item = localStorage.getItem(key);
    return item ? JSON.parse(item) : fallback;
  } catch (err) {
    console.warn(`Error loading key ${key} from localStorage:`, err);
    return fallback;
  }
}

export function saveToStorage<T>(key: string, data: T): void {
  if (typeof window === "undefined") return;
  try {
    localStorage.setItem(key, JSON.stringify(data));
  } catch (err) {
    console.warn(`Error saving key ${key} to localStorage:`, err);
  }
}

export class KomaStore {
  private static instance: KomaStore;

  private library: LibraryEntry[] = [];
  private history: HistoryEntry[] = [];
  private settings: ReaderSettingsDTO = DEFAULT_READER_SETTINGS;
  private sources: SourceConfig[] = [];
  private updates: ReleaseUpdate[] = [];
  private catalog: NormalizedMangaDetail[] = [];
  private listeners = new Set<() => void>();
  private liveSynced = false;
  private liveSyncPromise: Promise<NormalizedMangaDetail[]> | null = null;

  private constructor() {
    this.init();
  }

  public static getInstance(): KomaStore {
    if (!KomaStore.instance) {
      KomaStore.instance = new KomaStore();
    }
    return KomaStore.instance;
  }

  private init() {
    this.library = loadFromStorage(STORAGE_KEYS.LIBRARY, getInitialLibrary());
    this.history = loadFromStorage(STORAGE_KEYS.HISTORY, getInitialHistory());
    this.settings = loadFromStorage(STORAGE_KEYS.SETTINGS, DEFAULT_READER_SETTINGS);
    this.sources = loadFromStorage(STORAGE_KEYS.SOURCES, INITIAL_SOURCES);
    this.updates = loadFromStorage(STORAGE_KEYS.UPDATES, getInitialUpdates());

    const customManga = loadFromStorage<NormalizedMangaDetail[]>(
      STORAGE_KEYS.CUSTOM_MANGA,
      []
    );
    this.catalog = [...customManga];
  }

  public subscribe(listener: () => void): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  private notify() {
    this.listeners.forEach((fn) => fn());
  }

  // Getters
  public getCatalog(): NormalizedMangaDetail[] {
    return this.catalog;
  }

  public isLiveSynced(): boolean {
    return this.liveSynced;
  }

  public mergeCatalogItems(items: NormalizedMangaDetail[]): void {
    let changed = false;
    for (const item of items) {
      const idx = this.catalog.findIndex(
        (m) => m.sourceId === item.sourceId && m.externalSlug === item.externalSlug
      );
      if (idx === -1) {
        this.catalog.unshift(item);
        changed = true;
      } else {
        // Preserve any locally imported chapter pages
        const existingChapters = this.catalog[idx].chapters;
        const importedChapters = existingChapters.filter((c) => c.pages && c.pages.length > 0);
        if (importedChapters.length > 0) {
          item.chapters = [
            ...importedChapters,
            ...item.chapters.filter(
              (c) => !importedChapters.some((ic) => ic.externalId === c.externalId)
            ),
          ];
        }
        this.catalog[idx] = item;
        changed = true;
      }
    }
    if (changed) this.notify();
  }

  public async syncLiveCatalog(force = false): Promise<NormalizedMangaDetail[]> {
    if (this.liveSynced && !force) return this.catalog;
    if (this.liveSyncPromise && !force) return this.liveSyncPromise;

    this.liveSyncPromise = (async () => {
      try {
        const liveItems = await fetchLiveCatalog();
        if (liveItems.length > 0) {
          this.mergeCatalogItems(liveItems);
          this.liveSynced = true;
        }
      } catch (e) {
        console.warn("Live AniList catalog sync failed, using fallback catalog:", e);
      } finally {
        this.liveSyncPromise = null;
      }
      return this.catalog;
    })();

    return this.liveSyncPromise;
  }

  public importLocalChapter(
    parsed: { title: string; pages: string[]; coverUrl: string },
    target?: { sourceId: SourceId; externalSlug: string }
  ): { sourceId: SourceId; externalSlug: string; chapterId: string } {
    const chapterId = `local-${Date.now()}`;

    if (target) {
      const manga = this.getManga(target.sourceId, target.externalSlug);
      if (manga) {
        const nextNum =
          manga.chapters.reduce((max, c) => Math.max(max, c.chapterNumber), 0) + 1;
        const newCh = {
          externalId: chapterId,
          sourceUrl: manga.sourceUrl,
          chapterNumber: nextNum,
          chapterLabel: `Ch. ${nextNum}`,
          title: parsed.title,
          scanlator: "Local CBZ / Images",
          publishedText: "Just imported",
          pageCount: parsed.pages.length,
          pages: parsed.pages,
          isRead: false,
          completed: false,
        };
        manga.chapters.unshift(newCh);
        manga.latestChapterText = newCh.chapterLabel;
        manga.latestChapterNum = nextNum;
        this.notify();
        return {
          sourceId: manga.sourceId,
          externalSlug: manga.externalSlug,
          chapterId,
        };
      }
    }

    const slug =
      "local-" +
      parsed.title
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, "-")
        .replace(/^-|-$/g, "")
        .slice(0, 40) +
      "-" +
      (Date.now() % 10000);

    const newManga: NormalizedMangaDetail = {
      sourceId: "mangahub",
      externalSlug: slug,
      sourceUrl: "",
      title: parsed.title,
      altTitles: "Local Archive",
      coverUrl: parsed.coverUrl,
      fallbackCover: asset("images/cover-kurogane.png"),
      author: "Local File",
      artist: "Local File",
      status: "Ongoing",
      format: "Manga",
      genres: ["Local", "CBZ"],
      rating: 9.0,
      year: new Date().getFullYear(),
      liveFetchMode: "cached",
      latestChapterText: "Ch. 1",
      latestChapterNum: 1,
      description: `Imported locally (${parsed.pages.length} pages).`,
      updatedText: "Just now",
      isLive: false,
      chapters: [
        {
          externalId: chapterId,
          sourceUrl: "",
          chapterNumber: 1,
          chapterLabel: "Ch. 1",
          title: parsed.title,
          scanlator: "Local CBZ / Images",
          publishedText: "Just imported",
          pageCount: parsed.pages.length,
          pages: parsed.pages,
          isRead: false,
          completed: false,
        },
      ],
    };

    this.catalog.unshift(newManga);
    this.addToLibrary(newManga, "reading", "Local");
    this.notify();
    return { sourceId: newManga.sourceId, externalSlug: slug, chapterId };
  }

  public getManga(sourceId: SourceId, slug: string): NormalizedMangaDetail | null {
    return (
      this.catalog.find(
        (m) => m.sourceId === sourceId && m.externalSlug === slug
      ) || null
    );
  }

  public getLibrary(): LibraryEntry[] {
    return this.library;
  }

  public getLibraryEntry(sourceId: SourceId, slug: string): LibraryEntry | null {
    return (
      this.library.find(
        (item) => item.sourceId === sourceId && item.externalSlug === slug
      ) || null
    );
  }

  public getHistory(): HistoryEntry[] {
    return this.history;
  }

  public getSettings(): ReaderSettingsDTO {
    return this.settings;
  }

  public getSources(): SourceConfig[] {
    return this.sources;
  }

  public getUpdates(): ReleaseUpdate[] {
    return this.updates;
  }

  // Library Mutations
  public addToLibrary(
    manga: NormalizedMangaDetail,
    status: ReadingStatus = "reading",
    category = "Default"
  ): LibraryEntry {
    const existing = this.getLibraryEntry(manga.sourceId, manga.externalSlug);
    if (existing) {
      existing.readingStatus = status;
      existing.category = category;
      this.saveLibrary();
      this.notify();
      return existing;
    }

    const newEntry: LibraryEntry = {
      id: `lib-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
      sourceId: manga.sourceId,
      externalSlug: manga.externalSlug,
      readingStatus: status,
      category,
      favorite: false,
      unreadCount: manga.chapters.length,
      totalChapters: manga.chapters.length,
      addedAt: new Date().toISOString(),
      lastReadAt: null,
      manga,
      lastProgress: null,
    };

    this.library.unshift(newEntry);
    this.saveLibrary();
    this.notify();
    return newEntry;
  }

  public removeFromLibrary(sourceId: SourceId, slug: string): void {
    this.library = this.library.filter(
      (i) => !(i.sourceId === sourceId && i.externalSlug === slug)
    );
    this.saveLibrary();
    this.notify();
  }

  public updateLibraryStatus(
    sourceId: SourceId,
    slug: string,
    status: ReadingStatus
  ): void {
    const item = this.getLibraryEntry(sourceId, slug);
    if (item) {
      item.readingStatus = status;
      this.saveLibrary();
      this.notify();
    }
  }

  public updateLibraryCategory(
    sourceId: SourceId,
    slug: string,
    category: string
  ): void {
    const item = this.getLibraryEntry(sourceId, slug);
    if (item) {
      item.category = category;
      this.saveLibrary();
      this.notify();
    }
  }

  public toggleFavorite(sourceId: SourceId, slug: string): boolean {
    const item = this.getLibraryEntry(sourceId, slug);
    if (item) {
      item.favorite = !item.favorite;
      this.saveLibrary();
      this.notify();
      return item.favorite;
    }
    return false;
  }

  // Progress and History
  public saveReadingProgress(
    sourceId: SourceId,
    slug: string,
    chapterId: string,
    pageIndex: number,
    totalPages: number,
    completed = false
  ): void {
    const manga = this.getManga(sourceId, slug);
    if (!manga) return;

    const ch = manga.chapters.find((c) => c.externalId === chapterId);
    if (!ch) return;

    ch.isRead = completed || pageIndex >= totalPages - 1;
    ch.pageIndex = pageIndex;
    ch.totalPages = totalPages;
    ch.completed = completed;

    // Update library entry if exists
    const lib = this.getLibraryEntry(sourceId, slug);
    if (lib) {
      lib.lastReadAt = new Date().toISOString();
      lib.lastProgress = {
        chapterExternalId: chapterId,
        chapterLabel: ch.chapterLabel,
        pageIndex,
        totalPages,
      };

      // Recount unread
      const readCount = manga.chapters.filter((c) => c.isRead).length;
      lib.unreadCount = Math.max(0, manga.chapters.length - readCount);
      this.saveLibrary();
    }

    // Update history entry
    const existingHistIdx = this.history.findIndex(
      (h) => h.sourceId === sourceId && h.externalSlug === slug
    );

    const historyItem: HistoryEntry = {
      id: `hist-${Date.now()}`,
      sourceId,
      externalSlug: slug,
      mangaTitle: manga.title,
      coverUrl: manga.coverUrl,
      chapterExternalId: chapterId,
      chapterLabel: ch.chapterLabel,
      chapterTitle: ch.title,
      pageIndex,
      totalPages,
      timestamp: Date.now(),
      completed,
    };

    if (existingHistIdx !== -1) {
      this.history.splice(existingHistIdx, 1);
    }
    this.history.unshift(historyItem);
    this.history = this.history.slice(0, 50); // limit to 50
    this.saveHistory();

    this.notify();
  }

  public markChapterRead(
    sourceId: SourceId,
    slug: string,
    chapterId: string,
    isRead: boolean
  ): void {
    const manga = this.getManga(sourceId, slug);
    if (!manga) return;

    const ch = manga.chapters.find((c) => c.externalId === chapterId);
    if (ch) {
      ch.isRead = isRead;
      if (isRead) {
        ch.completed = true;
      }
    }

    const lib = this.getLibraryEntry(sourceId, slug);
    if (lib) {
      const readCount = manga.chapters.filter((c) => c.isRead).length;
      lib.unreadCount = Math.max(0, manga.chapters.length - readCount);
      this.saveLibrary();
    }

    this.notify();
  }

  public markAllChaptersRead(sourceId: SourceId, slug: string, isRead = true): void {
    const manga = this.getManga(sourceId, slug);
    if (!manga) return;

    manga.chapters.forEach((c) => {
      c.isRead = isRead;
      c.completed = isRead;
    });

    const lib = this.getLibraryEntry(sourceId, slug);
    if (lib) {
      lib.unreadCount = isRead ? 0 : manga.chapters.length;
      this.saveLibrary();
    }

    this.notify();
  }

  public clearHistory(): void {
    this.history = [];
    this.saveHistory();
    this.notify();
  }

  public removeHistoryItem(id: string): void {
    this.history = this.history.filter((h) => h.id !== id);
    this.saveHistory();
    this.notify();
  }

  // Settings
  public updateSettings(partial: Partial<ReaderSettingsDTO>): void {
    this.settings = { ...this.settings, ...partial };
    saveToStorage(STORAGE_KEYS.SETTINGS, this.settings);
    this.notify();
  }

  // Sources
  public updateSource(id: SourceId, partial: Partial<SourceConfig>): void {
    const s = this.sources.find((src) => src.id === id);
    if (s) {
      Object.assign(s, partial);
      saveToStorage(STORAGE_KEYS.SOURCES, this.sources);
      this.notify();
    }
  }

  public async pingSources(): Promise<void> {
    // Simulate pinging endpoints with random latency variations around realistic values
    for (const src of this.sources) {
      const base = src.id === "mangahub" ? 140 : src.id === "mangageko" ? 180 : 160;
      const jitter = Math.floor(Math.random() * 40) - 20;
      src.lastLatencyMs = Math.max(65, base + jitter);
      src.status = "online";
      src.lastCheckedAt = "Just now";
    }
    saveToStorage(STORAGE_KEYS.SOURCES, this.sources);
    this.notify();
  }

  // Custom Manga Import
  public addCustomManga(manga: NormalizedMangaDetail): void {
    const existing = this.catalog.find(
      (m) => m.sourceId === manga.sourceId && m.externalSlug === manga.externalSlug
    );
    if (!existing) {
      this.catalog.push(manga);
      const custom = this.catalog.filter(
        (m) => m.liveFetchMode !== "live"
      );
      saveToStorage(STORAGE_KEYS.CUSTOM_MANGA, custom);
      this.notify();
    }
  }

  // Backup and Restore
  public exportBackup(): string {
    const payload = {
      version: "3.0.0",
      timestamp: new Date().toISOString(),
      library: this.library,
      history: this.history,
      settings: this.settings,
      sources: this.sources,
    };
    return JSON.stringify(payload, null, 2);
  }

  public importBackup(jsonString: string): boolean {
    try {
      const parsed: unknown = JSON.parse(jsonString);
      if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
        return false;
      }
      const data = parsed as Record<string, unknown>;
      let importedAny = false;

      if (Array.isArray(data.library)) {
        this.library = data.library as LibraryEntry[];
        this.saveLibrary();
        importedAny = true;
      }
      if (Array.isArray(data.history)) {
        this.history = data.history as HistoryEntry[];
        this.saveHistory();
        importedAny = true;
      }
      if (
        data.settings &&
        typeof data.settings === "object" &&
        !Array.isArray(data.settings)
      ) {
        const raw = data.settings as Record<string, unknown>;
        const safeSettings: ReaderSettingsDTO = { ...DEFAULT_READER_SETTINGS };
        for (const key of Object.keys(DEFAULT_READER_SETTINGS) as (keyof ReaderSettingsDTO)[]) {
          if (key in raw && typeof raw[key] === typeof DEFAULT_READER_SETTINGS[key]) {
            (safeSettings as unknown as Record<string, unknown>)[key] = raw[key];
          }
        }
        this.settings = safeSettings;
        saveToStorage(STORAGE_KEYS.SETTINGS, this.settings);
        importedAny = true;
      }
      if (Array.isArray(data.sources)) {
        this.sources = data.sources as SourceConfig[];
        saveToStorage(STORAGE_KEYS.SOURCES, this.sources);
        importedAny = true;
      }
      if (!importedAny) return false;
      this.notify();
      return true;
    } catch (e) {
      console.error("Failed to import backup:", e);
      return false;
    }
  }

  private saveLibrary() {
    saveToStorage(STORAGE_KEYS.LIBRARY, this.library);
  }

  private saveHistory() {
    saveToStorage(STORAGE_KEYS.HISTORY, this.history);
  }
}

export const komaStore = KomaStore.getInstance();
