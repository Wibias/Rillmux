import { useEffect } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { useAuthStore } from "../lib/auth/store";
import { topGamesQuery, topStreamsQuery } from "../lib/browse/browseQueries";
import { useSettingsStore } from "../lib/settings/store";

/** Keeps session restore and browse prefetching available without loading route UI. */
export function AuthBootstrap({ children }: { children: React.ReactNode }) {
  const refreshSession = useAuthStore((s) => s.refreshSession);
  const session = useAuthStore((s) => s.session);
  const hydrated = useSettingsStore((s) => s.hydrated);
  const languages = useSettingsStore((s) => s.settings.streaming.streamLanguages);
  const queryClient = useQueryClient();

  useEffect(() => {
    void refreshSession();
  }, [refreshSession]);

  useEffect(() => {
    if (session?.loggedIn) void queryClient.prefetchInfiniteQuery(topGamesQuery);
  }, [session?.loggedIn, queryClient]);

  useEffect(() => {
    if (!session?.loggedIn || !hydrated) return;
    void queryClient.prefetchInfiniteQuery(topStreamsQuery(languages));
  }, [session?.loggedIn, hydrated, languages, queryClient]);

  return children;
}
