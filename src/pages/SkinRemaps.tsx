import { ArrowCounterClockwiseIcon } from "@phosphor-icons/react";
import { type ReactNode, useMemo, useState } from "react";

import { Button, ConfirmDialog, SearchField, Spinner, useToast } from "@/components";
import { errorSummary, m } from "@/i18n";
import type { AppError, GameChampion, SkinRemap } from "@/lib/tauri";
import { useGameRunning } from "@/modules/launcher";
import {
  useActiveProfile,
  useRemoveSkinRemap,
  useSetSkinRemap,
  useSkinRemaps,
} from "@/modules/library";
import { useGameChampions } from "@/modules/settings";
import { useChampSelectStore } from "@/stores";

import { ChampionGrid } from "./ChampionGrid";

export function SkinRemaps() {
  const toast = useToast();
  const [searchQuery, setSearchQuery] = useState("");
  const [isConfirmOpen, setIsConfirmOpen] = useState(false);

  const { data: activeProfile } = useActiveProfile();
  const { data: gameRunning } = useGameRunning();
  const disabled = !activeProfile || gameRunning !== false;
  const { data: champions = [], isLoading, error } = useGameChampions();
  const { data: remaps = [] } = useSkinRemaps(activeProfile?.id);
  const champSelectChampionKey = useChampSelectStore((s) => s.championKey);
  const setSkinRemap = useSetSkinRemap();
  const removeSkinRemap = useRemoveSkinRemap();

  const remapByChampion = useMemo(() => {
    return new Map((remaps ?? []).map((remap) => [remap.championId, remap]));
  }, [remaps]);

  const filteredChampions = useMemo(() => {
    const query = searchQuery.trim().toLowerCase();
    if (!query) return champions;
    return champions.filter((champion) => champion.championName.toLowerCase().includes(query));
  }, [champions, searchQuery]);

  function saveSkinRemap(
    champion: GameChampion,
    skinNumber: number,
    chromaId: number | null = null,
  ) {
    const skin = champion.skins.find((candidate) => candidate.skinNumber === skinNumber);
    if (!skin || !activeProfile || disabled) return;

    const chroma =
      chromaId == null
        ? null
        : (skin.chromas.find((candidate) => candidate.chromaId === chromaId) ?? null);

    const remap: SkinRemap = {
      championId: champion.championId,
      championName: champion.championName,
      targetSkinNumber: skin.skinNumber,
      targetSkinName: skin.skinName,
      targetChromaId: chroma?.chromaId ?? null,
      targetChromaName: chroma?.chromaName ?? null,
    };

    setSkinRemap.mutate(
      { profileId: activeProfile.id, remap },
      {
        onError: (err) => {
          toast.error(m.skin_remaps_save_failed_title(), errorSummary(err));
        },
      },
    );
  }

  function handleTargetSkinChange(champion: GameChampion, value: string | null) {
    if (value === "default") {
      handleRemoveRemap(champion);
      return;
    }

    const skinNumber = Number(value);
    saveSkinRemap(champion, skinNumber);
  }

  function handleTargetChromaChange(
    champion: GameChampion,
    remap: SkinRemap | undefined,
    value: string | null,
  ) {
    if (!remap) return;
    const chromaId = value === "none" || value == null ? null : Number(value);
    saveSkinRemap(champion, remap.targetSkinNumber, chromaId);
  }

  function handleRemoveRemap(champion: GameChampion) {
    if (!activeProfile || disabled) return;

    removeSkinRemap.mutate(
      { profileId: activeProfile.id, championId: champion.championId },
      {
        onError: (err) => {
          toast.error(m.skin_remaps_remove_failed_title(), errorSummary(err));
        },
      },
    );
  }

  async function handleResetAll() {
    if (!activeProfile || disabled || !remaps || remaps.length === 0) return;

    const results = await Promise.allSettled(
      remaps.map((remap) =>
        removeSkinRemap.mutateAsync({
          profileId: activeProfile.id,
          championId: remap.championId,
        }),
      ),
    );

    setIsConfirmOpen(false);

    if (results.some((result) => result.status === "rejected")) {
      toast.error(m.skin_remaps_reset_all_failed_title());
    } else {
      toast.success(m.skin_remaps_reset_all_success_title());
    }
  }

  return (
    <div data-ui="SkinRemaps" className="flex h-full flex-col">
      <div className="border-b border-surface-600 bg-surface-800/50 px-8 py-3 lg:px-10">
        <div className="mx-auto flex max-w-4xl items-center gap-3">
          <SearchField
            value={searchQuery}
            onChange={setSearchQuery}
            label={m.skin_remaps_search_placeholder()}
            clearLabel={m.skin_remaps_clear_search_action()}
          />
          <Button
            variant="outline"
            size="sm"
            left={<ArrowCounterClockwiseIcon weight="bold" className="size-4" />}
            loading={removeSkinRemap.isPending}
            disabled={disabled || remaps.length === 0}
            onClick={() => setIsConfirmOpen(true)}
            className="shrink-0"
          >
            {m.skin_remaps_reset_all_action()}
          </Button>
        </div>
      </div>

      <SkinRemapsContent
        isLoading={isLoading}
        error={error}
        champions={champions}
        filteredChampions={filteredChampions}
        remapByChampion={remapByChampion}
        champSelectChampionKey={champSelectChampionKey}
        disabled={disabled}
        saving={setSkinRemap.isPending}
        removing={removeSkinRemap.isPending}
        onTargetSkinChange={handleTargetSkinChange}
        onTargetChromaChange={handleTargetChromaChange}
        onReset={handleRemoveRemap}
      />

      <ConfirmDialog
        open={isConfirmOpen}
        onClose={() => setIsConfirmOpen(false)}
        title={m.skin_remaps_reset_all_title()}
        heading={m.skin_remaps_reset_all_heading()}
        description={m.skin_remaps_reset_all_description()}
        confirmLabel={m.skin_remaps_reset_all_action()}
        tone="danger"
        pending={removeSkinRemap.isPending}
        onConfirm={handleResetAll}
      />
    </div>
  );
}

function CenteredState({ children }: { children?: ReactNode }) {
  return <div className="flex flex-1 items-center justify-center p-6">{children}</div>;
}

interface SkinRemapsContentProps {
  isLoading: boolean;
  error: AppError | null;
  champions: GameChampion[];
  filteredChampions: GameChampion[];
  remapByChampion: Map<string, SkinRemap>;
  champSelectChampionKey: number | null;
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

function SkinRemapsContent({
  isLoading,
  error,
  champions,
  filteredChampions,
  remapByChampion,
  champSelectChampionKey,
  disabled,
  saving,
  removing,
  onTargetSkinChange,
  onTargetChromaChange,
  onReset,
}: SkinRemapsContentProps) {
  if (isLoading) {
    return (
      <CenteredState>
        <Spinner size={32} />
      </CenteredState>
    );
  }

  if (error) {
    return (
      <CenteredState>
        <p className="text-status-danger text-sm">{errorSummary(error)}</p>
      </CenteredState>
    );
  }

  if (champions.length === 0) {
    return (
      <CenteredState>
        <p className="text-sm text-surface-400">{m.skin_remaps_empty_title()}</p>
      </CenteredState>
    );
  }

  return (
    <ChampionGrid
      champions={filteredChampions}
      remapByChampion={remapByChampion}
      champSelectChampionKey={champSelectChampionKey}
      disabled={disabled}
      saving={saving}
      removing={removing}
      onTargetSkinChange={onTargetSkinChange}
      onTargetChromaChange={onTargetChromaChange}
      onReset={onReset}
    />
  );
}
