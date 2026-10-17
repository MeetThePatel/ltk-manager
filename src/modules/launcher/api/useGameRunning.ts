import { useQuery } from "@tanstack/react-query";

import { launcherQueries } from "./queries";

/** Reads whether the League game process is running, independently of the client. */
export function useGameRunning() {
  return useQuery(launcherQueries.gameRunning());
}
