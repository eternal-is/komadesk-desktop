import { SOURCE_META, type SourceId } from "../lib/types";

interface SourceBadgeProps {
  sourceId: SourceId;
  size?: "xs" | "sm" | "md";
  showDot?: boolean;
  showName?: boolean;
  className?: string;
}

export function SourceBadge({
  sourceId,
  size = "sm",
  showDot = true,
  showName = false,
  className = "",
}: SourceBadgeProps) {
  const meta = SOURCE_META[sourceId] || SOURCE_META.mangahub;

  const sizeClasses = {
    xs: "px-1.5 py-0.5 text-[10px] gap-1",
    sm: "px-2 py-0.5 text-[11px] gap-1.5",
    md: "px-2.5 py-1 text-xs gap-2",
  };

  return (
    <span
      className={`inline-flex items-center font-mono font-semibold tracking-wider rounded border uppercase shadow-xs transition-colors select-none ${meta.badgeClass} ${sizeClasses[size]} ${className}`}
      title={`${meta.name} (${meta.displayAlias})`}
    >
      {showDot && (
        <span
          className={`w-1.5 h-1.5 rounded-full shrink-0 ${meta.dotClass}`}
        />
      )}
      <span>{showName ? meta.name : meta.badgeCode}</span>
    </span>
  );
}
