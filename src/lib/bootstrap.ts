import { db } from "@/db";
import {
  sources,
  manga,
  chapters,
  libraryItems,
  readingProgress,
  readingHistory,
  readerSettings,
} from "@/db/schema";
import { eq, and, sql } from "drizzle-orm";
import { SEED_SOURCES, SEED_MANGA } from "./seed-data";

const globalForSeed = globalThis as typeof globalThis & {
  __komadeskSeededPromise?: Promise<void>;
};

async function runSeed(): Promise<void> {
  // 1. Seed sources idempotently
  for (const src of SEED_SOURCES) {
    await db
      .insert(sources)
      .values({
        ...src,
        lastCheckedAt: new Date(),
        updatedAt: new Date(),
      })
      .onConflictDoNothing({ target: sources.id });
  }

  // 2. Seed global reader settings (id = 1)
  await db
    .insert(readerSettings)
    .values({ id: 1 })
    .onConflictDoNothing({ target: readerSettings.id });

  // 3. Check if manga table already has rows — only seed starter library once
  const countRes = await db
    .select({ count: sql<number>`count(*)::int` })
    .from(manga);
  const existingCount = countRes[0]?.count ?? 0;
  if (existingCount > 0) {
    return;
  }

  const now = Date.now();

  for (const item of SEED_MANGA) {
    const [insertedManga] = await db
      .insert(manga)
      .values({
        sourceId: item.sourceId,
        externalSlug: item.externalSlug,
        sourceUrl: item.sourceUrl,
        title: item.title,
        altTitles: item.altTitles,
        author: item.author,
        artist: item.artist,
        description: item.description,
        coverUrl: item.coverUrl,
        fallbackCover: item.fallbackCover,
        status: item.status,
        format: item.format,
        genres: item.genres,
        rating: item.rating,
        year: item.year,
        latestChapterText: item.latestChapterText,
        latestChapterNum: item.latestChapterNum,
        isLiveSynced: false,
        isShowcase: item.isShowcase,
        cachedAt: new Date(),
        updatedAt: new Date(),
      })
      .onConflictDoNothing()
      .returning();

    const mangaRow =
      insertedManga ??
      (
        await db
          .select()
          .from(manga)
          .where(
            and(
              eq(manga.sourceId, item.sourceId),
              eq(manga.externalSlug, item.externalSlug)
            )
          )
          .limit(1)
      )[0];

    if (!mangaRow) continue;

    const readUpTo = item.inLibrary?.readUpTo ?? 0;
    const insertedChapterMap = new Map<number, typeof chapters.$inferSelect>();

    for (const ch of item.chapters) {
      const isRead = readUpTo > 0 && ch.chapterNumber <= readUpTo;
      const pubDate = new Date(now - ch.daysAgo * 24 * 60 * 60 * 1000);
      const [chRow] = await db
        .insert(chapters)
        .values({
          mangaId: mangaRow.id,
          externalId: ch.externalId,
          sourceUrl: ch.sourceUrl,
          chapterNumber: ch.chapterNumber,
          chapterLabel: ch.chapterLabel,
          title: ch.title,
          scanlator: ch.scanlator,
          publishedText: ch.publishedText,
          publishedAt: pubDate,
          pageCount: ch.pages ? ch.pages.length : 0,
          pagesCache: ch.pages ?? null,
          isRead,
          readAt: isRead ? new Date(now - (ch.daysAgo + 1) * 3600 * 1000) : null,
        })
        .onConflictDoNothing()
        .returning();

      if (chRow) {
        insertedChapterMap.set(ch.chapterNumber, chRow);
      }
    }

    if (item.inLibrary) {
      const totalCh = item.chapters.length;
      const unread = item.chapters.filter(
        (c) => !(readUpTo > 0 && c.chapterNumber <= readUpTo)
      ).length;
      const lastReadAt = item.inLibrary.inProgressChapter
        ? new Date(now - item.inLibrary.inProgressChapter.hoursAgo * 3600 * 1000)
        : readUpTo > 0
          ? new Date(now - 26 * 3600 * 1000)
          : null;

      await db
        .insert(libraryItems)
        .values({
          mangaId: mangaRow.id,
          readingStatus: item.inLibrary.readingStatus,
          category: item.inLibrary.category,
          favorite: Boolean(item.inLibrary.favorite),
          unreadCount: unread,
          totalChapters: totalCh,
          addedAt: new Date(now - 3 * 24 * 3600 * 1000),
          lastReadAt,
          lastCheckedAt: new Date(),
        })
        .onConflictDoNothing({ target: libraryItems.mangaId });

      if (item.inLibrary.inProgressChapter) {
        const prog = item.inLibrary.inProgressChapter;
        const chRow = insertedChapterMap.get(prog.chapterNumber);
        if (chRow) {
          const progDate = new Date(now - prog.hoursAgo * 3600 * 1000);
          await db
            .insert(readingProgress)
            .values({
              mangaId: mangaRow.id,
              chapterId: chRow.id,
              pageIndex: prog.pageIndex,
              totalPages: prog.totalPages,
              scrollRatio: prog.pageIndex / Math.max(1, prog.totalPages - 1),
              completed: false,
              updatedAt: progDate,
            })
            .onConflictDoNothing({ target: readingProgress.chapterId });

          await db.insert(readingHistory).values({
            mangaId: mangaRow.id,
            chapterId: chRow.id,
            chapterExternalId: chRow.externalId,
            chapterLabel: chRow.chapterLabel,
            chapterTitle: chRow.title,
            pageIndex: prog.pageIndex,
            totalPages: prog.totalPages,
            readAt: progDate,
          });
        }
      } else if (item.inLibrary.readingStatus === "completed") {
        const lastCh = insertedChapterMap.get(item.latestChapterNum);
        if (lastCh) {
          const pastDate = new Date(now - 28 * 3600 * 1000);
          await db
            .insert(readingProgress)
            .values({
              mangaId: mangaRow.id,
              chapterId: lastCh.id,
              pageIndex: Math.max(0, (lastCh.pageCount || 6) - 1),
              totalPages: lastCh.pageCount || 6,
              scrollRatio: 1,
              completed: true,
              updatedAt: pastDate,
            })
            .onConflictDoNothing({ target: readingProgress.chapterId });

          await db.insert(readingHistory).values({
            mangaId: mangaRow.id,
            chapterId: lastCh.id,
            chapterExternalId: lastCh.externalId,
            chapterLabel: lastCh.chapterLabel,
            chapterTitle: lastCh.title,
            pageIndex: Math.max(0, (lastCh.pageCount || 6) - 1),
            totalPages: lastCh.pageCount || 6,
            readAt: pastDate,
          });
        }
      }
    }
  }
}

export async function ensureSeeded(): Promise<void> {
  if (!globalForSeed.__komadeskSeededPromise) {
    globalForSeed.__komadeskSeededPromise = runSeed().catch((err) => {
      globalForSeed.__komadeskSeededPromise = undefined;
      throw err;
    });
  }
  await globalForSeed.__komadeskSeededPromise;
}

export async function recalculateLibraryUnread(mangaId: number): Promise<void> {
  const counts = await db
    .select({
      total: sql<number>`count(*)::int`,
      unread: sql<number>`count(*) filter (where ${chapters.isRead} = false)::int`,
    })
    .from(chapters)
    .where(eq(chapters.mangaId, mangaId));

  const total = counts[0]?.total ?? 0;
  const unread = counts[0]?.unread ?? 0;

  await db
    .update(libraryItems)
    .set({
      totalChapters: total,
      unreadCount: unread,
    })
    .where(eq(libraryItems.mangaId, mangaId));
}
