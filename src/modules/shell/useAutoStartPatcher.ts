import { useEffect, useRef } from "react";

import { usePlatformSupport } from "@/hooks";
import { useGuardedStartPatcher } from "@/modules/library";
import { useHddWarning, useSettings } from "@/modules/settings";
import { usePatcherAuthStore } from "@/stores";

export function useAutoStartPatcher() {
  const { data: settings } = useSettings();
  const { data: platform } = usePlatformSupport();
  const authStatus = usePatcherAuthStore((s) => s.status);
  const { start: guardedStart } = useGuardedStartPatcher();
  const maybeShowHddWarning = useHddWarning();

  const guardedStartRef = useRef(guardedStart);
  guardedStartRef.current = guardedStart;

  const maybeShowHddWarningRef = useRef(maybeShowHddWarning);
  maybeShowHddWarningRef.current = maybeShowHddWarning;

  const hasStarted = useRef(false);

  useEffect(() => {
    if (hasStarted.current || !settings?.alwaysStartPatcher || !platform?.patcherAvailable) return;
    if (platform.os === "macos" && authStatus !== "authenticated") return;

    hasStarted.current = true;

    (async () => {
      await maybeShowHddWarningRef.current();
      await guardedStartRef.current({});
    })();
  }, [settings?.alwaysStartPatcher, platform, authStatus]);
}
