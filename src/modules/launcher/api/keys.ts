export const launcherKeys = {
  all: ["launcher"] as const,
  availability: () => [...launcherKeys.all, "availability"] as const,
  gameRunning: () => [...launcherKeys.all, "game-running"] as const,
  session: () => [...launcherKeys.all, "session"] as const,
};
