// @vitest-environment happy-dom

import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { GameChampion, SkinRemap } from "@/lib/tauri";
import { useChampSelectStore } from "@/stores";
import { commandNames } from "@/test/commandNames";
import { createMockProfile } from "@/test/fixtures";
import { mockInvoke } from "@/test/mocks/tauri";
import { renderWithProviders } from "@/test/utils";

import { SkinRemaps } from "../SkinRemaps";

const MOCK_CHAMPIONS: GameChampion[] = [
  {
    championId: "ahri",
    championKey: 103,
    championName: "Ahri",
    variant: null,
    skins: [
      { skinNumber: 0, skinName: "Default", chromas: [] },
      {
        skinNumber: 27,
        skinName: "Spirit Blossom Ahri",
        chromas: [{ chromaId: 103027, chromaName: "Ruby", colors: ["#ff0000"] }],
      },
    ],
  },
  {
    championId: "graves",
    championKey: 104,
    championName: "Graves",
    variant: null,
    skins: [
      { skinNumber: 0, skinName: "Default", chromas: [] },
      { skinNumber: 3, skinName: "Mafia Graves", chromas: [] },
    ],
  },
];

const MOCK_REMAPS: SkinRemap[] = [
  {
    championId: "ahri",
    championName: "Ahri",
    targetSkinNumber: 27,
    targetSkinName: "Spirit Blossom Ahri",
    targetChromaId: null,
    targetChromaName: null,
  },
];

