import { beforeEach, describe, expect, it } from "vitest";

import { useChampSelectStore } from "../champSelect";

describe("useChampSelectStore", () => {
  beforeEach(() => {
    useChampSelectStore.setState({ championKey: null });
  });

  it("defaults to null", () => {
    expect(useChampSelectStore.getState().championKey).toBeNull();
  });

  it("updates the selected champion key", () => {
    useChampSelectStore.getState().setChampionKey(103);
    expect(useChampSelectStore.getState().championKey).toBe(103);

    useChampSelectStore.getState().setChampionKey(null);
    expect(useChampSelectStore.getState().championKey).toBeNull();
  });
});
