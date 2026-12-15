import React from "react";
import { invoke } from "@tauri-apps/api/core";
import { LayoutDashboard } from "lucide-react";

export const PeekReturnView: React.FC = () => {
  const handleReturn = () => {
    invoke("exit_desktop_peek_cmd").catch(() => {});
  };

  return (
    <button
      type="button"
      className="peek-return-pill"
      onClick={handleReturn}
      title="Skrýt ikony plochy a vrátit panely zpět"
    >
      <span className="peek-return-dot" />
      <LayoutDashboard size={15} />
      <span>Zpět na panely</span>
    </button>
  );
};
