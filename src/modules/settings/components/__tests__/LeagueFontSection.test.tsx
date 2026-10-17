// @vitest-environment happy-dom
import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { useToast } from "@/components";
import {
  useActiveProfile,
  useAllModWadReports,
  useInstalledMods,
  useLeagueFontSettings,
  useSetLeagueFontSettings,
  useSystemFonts,
} from "@/modules/library/api";
import { usePatcherStatus } from "@/modules/patcher";

import { LeagueFontSection } from "../LeagueFontSection";

vi.mock("@/modules/library/api", () => ({
  useActiveProfile: vi.fn(),
  useLeagueFontSettings: vi.fn(),
  useSystemFonts: vi.fn(),
  useSetLeagueFontSettings: vi.fn(),
  useInstalledMods: vi.fn(),
  useAllModWadReports: vi.fn(),
}));

vi.mock("@/modules/patcher", () => ({
  usePatcherStatus: vi.fn(),
}));

vi.mock("@/components", async (importOriginal) => {
  const original = await importOriginal<Record<string, unknown>>();
  return {
    ...original,
    useToast: vi.fn(),
  };
});

describe("LeagueFontSection", () => {
  const mockToast = {
    success: vi.fn(),
    error: vi.fn(),
    warning: vi.fn(),
  };

  const mockMutateAsync = vi.fn();

  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(useToast).mockReturnValue(mockToast as unknown as ReturnType<typeof useToast>);

    vi.mocked(usePatcherStatus).mockReturnValue({
      data: { running: false, phase: "idle", session: null, changesAfterGame: false },
    } as unknown as ReturnType<typeof usePatcherStatus>);

    vi.mocked(useActiveProfile).mockReturnValue({
      data: { id: "p1", name: "Default" },
    } as unknown as ReturnType<typeof useActiveProfile>);

    vi.mocked(useLeagueFontSettings).mockReturnValue({
      data: { enabled: false, singleFont: null, sizePercent: 100 },
      isLoading: false,
    } as unknown as ReturnType<typeof useLeagueFontSettings>);

    vi.mocked(useSystemFonts).mockReturnValue({
      data: [
        {
          family: "Noto Sans",
          fullName: "Noto Sans Regular",
          style: "Regular",
          weight: 400,
          path: "/fonts/notosans.ttf",
          faceIndex: 0,
          isValid: true,
          issues: [],
        },
        {
          family: "Corrupted Font",
          fullName: "Corrupted Regular",
          style: "Regular",
          weight: 400,
          path: "/fonts/corrupt.ttf",
          faceIndex: 0,
          isValid: false,
          issues: [{ severity: "error", message: "Corrupted bytes" }],
        },
      ],
      isLoading: false,
    } as unknown as ReturnType<typeof useSystemFonts>);

    vi.mocked(useSetLeagueFontSettings).mockReturnValue({
      mutateAsync: mockMutateAsync,
      isPending: false,
    } as unknown as ReturnType<typeof useSetLeagueFontSettings>);

    vi.mocked(useInstalledMods).mockReturnValue({
      data: [],
    } as unknown as ReturnType<typeof useInstalledMods>);

    vi.mocked(useAllModWadReports).mockReturnValue({
      data: {},
    } as unknown as ReturnType<typeof useAllModWadReports>);
  });

  it("renders the toggle switch in disabled state by default", () => {
    render(<LeagueFontSection />);
    expect(screen.getByText("Enable Font Overrides")).toBeInTheDocument();

    const toggle = screen.getByRole("switch");
    expect(toggle).toHaveAttribute("aria-checked", "false");
  });

  it("disables modification elements when the patcher is running", () => {
    vi.mocked(usePatcherStatus).mockReturnValue({
      data: { running: true, phase: "patching", session: null, changesAfterGame: false },
    } as unknown as ReturnType<typeof usePatcherStatus>);

    render(<LeagueFontSection />);

    expect(
      screen.getByText(
        "Font settings are locked while the patcher is running. Stop the patcher to modify or enable overrides.",
      ),
    ).toBeInTheDocument();
    const toggle = screen.getByRole("switch");
    expect(toggle).toHaveAttribute("data-disabled");
  });

  it("attempts to save with a default valid font when enabling overrides without prior choice", async () => {
    render(<LeagueFontSection />);

    const toggle = screen.getByRole("switch");
    fireEvent.click(toggle);

    expect(mockMutateAsync).toHaveBeenCalledTimes(1);
    expect(mockMutateAsync.mock.calls[0][0]).toEqual({
      profileId: "p1",
      fontSettings: {
        enabled: true,
        singleFont: {
          family: "Noto Sans",
          fullName: "Noto Sans Regular",
          style: "Regular",
          weight: 400,
          path: "/fonts/notosans.ttf",
          faceIndex: 0,
        },
        sizePercent: 100,
      },
    });
  });

  it("displays conflict warning when an active mod also overrides the same assets", () => {
    vi.mocked(useLeagueFontSettings).mockReturnValue({
      data: {
        enabled: true,
        singleFont: {
          family: "Noto Sans",
          fullName: "Noto Sans Regular",
          style: "Regular",
          weight: 400,
          path: "/fonts/notosans.ttf",
          faceIndex: 0,
        },
        sizePercent: 100,
      },
      isLoading: false,
    } as unknown as ReturnType<typeof useLeagueFontSettings>);

    vi.mocked(useInstalledMods).mockReturnValue({
      data: [
        {
          id: "m1",
          name: "korean-font-pack",
          displayName: "Korean Font Pack",
          enabled: true,
          tags: ["font"],
        },
      ],
    } as unknown as ReturnType<typeof useInstalledMods>);

    vi.mocked(useAllModWadReports).mockReturnValue({
      data: {
        m1: {
          modId: "m1",
          affectedWads: ["Bootstrap.windows.wad.client"],
        },
      },
    } as unknown as ReturnType<typeof useAllModWadReports>);

    render(<LeagueFontSection />);

    expect(screen.getByText("Potential Font Mod Conflicts Detected")).toBeInTheDocument();
    expect(screen.getByText("Korean Font Pack")).toBeInTheDocument();
  });
});
