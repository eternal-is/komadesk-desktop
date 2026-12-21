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
import { INITIAL_MANGA_CATALOG, INITIAL_SOURCES } from "./data";
import { fetchLiveCatalog } from "./anilist";

const STORAGE_KEYS = {
  LIBRARY: "komadesk_library_v1",
  HISTORY: "komadesk_history_v1",
  SETTINGS: "komadesk_settings_v1",
  SOURCES: "komadesk_sources_v1",
  CUSTOM_MANGA: "komadesk_custom_manga_v1",
  UPDATES: "komadesk_updates_v1",
};

export function getInitialLibrary(): LibraryEntry[] {
  // Pre-seed some library entries so the user has immediate reading states
  const kurogane = INITIAL_MANGA_CATALOG.find(
    (m) => m.externalSlug === "kurogane-rain-protocol"
  )!;
  const abyss = INITIAL_MANGA_CATALOG.find(
    (m) => m.externalSlug === "abyss-gate-sovereign"
  )!;
  const vermilion = INITIAL_MANGA_CATALOG.find(
    (m) => m.externalSlug === "vermilion-forge-chronicles"
  )!;
  const starlight = INITIAL_MANGA_CATALOG.find(
    (m) => m.externalSlug === "starlight-terminus"
  )!;
  const witch = INITIAL_MANGA_CATALOG.find(
    (m) => m.externalSlug === "the-witch-and-the-mercenary.27439"
  )!;

  return [
    {
      id: "lib-kurogane",
      sourceId: "mangahub",
      externalSlug: "kurogane-rain-protocol",
      readingStatus: "reading",
      category: "Seinen",
      favorite: true,
      unreadCount: 4,
      totalChapters: 18,
      addedAt: new Date(Date.now() - 86400000 * 12).toISOString(),
      lastReadAt: new Date(Date.now() - 3600000 * 2).toISOString(),
      manga: kurogane,
      lastProgress: {
        chapterExternalId: "chapter-14",
        chapterLabel: "Ch. 14",
        pageIndex: 2,
        totalPages: 6,
      },
    },
    {
      id: "lib-abyss",
      sourceId: "mangahub",
      externalSlug: "abyss-gate-sovereign",
      readingStatus: "reading",
      category: "Action",
      favorite: true,
      unreadCount: 5,
      totalChapters: 14,
      addedAt: new Date(Date.now() - 86400000 * 8).toISOString(),
      lastReadAt: new Date(Date.now() - 3600000 * 7).toISOString(),
      manga: abyss,
      lastProgress: {
        chapterExternalId: "chapter-10",
        chapterLabel: "Ch. 10",
        pageIndex: 3,
        totalPages: 6,
      },
    },
    {
      id: "lib-vermilion",
      sourceId: "mangahub",
      externalSlug: "vermilion-forge-chronicles",
      readingStatus: "plan_to_read",
      category: "Historical",
      favorite: false,
      unreadCount: 12,
      totalChapters: 12,
      addedAt: new Date(Date.now() - 86400000 * 4).toISOString(),
      lastReadAt: null,
      manga: vermilion,
      lastProgress: null,
    },
    {
      id: "lib-witch",
      sourceId: "mangakatana",
      externalSlug: "the-witch-and-the-mercenary.27439",
      readingStatus: "reading",
      category: "Seinen",
      favorite: true,
      unreadCount: 6,
      totalChapters: 8,
      addedAt: new Date(Date.now() - 86400000 * 15).toISOString(),
      lastReadAt: new Date(Date.now() - 86400000 * 1).toISOString(),
      manga: witch,
      lastProgress: {
        chapterExternalId: "chapter-24",
        chapterLabel: "Ch. 24",
        pageIndex: 4,
        totalPages: 6,
      },
    },
    {
      id: "lib-starlight",
      sourceId: "mangahub",
      externalSlug: "starlight-terminus",
      readingStatus: "completed",
      category: "Sci-Fi",
      favorite: false,
      unreadCount: 0,
      totalChapters: 10,
      addedAt: new Date(Date.now() - 86400000 * 20).toISOString(),
      lastReadAt: new Date(Date.now() - 86400000 * 3).toISOString(),
      manga: starlight,
      lastProgress: {
        chapterExternalId: "chapter-10",
        chapterLabel: "Ch. 10",
        pageIndex: 5,
        totalPages: 6,
      },
    },
  ];
}

