import { ArrowCounterClockwiseIcon } from "@phosphor-icons/react";
import { useMemo } from "react";

import { IconButton, Select, Tooltip } from "@/components";
import { m } from "@/i18n";
import type { GameChampion, SkinRemap } from "@/lib/tauri";

export interface ChampionGridProps {
  champions: GameChampion[];
  remapByChampion: Map<string, SkinRemap>;
  champSelectChampionKey?: number | null;
  disabled: boolean;
  saving: boolean;
  removing: boolean;
  onTargetSkinChange: (champion: GameChampion, value: string | null) => void;
  onTargetChromaChange: (
    champion: GameChampion,
    remap: SkinRemap | undefined,
    value: string | null,
  ) => void;
  onReset: (champion: GameChampion) => void;
}

export function ChampionGrid({
  champions,
  remapByChampion,
  champSelectChampionKey,
  disabled,
  saving,
  removing,
  onTargetSkinChange,
  onTargetChromaChange,
  onReset,
}: ChampionGridProps) {
  const selectedChampions = useMemo(() => {
    if (champSelectChampionKey == null) return [];
    return champions.filter((c) => c.championKey === champSelectChampionKey);
  }, [champions, champSelectChampionKey]);

  const regularChampions = useMemo(() => {
    return champions.filter(
      (c) =>
        c.variant !== "classic" &&
        (champSelectChampionKey == null || c.championKey !== champSelectChampionKey),
    );
  }, [champions, champSelectChampionKey]);

  const classicChampions = useMemo(() => {
    return champions.filter(
      (c) =>
        c.variant === "classic" &&
        (champSelectChampionKey == null || c.championKey !== champSelectChampionKey),
    );
  }, [champions, champSelectChampionKey]);

  if (champions.length === 0) {
    return (
      <div className="flex h-full min-h-48 items-center justify-center">
        <p className="text-sm text-surface-400">{m.skin_remaps_no_match_title()}</p>
      </div>
    );
  }

  return (
    <div className="min-h-0 flex-1 overflow-y-auto px-8 py-4 lg:px-10">
      <div className="flex flex-col gap-6">
        {selectedChampions.length > 0 && (
          <section className="flex flex-col gap-2.5">
            <div className="flex items-center gap-2">
              <span className="size-2 animate-pulse rounded-full bg-accent-400" />
              <h2 className="text-fine font-semibold tracking-wider text-accent-400 uppercase select-none">
                {m.skin_remaps_selected_champion_heading()}
              </h2>
            </div>
            <div className="grid grid-cols-1 gap-x-10 gap-y-2.5 rounded-lg border border-accent-500/25 bg-accent-500/5 p-3.5 lg:grid-cols-2">
              {selectedChampions.map((champion) => (
                <ChampionRow
                  key={
                    champion.variant
                      ? `${champion.championId}-${champion.variant}`
                      : champion.championId
                  }
                  champion={champion}
                  remap={remapByChampion.get(champion.championId)}
                  isChampSelect
                  disabled={disabled}
                  saving={saving}
                  removing={removing}
                  onTargetSkinChange={onTargetSkinChange}
                  onTargetChromaChange={onTargetChromaChange}
                  onReset={onReset}
                />
              ))}
            </div>
          </section>
        )}

        {regularChampions.length > 0 && (
          <section className="flex flex-col gap-2.5">
            {selectedChampions.length > 0 && (
              <h2 className="text-fine font-semibold tracking-wider text-surface-400 uppercase select-none">
                {m.skin_remaps_regular_champions_heading()}
              </h2>
            )}
            <div className="grid grid-cols-1 gap-x-10 gap-y-2.5 lg:grid-cols-2">
              {regularChampions.map((champion) => (
                <ChampionRow
                  key={
                    champion.variant
                      ? `${champion.championId}-${champion.variant}`
                      : champion.championId
                  }
                  champion={champion}
                  remap={remapByChampion.get(champion.championId)}
                  disabled={disabled}
                  saving={saving}
                  removing={removing}
                  onTargetSkinChange={onTargetSkinChange}
                  onTargetChromaChange={onTargetChromaChange}
                  onReset={onReset}
                />
              ))}
            </div>
          </section>
        )}

        {classicChampions.length > 0 && (
          <section className="flex flex-col gap-2.5 border-t border-surface-700/60 pt-4">
            <div className="flex items-center gap-2">
              <h2 className="text-fine font-semibold tracking-wider text-surface-400 uppercase select-none">
                {m.skin_remaps_classic_champions_heading()}
              </h2>
              <span className="rounded bg-surface-700 px-1.5 py-0.5 text-fine text-surface-300">
                {classicChampions.length}
              </span>
            </div>
            <div className="grid grid-cols-1 gap-x-10 gap-y-2.5 lg:grid-cols-2">
              {classicChampions.map((champion) => (
                <ChampionRow
                  key={
                    champion.variant
                      ? `${champion.championId}-${champion.variant}`
                      : champion.championId
                  }
                  champion={champion}
                  remap={remapByChampion.get(champion.championId)}
                  disabled={disabled}
                  saving={saving}
                  removing={removing}
                  onTargetSkinChange={onTargetSkinChange}
                  onTargetChromaChange={onTargetChromaChange}
                  onReset={onReset}
                />
              ))}
            </div>
          </section>
        )}
      </div>
    </div>
  );
}

