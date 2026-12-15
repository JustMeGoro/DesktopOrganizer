import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";

/**
 * Returns `true` when panels are visible on the desktop and `false` when hidden
 * via Desktop Peek, tray toggle, or OS visibility state.
 * Widgets use this to completely suspend polling timers while hidden (0% idle CPU).
 */
export function usePanelActive(): boolean {
  const [pausedByApp, setPausedByApp] = useState(false);
  const [docHidden, setDocHidden] = useState(() =>
    typeof document !== "undefined" ? document.hidden : false
  );

  useEffect(() => {
    const onVis = () => setDocHidden(document.hidden);
    document.addEventListener("visibilitychange", onVis);

    let unlisten: (() => void) | undefined;
    listen<boolean>("panels-paused", (e) => {
      setPausedByApp(Boolean(e.payload));
    })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});

    return () => {
      document.removeEventListener("visibilitychange", onVis);
      if (unlisten) unlisten();
    };
  }, []);

  return !pausedByApp && !docHidden;
}
