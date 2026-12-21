import { unzipSync } from "fflate";

const IMAGE_EXT_RE = /\.(png|jpe?g|webp|gif|avif|bmp)$/i;

function guessMime(name: string): string {
  const lower = name.toLowerCase();
  if (lower.endsWith(".png")) return "image/png";
  if (lower.endsWith(".webp")) return "image/webp";
  if (lower.endsWith(".gif")) return "image/gif";
  if (lower.endsWith(".avif")) return "image/avif";
  if (lower.endsWith(".bmp")) return "image/bmp";
  return "image/jpeg";
}

export interface ParsedLocalChapter {
  title: string;
  pages: string[];
  coverUrl: string;
}

export async function parseLocalFilesToChapter(
  files: FileList | File[]
): Promise<ParsedLocalChapter> {
  const list = Array.from(files);
  if (list.length === 0) {
    throw new Error("No files selected.");
  }

  // Case 1: Single .cbz or .zip archive
  const archive = list.find((f) => /\.(cbz|zip)$/i.test(f.name));
  if (archive) {
    const buf = new Uint8Array(await archive.arrayBuffer());
    const entries = unzipSync(buf);
    const imageNames = Object.keys(entries)
      .filter((name) => !name.startsWith("__MACOSX") && IMAGE_EXT_RE.test(name))
      .sort((a, b) => a.localeCompare(b, undefined, { numeric: true, sensitivity: "base" }));

    if (imageNames.length === 0) {
      throw new Error("No image pages found inside archive.");
    }

    const pages = imageNames.map((name) => {
      const bytes = entries[name];
      const copy = new Uint8Array(bytes.byteLength);
      copy.set(bytes);
      const blob = new Blob([copy.buffer], { type: guessMime(name) });
      return URL.createObjectURL(blob);
    });

    const cleanTitle = archive.name.replace(/\.(cbz|zip)$/i, "").trim() || "Local Chapter";
    return {
      title: cleanTitle,
      pages,
      coverUrl: pages[0],
    };
  }

  // Case 2: Multiple image files
  const images = list
    .filter((f) => IMAGE_EXT_RE.test(f.name) || f.type.startsWith("image/"))
    .sort((a, b) =>
      a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: "base" })
    );

  if (images.length === 0) {
    throw new Error("Please select a .cbz/.zip file or manga page images.");
  }

  const pages = images.map((f) => URL.createObjectURL(f));
  return {
    title: `Local Images (${pages.length} pages)`,
    pages,
    coverUrl: pages[0],
  };
}
