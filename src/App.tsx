import React, { Suspense, lazy } from "react";

const DesktopCanvas = lazy(() =>
  import("./components/DesktopCanvas").then((m) => ({ default: m.DesktopCanvas }))
);
const SettingsView = lazy(() =>
  import("./components/SettingsView").then((m) => ({ default: m.SettingsView }))
);

export const App: React.FC = () => {
  const params = new URLSearchParams(window.location.search);
  const view = params.get("view");

  if (view === "settings") {
    return (
      <Suspense fallback={null}>
        <SettingsView />
      </Suspense>
    );
  }

  return (
    <Suspense fallback={null}>
      <DesktopCanvas />
    </Suspense>
  );
};

export default App;
