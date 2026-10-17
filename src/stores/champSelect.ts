import { create } from "zustand";

interface ChampSelectStore {
  /** The champion key (e.g. 103 for Ahri) hovered or locked in champ select. */
  championKey: number | null;
  setChampionKey: (championKey: number | null) => void;
}

export const useChampSelectStore = create<ChampSelectStore>()((set) => ({
  championKey: null,
  setChampionKey: (championKey) => set({ championKey }),
}));
