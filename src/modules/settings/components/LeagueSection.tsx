import { CrosshairIcon } from "@phosphor-icons/react";

import {
  Button,
  LeagueIcon,
  PathField,
  type PathFieldProps,
  type PathValidity,
  RadioGroup,
  SectionCard,
} from "@/components";
import { usePlatformSupport } from "@/hooks";
import { m } from "@/i18n";
import type { LaunchMode } from "@/lib/tauri";
import { useAutoDetectLeaguePath, useValidateLeaguePath } from "@/modules/settings/api";

import { useLoadedSettings, useUpdateSettings } from "../api";
import { SettingGroup } from "./SettingGroup";
import { SettingRow } from "./SettingRow";
import { SettingSwitch } from "./SettingSwitch";

const LAUNCH_MODES: {
  value: LaunchMode;
  title: () => string;
  description: () => string;
}[] = [
  {
    value: "classic",
    title: m.settings_league_classic_title,
    description: m.settings_league_classic_description,
  },
  {
    value: "modern",
    title: m.settings_league_modern_title,
    description: m.settings_league_modern_description,
  },
];

/** A check that has not run, or failed to run, leaves the input unmarked. */
function pathValidity(valid: boolean | undefined): PathValidity | undefined {
  if (valid === undefined) return undefined;
  return valid ? "valid" : "invalid";
}

/** League installation and launch settings. */
export function LeagueSection() {
  const settings = useLoadedSettings();
  const update = useUpdateSettings();
  const { data: pathIsValid } = useValidateLeaguePath(settings.leaguePath);
  const autoDetect = useAutoDetectLeaguePath();
  const { data: platform } = usePlatformSupport();
  const pathPicker: PathFieldProps =
    platform?.os === "macos"
      ? {
          pick: "file",
          filters: [{ name: m.settings_league_bundle_label(), extensions: ["app"] }],
          value: settings.leaguePath,
          onSelect: selectPath,
        }
      : { pick: "directory", value: settings.leaguePath, onSelect: selectPath };

  function selectPath(path: string) {
    update({ leaguePath: path, firstRunComplete: true });
  }

  function handleAutoDetect() {
    autoDetect.mutate(undefined, {
      onSuccess: (path) => {
        if (path) selectPath(path);
      },
      onError: (error) => console.error("Failed to auto-detect:", error),
    });
  }

  return (
    <SectionCard title={m.settings_league_title()} icon={<LeagueIcon className="size-5" />}>
      <SettingGroup id="general.installation" title={m.settings_league_installation_title()}>
        <SettingRow
          kind="action"
          layout="stacked"
          setting="leaguePath"
          control={
            <PathField
              {...pathPicker}
              aria-label={m.settings_league_path_label()}
              placeholder={m.settings_league_path_placeholder()}
              dialogTitle={m.settings_league_path_dialog_title()}
              validity={pathValidity(pathIsValid)}
              error={pathIsValid === false && m.settings_league_path_hint()}
              actions={
                <Button
                  variant="outline"
                  left={<CrosshairIcon weight="bold" className="size-4" />}
                  loading={autoDetect.isPending}
                  onClick={handleAutoDetect}
                  className="shrink-0"
                >
                  {m.settings_league_detect_action()}
                </Button>
              }
            />
          }
        />
      </SettingGroup>

      <SettingGroup id="general.launching" title={m.settings_league_launching_title()}>
        <SettingRow
          kind="action"
          layout="stacked"
          setting="launchMode"
          description={m.settings_league_launching_description()}
          control={
            <RadioGroup.Root
              value={settings.launchMode}
              onValueChange={(value: unknown) => update({ launchMode: value as LaunchMode })}
            >
              <RadioGroup.Options>
                {LAUNCH_MODES.map((mode) => (
                  <RadioGroup.Card
                    key={mode.value}
                    value={mode.value}
                    title={mode.title()}
                    description={mode.description()}
                  />
                ))}
              </RadioGroup.Options>
            </RadioGroup.Root>
          }
        />

        <SettingRow
          setting="hideRiotClientOnLaunch"
          hint={m.settings_league_hide_client_hint()}
          control={<SettingSwitch setting="hideRiotClientOnLaunch" />}
        />

        <SettingRow
          setting="stopPatcherOnSessionEnd"
          hint={m.settings_league_stop_patcher_hint()}
          control={<SettingSwitch setting="stopPatcherOnSessionEnd" />}
        />
      </SettingGroup>
    </SectionCard>
  );
}