interface ChampionRowProps {
  champion: GameChampion;
  remap?: SkinRemap;
  isChampSelect?: boolean;
  disabled: boolean;
  saving: boolean;
  removing: boolean;
  onTargetSkinChange: (champion: GameChampion, value: string | null) => void;
  onTargetChromaChange: (
    champion: GameChampion,
    remap: SkinRemap | undefined,
    value: string | null,
  ) => void;
  onReset: (champion: GameChampion) => void;
}

function ChampionRow({
  champion,
  remap,
  isChampSelect,
  disabled,
  saving,
  removing,
  onTargetSkinChange,
  onTargetChromaChange,
  onReset,
}: ChampionRowProps) {
  const selectedValue = remap?.targetSkinNumber.toString() ?? "default";
  const skins = champion.skins.filter((skin) => skin.skinNumber !== 0);
  const selectedSkin = skins.find((skin) => skin.skinNumber.toString() === selectedValue);
  const chromas = selectedSkin?.chromas ?? [];
  const selectedChromaValue = remap?.targetChromaId?.toString() ?? "none";
  const selectedLabel =
    remap?.targetSkinName ?? selectedSkin?.skinName ?? m.skin_remaps_default_skin_label();
  const selectedChromaLabel =
    chromas.length === 0
      ? m.skin_remaps_no_chromas_label()
      : (remap?.targetChromaName ??
        chromas.find((chroma) => chroma.chromaId.toString() === selectedChromaValue)?.chromaName ??
        m.skin_remaps_none_chroma_label());
  const modified = !!remap;

  return (
    <div className="grid min-w-0 grid-cols-[minmax(7rem,9rem)_minmax(0,11rem)_minmax(0,10rem)_1.75rem] items-center gap-2.5">
      <div className="flex min-w-0 items-center gap-2">
        <span className="truncate text-sm font-medium text-surface-100">
          {champion.championName}
        </span>
        {isChampSelect && (
          <span className="shrink-0 rounded bg-accent-500/15 px-1 py-0.5 text-meta text-accent-300">
            {m.skin_remaps_selected_badge()}
          </span>
        )}
        {modified && (
          <Tooltip content={m.skin_remaps_modified_label()}>
            <span
              className="size-1.5 shrink-0 rounded-full bg-accent-400"
              aria-label={m.skin_remaps_modified_label()}
            />
          </Tooltip>
        )}
      </div>
      <Select.Root
        value={selectedValue}
        onValueChange={(value) => onTargetSkinChange(champion, value)}
      >
        <Select.Trigger
          disabled={disabled || skins.length === 0 || saving || removing}
          className="h-8 rounded-md px-2.5 py-1 text-xs"
        >
          <Select.Value
            className="min-w-0 truncate"
            placeholder={m.skin_remaps_select_skin_placeholder()}
          >
            {() => selectedLabel}
          </Select.Value>
          <Select.Icon />
        </Select.Trigger>
        <Select.Portal>
          <Select.Positioner>
            <Select.Popup className="w-[var(--anchor-width)]">
              <Select.Item value="default" className="px-2 py-1 text-xs">
                {m.skin_remaps_default_skin_label()}
              </Select.Item>
              {skins.map((skin) => (
                <Select.Item
                  key={skin.skinNumber}
                  value={skin.skinNumber.toString()}
                  className="px-2 py-1 text-xs"
                >
                  {skin.skinName}
                </Select.Item>
              ))}
            </Select.Popup>
          </Select.Positioner>
        </Select.Portal>
      </Select.Root>
      <Select.Root
        value={selectedChromaValue}
        onValueChange={(value) => onTargetChromaChange(champion, remap, value)}
      >
        <Select.Trigger
          disabled={disabled || !remap || chromas.length === 0 || saving || removing}
          className="h-8 rounded-md px-2.5 py-1 text-xs"
        >
          <Select.Value
            className="min-w-0 truncate"
            placeholder={m.skin_remaps_select_chroma_placeholder()}
          >
            {() => selectedChromaLabel}
          </Select.Value>
          <Select.Icon />
        </Select.Trigger>
        <Select.Portal>
          <Select.Positioner>
            <Select.Popup className="w-[var(--anchor-width)]">
              <Select.Item value="none" className="px-2 py-1 text-xs">
                {m.skin_remaps_none_chroma_label()}
              </Select.Item>
              {chromas.map((chroma) => (
                <Select.Item
                  key={chroma.chromaId}
                  value={chroma.chromaId.toString()}
                  className="px-2 py-1 text-xs"
                >
                  {chroma.chromaName}
                </Select.Item>
              ))}
            </Select.Popup>
          </Select.Positioner>
        </Select.Portal>
      </Select.Root>
      <IconButton
        icon={<ArrowCounterClockwiseIcon className="size-3.5" />}
        size="sm"
        variant="ghost"
        aria-label={`Reset ${champion.championName}`}
        disabled={disabled || !modified || removing}
        onClick={() => onReset(champion)}
      />
    </div>
  );
}