export function getInitialHistory(): HistoryEntry[] {
  return [
    {
      id: "hist-1",
      sourceId: "mangahub",
      externalSlug: "kurogane-rain-protocol",
      mangaTitle: "Kurogane: Rain Protocol",
      coverUrl: asset("images/cover-kurogane.png"),
      chapterExternalId: "chapter-14",
      chapterLabel: "Ch. 14",
      chapterTitle: "Monsoon Duel (Part 1)",
      pageIndex: 2,
      totalPages: 6,
      timestamp: Date.now() - 3600000 * 2,
      completed: false,
    },
    {
      id: "hist-2",
      sourceId: "mangahub",
      externalSlug: "abyss-gate-sovereign",
      mangaTitle: "Abyss Gate Sovereign",
      coverUrl: asset("images/cover-abyss.png"),
      chapterExternalId: "chapter-10",
      chapterLabel: "Ch. 10",
      chapterTitle: "Riftwalker's Trial",
      pageIndex: 3,
      totalPages: 6,
      timestamp: Date.now() - 3600000 * 7,
      completed: false,
    },
    {
      id: "hist-3",
      sourceId: "mangakatana",
      externalSlug: "the-witch-and-the-mercenary.27439",
      mangaTitle: "The Witch and the Mercenary",
      coverUrl: asset("images/cover-kurogane.png"),
      chapterExternalId: "chapter-24",
      chapterLabel: "Ch. 24",
      chapterTitle: "The Scent of Ash and Salt",
      pageIndex: 4,
      totalPages: 6,
      timestamp: Date.now() - 86400000 * 1,
      completed: false,
    },
  ];
}

export function getInitialUpdates(): ReleaseUpdate[] {
  return [
    {
      id: "up-1",
      sourceId: "mangahub",
      externalSlug: "kurogane-rain-protocol",
      mangaTitle: "Kurogane: Rain Protocol",
      coverUrl: asset("images/cover-kurogane.png"),
      chapterExternalId: "chapter-18",
      chapterLabel: "Ch. 18",
      chapterTitle: "Dawn Over the Spires",
      timeText: "3 hours ago",
      timestamp: Date.now() - 3600000 * 3,
      isRead: false,
    },
    {
      id: "up-2",
      sourceId: "mangageko",
      externalSlug: "magic-emperor-mg1",
      mangaTitle: "Magic Emperor",
      coverUrl: asset("images/cover-vermilion.png"),
      chapterExternalId: "chapter-945",
      chapterLabel: "Ch. 945",
      chapterTitle: "Grand Strategy Unveiled",
      timeText: "6 hours ago",
      timestamp: Date.now() - 3600000 * 6,
      isRead: false,
    },
    {
      id: "up-3",
      sourceId: "mangakatana",
      externalSlug: "the-witch-and-the-mercenary.27439",
      mangaTitle: "The Witch and the Mercenary",
      coverUrl: asset("images/cover-kurogane.png"),
      chapterExternalId: "chapter-30",
      chapterLabel: "Ch. 30",
      chapterTitle: "Uncharted Horizon",
      timeText: "Yesterday",
      timestamp: Date.now() - 86400000,
      isRead: false,
    },
    {
      id: "up-4",
      sourceId: "mangahub",
      externalSlug: "abyss-gate-sovereign",
      mangaTitle: "Abyss Gate Sovereign",
      coverUrl: asset("images/cover-abyss.png"),
      chapterExternalId: "chapter-14",
      chapterLabel: "Ch. 14",
      chapterTitle: "The Sleeping Warden",
      timeText: "2 days ago",
      timestamp: Date.now() - 86400000 * 2,
      isRead: false,
    },
    {
      id: "up-5",
      sourceId: "mangageko",
      externalSlug: "healing-life-through-camping-in-another-world",
      mangaTitle: "Healing Life Through Camping in Another World",
      coverUrl: asset("images/cover-starlight.png"),
      chapterExternalId: "chapter-124",
      chapterLabel: "Ch. 124",
      chapterTitle: "Sweet Berry Bread with Wood Elves",
      timeText: "3 days ago",
      timestamp: Date.now() - 86400000 * 3,
      isRead: true,
    },
  ];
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
    this.catalog = [...INITIAL_MANGA_CATALOG, ...customManga];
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
        (m) =>
          !INITIAL_MANGA_CATALOG.some(
            (i) => i.sourceId === m.sourceId && i.externalSlug === m.externalSlug
          )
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
