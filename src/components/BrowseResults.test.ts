import { InfiniteQueryObserver, QueryClient } from "@tanstack/react-query";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, describe, expect, it, vi } from "vitest";
import { topStreamsQuery } from "../lib/browse/browseQueries";
import { invoke } from "../lib/tauri";
import { BrowseResults } from "./BrowseResults";

vi.mock("../lib/tauri", () => ({ invoke: vi.fn() }));
vi.mock("react-i18next", () => ({
  useTranslation: () => ({ t: (key: string) => key }),
}));

const auth = vi.hoisted(() => ({ session: { loggedIn: true }, loading: false }));
vi.mock("../lib/auth/store", () => ({
  useAuthStore: (select: (state: typeof auth) => unknown) => select(auth),
}));

function setup() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  const observer = new InfiniteQueryObserver(client, topStreamsQuery([]));
  const render = () => {
    const query = observer.getCurrentResult();
    const first = query.data?.pages[0]?.data[0];
    return renderToStaticMarkup(
      createElement(BrowseResults, {
        query,
        errorMessage: "Failed",
        emptyMessage: "Empty",
        children: first?.user_name ?? null,
      }),
    );
  };
  return { observer, render, client };
}

const page = { data: [{ id: "1", user_name: "Aurora" }], pagination: { cursor: "next" } };

describe("browse result recovery", () => {
  afterEach(() => {
    auth.session.loggedIn = true;
    vi.resetAllMocks();
  });

  it("distinguishes a rejected IPC string from a successful empty response", async () => {
    const { observer, render, client } = setup();
    vi.mocked(invoke).mockRejectedValueOnce("private IPC error").mockResolvedValueOnce({ data: [] });
    await observer.refetch();
    const failed = render();
    expect(failed).toContain('role="alert"');
    expect(failed).toContain("Failed");
    expect(failed).not.toContain("private IPC error");
    expect(failed).not.toContain("Empty");
    await observer.refetch();
    expect(render()).toContain("Empty");
    expect(render()).not.toContain("retry");
    client.clear();
  });

  it("removes the automatic sentinel on failure but keeps the loaded page and manual retry", async () => {
    const { observer, render, client } = setup();
    vi.mocked(invoke).mockResolvedValueOnce(page).mockRejectedValueOnce("offline");
    await observer.refetch();
    expect(render()).toContain('class="load-more"');
    await observer.fetchNextPage();
    const failed = render();
    expect(failed).toContain("Aurora");
    expect(failed).toContain("retry");
    expect(failed).not.toContain('class="load-more"');
    expect(failed).not.toContain("Empty");
    client.clear();
  });

  it("marks a repeated cursor as incomplete and allows a refresh", async () => {
    const { observer, render, client } = setup();
    vi.mocked(invoke).mockResolvedValue(page);
    await observer.refetch();
    await observer.fetchNextPage();
    expect(render()).toContain("Aurora");
    expect(render()).toContain("retry");
    expect(render()).not.toContain('class="load-more"');
    client.clear();
  });

  it("hides warm results and pagination when signed out", async () => {
    const { observer, render, client } = setup();
    vi.mocked(invoke).mockResolvedValue(page);
    await observer.refetch();
    auth.session.loggedIn = false;
    expect(render()).toContain("browseLoginRequired");
    expect(render()).not.toContain("Aurora");
    expect(render()).not.toContain('class="load-more"');
    client.clear();
  });
});
