import { create } from "zustand";

export type PatcherAuthStatus = "unknown" | "requesting" | "authenticated" | "denied";

interface PatcherAuthStore {
  status: PatcherAuthStatus;
  setRequesting: () => void;
  setAuthenticated: () => void;
  setDenied: () => void;
}

/** Manages macOS process patcher privilege elevation status across the shell. */
export const usePatcherAuthStore = create<PatcherAuthStore>((set) => ({
  status: "unknown",
  setRequesting: () => set({ status: "requesting" }),
  setAuthenticated: () => set({ status: "authenticated" }),
  setDenied: () => set({ status: "denied" }),
}));
