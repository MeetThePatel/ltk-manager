// @vitest-environment happy-dom

import { QueryClientProvider } from "@tanstack/react-query";
import { act, renderHook, waitFor } from "@testing-library/react";
import type { ReactNode } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { usePatcherAuthStore } from "@/stores";
import { commandNames } from "@/test/commandNames";
import { createMockSettings } from "@/test/fixtures";
import { mockInvoke } from "@/test/mocks/tauri";
import { createTestQueryClient } from "@/test/utils";

import { useAutoStartPatcher } from "../useAutoStartPatcher";

const start = vi.fn();

vi.mock("@/modules/library", () => ({
  useGuardedStartPatcher: () => ({ start }),
}));

vi.mock("@/modules/settings", () => ({
  useSettings: () => ({ data: createMockSettings({ alwaysStartPatcher: true }) }),
  useHddWarning: () => async () => {},
}));

function wrapper({ children }: { children: ReactNode }) {
  return <QueryClientProvider client={createTestQueryClient()}>{children}</QueryClientProvider>;
}

describe("useAutoStartPatcher", () => {
  beforeEach(() => {
    start.mockReset();
    usePatcherAuthStore.setState({ status: "unknown" });
    mockInvoke.mockImplementation((command: string) => {
      if (command === commandNames.desktop.getPlatformSupport) {
        return Promise.resolve({ ok: true, value: { os: "macos", patcherAvailable: true } });
      }
      return Promise.resolve({ ok: true, value: null });
    });
  });

  it("waits for macOS authorization before starting once", async () => {
    renderHook(() => useAutoStartPatcher(), { wrapper });
    await waitFor(() => expect(mockInvoke).toHaveBeenCalled());

    act(() => usePatcherAuthStore.getState().setRequesting());
    expect(start).not.toHaveBeenCalled();

    act(() => usePatcherAuthStore.getState().setAuthenticated());
    await waitFor(() => expect(start).toHaveBeenCalledExactlyOnceWith({}));

    act(() => usePatcherAuthStore.getState().setAuthenticated());
    expect(start).toHaveBeenCalledTimes(1);
  });

  it("does not start if macOS authorization is denied", async () => {
    usePatcherAuthStore.getState().setDenied();
    renderHook(() => useAutoStartPatcher(), { wrapper });
    await waitFor(() => expect(mockInvoke).toHaveBeenCalled());

    expect(start).not.toHaveBeenCalled();
  });
});
