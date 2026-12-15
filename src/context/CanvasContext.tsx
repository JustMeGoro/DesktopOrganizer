import React, { createContext, useContext } from "react";
import { PanelConfig } from "../types";

export interface CanvasContextValue {
  isSingleCanvas: boolean;
  startPanelDrag: (panel: PanelConfig, e: React.MouseEvent) => void;
  setInteractiveOverlay: (open: boolean) => void;
}

const DEFAULT_CANVAS_CTX: CanvasContextValue = {
  isSingleCanvas: false,
  startPanelDrag: () => {},
  setInteractiveOverlay: () => {},
};

export const CanvasContext = createContext<CanvasContextValue>(DEFAULT_CANVAS_CTX);

export function useCanvas(): CanvasContextValue {
  return useContext(CanvasContext);
}