describe("SkinRemaps", () => {
  let gameRunning = false;

  beforeEach(() => {
    gameRunning = false;
    vi.clearAllMocks();
    useChampSelectStore.setState({ championKey: null });
    mockInvoke.mockImplementation((cmd: string) => {
      switch (cmd) {
        case commandNames.launcher.getGameRunning:
          return Promise.resolve({ ok: true, value: gameRunning });
        case commandNames.launcher.getLaunchAvailability:
          return Promise.resolve({
            ok: true,
            value: {
              canLaunch: true,
              riotClientPath: null,
              riotClientRunning: true,
              leagueRunning: true,
            },
          });
        case commandNames.library.getActiveModProfile:
          return Promise.resolve({
            ok: true,
            value: createMockProfile({ id: "p1", name: "Default" }),
          });
        case commandNames.settings.listGameChampions:
          return Promise.resolve({ ok: true, value: MOCK_CHAMPIONS });
        case commandNames.library.getSkinRemaps:
          return Promise.resolve({ ok: true, value: MOCK_REMAPS });
        case commandNames.library.setSkinRemap:
          return Promise.resolve({
            ok: true,
            value: createMockProfile({ id: "p1", name: "Default" }),
          });
        case commandNames.library.removeSkinRemap:
          return Promise.resolve({
            ok: true,
            value: createMockProfile({ id: "p1", name: "Default" }),
          });
        default:
          return Promise.resolve({ ok: true, value: null });
      }
    });
  });

  it("renders champions and modified indicator", async () => {
    renderWithProviders(<SkinRemaps />);

    expect(await screen.findByText("Ahri")).toBeVisible();
    expect(screen.getByText("Graves")).toBeVisible();
    expect(screen.getByLabelText("Modified")).toBeVisible();
  });

  it("locks remap edits while the game process is running", async () => {
    gameRunning = true;
    renderWithProviders(<SkinRemaps />);

    expect(await screen.findByText("Ahri")).toBeVisible();
    for (const dropdown of screen.getAllByRole("combobox")) {
      expect(dropdown).toBeDisabled();
    }

    expect(screen.getByRole("button", { name: "Reset Ahri" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Reset all" })).toBeDisabled();
  });

  it("unlocks remap edits after the game process exits", async () => {
    gameRunning = true;
    renderWithProviders(<SkinRemaps />);

    expect(await screen.findByText("Ahri")).toBeVisible();
    expect(screen.getAllByRole("combobox")[0]).toBeDisabled();

    gameRunning = false;

    await waitFor(() => expect(screen.getAllByRole("combobox")[0]).not.toBeDisabled(), {
      timeout: 2500,
    });
    expect(screen.getByRole("button", { name: "Reset all" })).not.toBeDisabled();
  });

  it("allows remap edits while only the client is running", async () => {
    renderWithProviders(<SkinRemaps />);

    expect(await screen.findByText("Ahri")).toBeVisible();
    await waitFor(() => {
      expect(screen.getAllByRole("combobox")[0]).not.toBeDisabled();
      expect(screen.getAllByRole("combobox")[1]).not.toBeDisabled();
    });

    expect(screen.getByRole("button", { name: "Reset Ahri" })).not.toBeDisabled();
    expect(screen.getByRole("button", { name: "Reset all" })).not.toBeDisabled();
  });

  it("filters champions by search query", async () => {
    renderWithProviders(<SkinRemaps />);

    expect(await screen.findByText("Ahri")).toBeVisible();
    expect(screen.getByText("Graves")).toBeVisible();

    const searchInput = screen.getByRole("textbox", { name: "Search champions..." });
    await userEvent.type(searchInput, "graves");

    expect(screen.queryByText("Ahri")).toBeNull();
    expect(screen.getByText("Graves")).toBeVisible();
  });

  it("opens reset all confirmation dialog on button click", async () => {
    renderWithProviders(<SkinRemaps />);

    expect(await screen.findByText("Ahri")).toBeVisible();

    const resetAllButton = screen.getByRole("button", { name: "Reset all" });
    await userEvent.click(resetAllButton);

    expect(await screen.findByText("Reset all skin remaps?")).toBeVisible();
    expect(screen.getByText("Are you sure you want to reset all skin remaps?")).toBeVisible();
  });

  it("calls removeSkinRemap when resetting a single champion", async () => {
    renderWithProviders(<SkinRemaps />);

    expect(await screen.findByText("Ahri")).toBeVisible();

    const resetButton = screen.getByRole("button", { name: "Reset Ahri" });
    await userEvent.click(resetButton);

    await waitFor(() => {
      const call = mockInvoke.mock.calls.find(
        ([name]) => name === commandNames.library.removeSkinRemap,
      );
      expect(call).toBeDefined();
      expect(call?.[1]).toMatchObject({ championId: "ahri", profileId: "p1" });
    });
  });

  it("places the champ-select champion in the Selected Champion section at the top", async () => {
    useChampSelectStore.setState({ championKey: 104 });
    renderWithProviders(<SkinRemaps />);

    expect(await screen.findByText("Selected Champion")).toBeVisible();
    expect(screen.getByText("Graves")).toBeVisible();
    expect(screen.getByText("Ahri")).toBeVisible();
    expect(screen.getByText("Selected")).toBeVisible();

    const rows = screen.getAllByText(/Ahri|Graves/);
    expect(rows[0]).toHaveTextContent("Graves");
    expect(rows[1]).toHaveTextContent("Ahri");
  });

  it("renders classic champions in a separate League Classic section", async () => {
    const championsWithClassic: GameChampion[] = [
      {
        championId: "ahri",
        championKey: 103,
        championName: "Ahri",
        variant: null,
        skins: [{ skinNumber: 0, skinName: "Default", chromas: [] }],
      },
      {
        championId: "ahri",
        championKey: 103,
        championName: "Ahri (Classic)",
        variant: "classic",
        skins: [{ skinNumber: 0, skinName: "Default", chromas: [] }],
      },
    ];
    mockInvoke.mockImplementation((cmd: string) => {
      if (cmd === commandNames.settings.listGameChampions) {
        return Promise.resolve({ ok: true, value: championsWithClassic });
      }
      if (cmd === commandNames.library.getSkinRemaps) {
        return Promise.resolve({ ok: true, value: [] });
      }
      return Promise.resolve({ ok: true, value: null });
    });

    renderWithProviders(<SkinRemaps />);

    expect(await screen.findByText("Ahri")).toBeVisible();
    expect(screen.getByText("Ahri (Classic)")).toBeVisible();
    expect(screen.getByText("League Classic")).toBeVisible();
  });
});
