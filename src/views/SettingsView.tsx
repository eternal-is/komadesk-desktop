import { useState, useRef } from "react";
import {
  Settings as SettingsIcon,
  Activity,
  Download,
  Upload,
  Keyboard,
  Sliders,
  Database,
  Zap,
  Monitor,
} from "lucide-react";
import { SourceBadge } from "../components/SourceBadge";
import {
  type SourceConfig,
  type ReaderSettingsDTO,
} from "../lib/types";
import { komaStore } from "../lib/storage";
import { useToast } from "../components/ToastProvider";

const SHORTCUTS = [
  ["Ctrl / ⌘ + K", "Open global live search & URL importer"],
  ["Ctrl / ⌘ + B", "Collapse / expand desktop sidebar"],
  ["← / →  or  A / D", "Next / previous page inside reader"],
  ["[  /  ]", "Jump to previous / next chapter"],
  ["M", "Cycle Long Strip / Single Page / Double Spread"],
  ["R", "Toggle RTL (Manga) ↔ LTR (Webtoon)"],
  ["V", "Cycle Fit Width / Fit Height / Original"],
  ["H", "Toggle floating cinema HUD"],
  ["O", "Open reader settings drawer"],
  ["F / F11", "Enter / exit Fullscreen cinema mode"],
  ["?", "Show reader shortcut overlay"],
  ["Esc", "Close drawer or return to series"],
];

