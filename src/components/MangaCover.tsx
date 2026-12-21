import { useEffect, useState } from "react";
import { BookOpen } from "lucide-react";
import { asset } from "../lib/types";

interface MangaCoverProps {
  coverUrl: string;
  fallbackCover?: string;
  title: string;
  className?: string;
  aspectRatio?: "2/3" | "3/4" | "square";
  size?: "sm" | "md" | "lg" | "xl";
}

export function MangaCover({
  coverUrl,
  fallbackCover = asset("images/cover-kurogane.png"),
  title,
  className = "",
  aspectRatio = "2/3",
}: MangaCoverProps) {
  const [src, setSrc] = useState(coverUrl || fallbackCover);
  const [hasError, setHasError] = useState(false);

  useEffect(() => {
    setSrc(coverUrl || fallbackCover);
    setHasError(false);
  }, [coverUrl, fallbackCover]);

  const handleError = () => {
    if (!hasError) {
      setHasError(true);
      setSrc(fallbackCover);
    }
  };

  const aspectClass =
    aspectRatio === "2/3"
      ? "aspect-[2/3]"
      : aspectRatio === "3/4"
      ? "aspect-[3/4]"
      : "aspect-square";

  return (
    <div
      className={`relative overflow-hidden rounded-lg bg-[#14171c] border border-[#22262e] shadow-md group ${aspectClass} ${className}`}
    >
      <img
        src={src}
        alt={title}
        loading="lazy"
        onError={handleError}
        className="w-full h-full object-cover transition-transform duration-300 group-hover:scale-105"
      />
      {/* Subtle inner dark gradient for text contrast */}
      <div className="absolute inset-0 bg-gradient-to-t from-black/75 via-transparent to-transparent opacity-60 group-hover:opacity-40 transition-opacity" />

      {/* Fallback Icon if broken */}
      {hasError && (
        <div className="absolute bottom-2 right-2 p-1 rounded bg-black/60 text-slate-400">
          <BookOpen className="w-3.5 h-3.5" />
        </div>
      )}
    </div>
  );
}