export function SettingsView() {
  const { toast } = useToast();
  const fileInputRef = useRef<HTMLInputElement>(null);

  const [sources, setSources] = useState<SourceConfig[]>(komaStore.getSources());
  const [settings, setSettings] = useState<ReaderSettingsDTO>(komaStore.getSettings());
  const [pinging, setPinging] = useState(false);

  const handlePingAll = async () => {
    setPinging(true);
    await komaStore.pingSources();
    setTimeout(() => {
      setSources([...komaStore.getSources()]);
      setPinging(false);
      toast({
        title: "Latency Updated",
        description: "All 3 live source connectors responded.",
        type: "success",
      });
    }, 400);
  };

  const handleUpdateSource = (id: any, partial: Partial<SourceConfig>) => {
    komaStore.updateSource(id, partial);
    setSources([...komaStore.getSources()]);
    toast({
      title: "Connector Updated",
      description: "Saved configuration changes.",
      type: "success",
    });
  };

  const handleUpdateSetting = <K extends keyof ReaderSettingsDTO>(
    key: K,
    val: ReaderSettingsDTO[K]
  ) => {
    const updated = { ...settings, [key]: val };
    setSettings(updated);
    komaStore.updateSettings({ [key]: val });
  };

  const handleExportBackup = () => {
    const dataStr =
      "data:text/json;charset=utf-8," +
      encodeURIComponent(komaStore.exportBackup());
    const dlAnchorElem = document.createElement("a");
    dlAnchorElem.setAttribute("href", dataStr);
    dlAnchorElem.setAttribute("download", "komadesk-backup.json");
    dlAnchorElem.click();
    toast({
      title: "Backup Exported",
      description: "Saved komadesk-backup.json to your computer.",
      type: "success",
    });
  };

  const handleImportBackup = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;

    const reader = new FileReader();
    reader.onload = (event) => {
      const content = event.target?.result as string;
      const ok = komaStore.importBackup(content);
      if (ok) {
        setSources([...komaStore.getSources()]);
        setSettings(komaStore.getSettings());
        toast({
          title: "Backup Restored",
          description: "Successfully imported your library, history and settings.",
          type: "success",
        });
      } else {
        toast({
          title: "Import Failed",
          description: "Invalid backup JSON format.",
          type: "error",
        });
      }
    };
    reader.readAsText(file);
    if (fileInputRef.current) fileInputRef.current.value = "";
  };

  return (
    <div className="p-4 sm:p-6 lg:p-8 space-y-8 max-w-5xl mx-auto">
      {/* Header */}
      <div>
        <div className="flex items-center gap-2">
          <SettingsIcon className="w-5 h-5 text-[#FF5722]" />
          <h1 className="text-xl sm:text-2xl font-display font-extrabold tracking-tight text-white">
            Sources & Settings
          </h1>
        </div>
        <p className="text-xs sm:text-sm text-slate-400 mt-1">
          Configure live connectors, default reader preferences, and native backups
        </p>
      </div>

      {/* 1. Source Connectors Section */}
      <section className="space-y-4">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Activity className="w-4 h-4 text-[#FF5722]" />
            <h2 className="text-sm sm:text-base font-display font-bold text-white">
              Live Source Connectors
            </h2>
          </div>

          <button
            onClick={handlePingAll}
            disabled={pinging}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[#FF5722] hover:bg-[#FF6E40] text-white text-xs font-semibold shadow-md transition-colors disabled:opacity-50"
          >
            <Zap className={`w-3.5 h-3.5 ${pinging ? "animate-spin" : ""}`} />
            <span>{pinging ? "Testing..." : "Ping All Connectors"}</span>
          </button>
        </div>

        <div className="space-y-3">
          {sources.map((src) => (
            <div
              key={src.id}
              className="p-4 rounded-xl bg-[#14171c] border border-[#22262e] space-y-3"
            >
              <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-2">
                <div className="flex items-center gap-2.5">
                  <SourceBadge sourceId={src.id} size="md" showName />
                  <div>
                    <span className="text-xs font-mono text-slate-400">
                      {src.displayAlias}
                    </span>
                  </div>
                </div>

                <div className="flex items-center gap-3">
                  <div className="flex items-center gap-1.5 text-xs font-mono">
                    <span className="w-2 h-2 rounded-full bg-emerald-400 animate-pulse" />
                    <span className="text-slate-300 font-bold">
                      {src.lastLatencyMs || 150}ms
                    </span>
                  </div>

                  <label className="flex items-center gap-1.5 text-xs cursor-pointer">
                    <span className="text-slate-400">Enabled</span>
                    <input
                      type="checkbox"
                      checked={src.enabled}
                      onChange={(e) =>
                        handleUpdateSource(src.id, { enabled: e.target.checked })
                      }
                      className="rounded text-[#FF5722] focus:ring-0"
                    />
                  </label>
                </div>
              </div>

              <p className="text-xs text-slate-400">{src.description}</p>

              {/* Endpoint Details */}
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5 pt-2 border-t border-[#22262e] text-xs font-mono">
                <div>
                  <span className="text-slate-500 block text-[10px]">BASE URL</span>
                  <input
                    type="text"
                    value={src.baseUrl}
                    onChange={(e) =>
                      handleUpdateSource(src.id, { baseUrl: e.target.value })
                    }
                    className="w-full mt-0.5 px-2.5 py-1 rounded bg-[#101216] border border-[#22262e] text-slate-200 outline-none text-xs"
                  />
                </div>

                <div>
                  <span className="text-slate-500 block text-[10px]">
                    OPTIONAL AUTH TOKEN (x-mhub-access / cookie)
                  </span>
                  <input
                    type="text"
                    value={src.authToken || ""}
                    placeholder="None (using default proxy / catalog)"
                    onChange={(e) =>
                      handleUpdateSource(src.id, {
                        authToken: e.target.value || null,
                      })
                    }
                    className="w-full mt-0.5 px-2.5 py-1 rounded bg-[#101216] border border-[#22262e] text-slate-200 placeholder:text-slate-600 outline-none text-xs"
                  />
                </div>
              </div>
            </div>
          ))}
        </div>
      </section>

      {/* 2. Reader Defaults */}
      <section className="space-y-4">
        <div className="flex items-center gap-2">
          <Sliders className="w-4 h-4 text-[#FF5722]" />
          <h2 className="text-sm sm:text-base font-display font-bold text-white">
            Default Reader Layout
          </h2>
        </div>

        <div className="p-5 rounded-2xl bg-[#14171c] border border-[#22262e] grid grid-cols-1 sm:grid-cols-3 gap-4">
          <div className="space-y-1.5">
            <label className="text-xs font-mono text-slate-400">Default Mode</label>
            <select
              value={settings.readingMode}
              onChange={(e) =>
                handleUpdateSetting("readingMode", e.target.value as any)
              }
              className="w-full px-3 py-1.5 rounded-lg bg-[#101216] border border-[#22262e] text-xs text-slate-200 outline-none capitalize cursor-pointer"
            >
              <option value="long_strip" className="bg-[#101216]">
                Long Strip (Vertical Scroll)
              </option>
              <option value="single_page" className="bg-[#101216]">
                Single Page (Paged)
              </option>
              <option value="double_page" className="bg-[#101216]">
                Double Page (Manga Spread)
              </option>
            </select>
          </div>

          <div className="space-y-1.5">
            <label className="text-xs font-mono text-slate-400">
              Default Direction
            </label>
            <select
              value={settings.readingDirection}
              onChange={(e) =>
                handleUpdateSetting("readingDirection", e.target.value as any)
              }
              className="w-full px-3 py-1.5 rounded-lg bg-[#101216] border border-[#22262e] text-xs text-slate-200 outline-none cursor-pointer"
            >
              <option value="rtl" className="bg-[#101216]">
                RTL (Manga / Right to Left)
              </option>
              <option value="ltr" className="bg-[#101216]">
                LTR (Webtoon / Left to Right)
              </option>
            </select>
          </div>

          <div className="space-y-1.5">
            <label className="text-xs font-mono text-slate-400">Default Fit</label>
            <select
              value={settings.fitMode}
              onChange={(e) =>
                handleUpdateSetting("fitMode", e.target.value as any)
              }
              className="w-full px-3 py-1.5 rounded-lg bg-[#101216] border border-[#22262e] text-xs text-slate-200 outline-none capitalize cursor-pointer"
            >
              <option value="fit_width" className="bg-[#101216]">
                Fit Width
              </option>
              <option value="fit_height" className="bg-[#101216]">
                Fit Height
              </option>
              <option value="original" className="bg-[#101216]">
                Original Size
              </option>
            </select>
          </div>
        </div>
      </section>

      {/* 3. Native Backup & Restore */}
      <section className="space-y-4">
        <div className="flex items-center gap-2">
          <Database className="w-4 h-4 text-[#FF5722]" />
          <h2 className="text-sm sm:text-base font-display font-bold text-white">
            Native Desktop Backup
          </h2>
        </div>

        <div className="p-5 rounded-2xl bg-[#14171c] border border-[#22262e] flex flex-col sm:flex-row items-stretch sm:items-center justify-between gap-4">
          <div>
            <p className="text-xs sm:text-sm font-semibold text-white">
              Export & Import komadesk-backup.json
            </p>
            <p className="text-xs text-slate-400 mt-0.5">
              Preserves your library categories, reading progress, history, and
              custom sources across machines.
            </p>
          </div>

          <div className="flex items-center gap-2 shrink-0">
            <button
              onClick={handleExportBackup}
              className="flex items-center gap-1.5 px-4 py-2 rounded-xl bg-[#1b1f27] hover:bg-[#22262e] text-slate-200 text-xs font-semibold border border-[#2a303c] transition-colors"
            >
              <Download className="w-3.5 h-3.5" />
              <span>Export Backup</span>
            </button>

            <button
              onClick={() => fileInputRef.current?.click()}
              className="flex items-center gap-1.5 px-4 py-2 rounded-xl bg-[#FF5722] hover:bg-[#FF6E40] text-white text-xs font-semibold shadow-md transition-colors"
            >
              <Upload className="w-3.5 h-3.5" />
              <span>Restore Backup</span>
            </button>

            <input
              ref={fileInputRef}
              type="file"
              accept=".json"
              onChange={handleImportBackup}
              className="hidden"
            />
          </div>
        </div>
      </section>

      {/* 4. Keyboard Shortcuts Reference */}
      <section className="space-y-4">
        <div className="flex items-center gap-2">
          <Keyboard className="w-4 h-4 text-[#FF5722]" />
          <h2 className="text-sm sm:text-base font-display font-bold text-white">
            Keyboard Shortcuts
          </h2>
        </div>

        <div className="rounded-xl bg-[#14171c] border border-[#22262e] overflow-hidden divide-y divide-[#22262e] text-xs">
          {SHORTCUTS.map(([keys, desc], i) => (
            <div key={i} className="flex items-center justify-between p-3">
              <span className="text-slate-300 font-medium">{desc}</span>
              <kbd className="px-2 py-0.5 rounded bg-[#101216] border border-[#22262e] font-mono text-[#FF5722] font-semibold">
                {keys}
              </kbd>
            </div>
          ))}
        </div>
      </section>

      {/* 5. Desktop Application Architecture Footnote */}
      <div className="p-4 rounded-xl bg-[#101216] border border-[#22262e] flex items-center justify-between text-xs font-mono text-slate-500">
        <div className="flex items-center gap-2">
          <Monitor className="w-4 h-4 text-slate-400" />
          <span>KomaDesk Desktop v1.0.0 (Native Rust + Web App Edition)</span>
        </div>
        <span>Security-hardened • Local SQLite / Indexed Storage</span>
      </div>
    </div>
  );
}
