import { AppearanceSettings } from "./types";

function parseHexColor(
  hex: string | undefined,
  fallback: [number, number, number]
): [number, number, number] {
  if (!hex) return fallback;
  const cleaned = hex.trim().replace(/^#/, "");
  if (/^[0-9a-fA-F]{3}$/.test(cleaned)) {
    const r = parseInt(cleaned[0] + cleaned[0], 16);
    const g = parseInt(cleaned[1] + cleaned[1], 16);
    const b = parseInt(cleaned[2] + cleaned[2], 16);
    return [r, g, b];
  }
  if (/^[0-9a-fA-F]{6}$/.test(cleaned)) {
    const r = parseInt(cleaned.slice(0, 2), 16);
    const g = parseInt(cleaned.slice(2, 4), 16);
    const b = parseInt(cleaned.slice(4, 6), 16);
    return [r, g, b];
  }
  return fallback;
}

function relativeLuminance([r, g, b]: [number, number, number]): number {
  return (0.299 * r + 0.587 * g + 0.114 * b) / 255;
}

export function applyAppearanceToDocument(s: AppearanceSettings) {
  const root = document.documentElement;

  // s.opacity = fill ratio:
  //   1.0 -> 0% transparency (100% full opaque fill of chosen theme/color)
  //   0.6 -> 40% transparency (~33% perceptual alpha = gentle translucent tint)
  //   0.0 -> 100% transparency (0% alpha = completely clear, colorless glass)
  const fill = Math.max(0, Math.min(1, s.opacity));
  const effective = fill <= 0 ? 0 : fill >= 1 ? 1 : Math.pow(fill, 2.15);

  const topRatio = 0.88 + 0.12 * fill;
  const alphaTop = Number((effective * topRatio).toFixed(4));
  const alphaBottom = Number(effective.toFixed(4));
  const highlightScale = fill <= 0.005 ? 0 : Math.min(1, fill * 1.35);

  const borderAlpha =
    s.borderStyle === "subtle"
      ? 0.09
      : s.borderStyle === "strong"
      ? 0.34
      : 0.18;

  let isLightSurface = false;

  if (s.theme === "custom") {
    const c1 = parseHexColor(s.customColor1, [59, 130, 246]);
    const isSolid = s.customFillMode === "solid";
    const c2 = isSolid ? c1 : parseHexColor(s.customColor2, [139, 92, 246]);
    const angle = isSolid
      ? 165
      : Math.max(0, Math.min(360, Number(s.customGradientAngle) || 145));

    // For custom solid & gradient, both stops share the exact smooth alpha so solid is 100% flat
    // and gradient blends faithfully between Color 1 and Color 2 across 0%..100% transparency.
    const alphaCustom = Number(effective.toFixed(4));

    root.style.setProperty("--panel-bg-angle", `${angle}deg`);
    root.style.setProperty(
      "--panel-bg-top",
      `rgba(${c1[0]}, ${c1[1]}, ${c1[2]}, ${alphaCustom})`
    );
    root.style.setProperty(
      "--panel-bg-bottom",
      `rgba(${c2[0]}, ${c2[1]}, ${c2[2]}, ${alphaCustom})`
    );

    const avgLum = isSolid
      ? relativeLuminance(c1)
      : (relativeLuminance(c1) + relativeLuminance(c2)) / 2;

    if (s.customTextMode === "dark") {
      isLightSurface = true;
    } else if (s.customTextMode === "light") {
      isLightSurface = false;
    } else {
      isLightSurface = avgLum > 0.62 && fill >= 0.35;
    }

    if (isLightSurface) {
      const lightBorderAlpha = Number(
        Math.min(0.85, borderAlpha + 0.28 * fill).toFixed(3)
      );
      root.style.setProperty("--glass-border", `rgba(255, 255, 255, ${lightBorderAlpha})`);
      root.style.setProperty(
        "--glass-highlight",
        `rgba(255, 255, 255, ${Number((0.65 * highlightScale).toFixed(3))})`
      );
      root.style.setProperty("--text-primary", "rgba(15, 23, 42, 0.95)");
      root.style.setProperty("--text-secondary", "rgba(30, 41, 59, 0.82)");
      root.style.setProperty("--text-muted", "rgba(51, 65, 85, 0.65)");
      root.style.setProperty("--label-shadow", "0 1px 2px rgba(255, 255, 255, 0.55)");
    } else {
      root.style.setProperty("--glass-border", `rgba(255, 255, 255, ${borderAlpha})`);
      root.style.setProperty(
        "--glass-highlight",
        `rgba(255, 255, 255, ${Number((0.22 * highlightScale).toFixed(3))})`
      );
      root.style.setProperty("--text-primary", "rgba(255, 255, 255, 0.96)");
      root.style.setProperty("--text-secondary", "rgba(238, 240, 246, 0.82)");
      root.style.setProperty("--text-muted", "rgba(216, 220, 230, 0.62)");
      root.style.setProperty("--label-shadow", "0 1px 4px rgba(0, 0, 0, 0.72)");
    }
  } else if (s.theme === "light") {
    root.style.setProperty("--panel-bg-angle", "165deg");
    root.style.setProperty("--panel-bg-top", `rgba(244, 246, 250, ${alphaTop})`);
    root.style.setProperty("--panel-bg-bottom", `rgba(220, 226, 236, ${alphaBottom})`);
    const lightBorderAlpha = Number(
      Math.min(0.85, borderAlpha + 0.32 * fill).toFixed(3)
    );
    root.style.setProperty("--glass-border", `rgba(255, 255, 255, ${lightBorderAlpha})`);
    root.style.setProperty(
      "--glass-highlight",
      `rgba(255, 255, 255, ${Number((0.72 * highlightScale).toFixed(3))})`
    );
    if (fill >= 0.35) {
      isLightSurface = true;
      root.style.setProperty("--text-primary", "rgba(15, 23, 42, 0.95)");
      root.style.setProperty("--text-secondary", "rgba(30, 41, 59, 0.8)");
      root.style.setProperty("--text-muted", "rgba(51, 65, 85, 0.62)");
      root.style.setProperty("--label-shadow", "0 1px 2px rgba(255, 255, 255, 0.65)");
    } else {
      root.style.setProperty("--text-primary", "rgba(255, 255, 255, 0.96)");
      root.style.setProperty("--text-secondary", "rgba(235, 238, 245, 0.82)");
      root.style.setProperty("--text-muted", "rgba(210, 215, 225, 0.62)");
      root.style.setProperty("--label-shadow", "0 1px 4px rgba(0, 0, 0, 0.72)");
    }
  } else if (s.theme === "dark") {
    root.style.setProperty("--panel-bg-angle", "165deg");
    root.style.setProperty("--panel-bg-top", `rgba(30, 30, 36, ${alphaTop})`);
    root.style.setProperty("--panel-bg-bottom", `rgba(16, 16, 20, ${alphaBottom})`);
    root.style.setProperty("--glass-border", `rgba(255, 255, 255, ${borderAlpha})`);
    root.style.setProperty(
      "--glass-highlight",
      `rgba(255, 255, 255, ${Number((0.16 * highlightScale).toFixed(3))})`
    );
    root.style.setProperty("--text-primary", "rgba(255, 255, 255, 0.96)");
    root.style.setProperty("--text-secondary", "rgba(228, 228, 234, 0.78)");
    root.style.setProperty("--text-muted", "rgba(190, 190, 200, 0.56)");
    root.style.setProperty("--label-shadow", "0 1px 4px rgba(0, 0, 0, 0.75)");
  } else if (s.theme === "blue") {
    root.style.setProperty("--panel-bg-angle", "165deg");
    root.style.setProperty("--panel-bg-top", `rgba(36, 52, 82, ${alphaTop})`);
    root.style.setProperty("--panel-bg-bottom", `rgba(20, 30, 50, ${alphaBottom})`);
    root.style.setProperty("--glass-border", `rgba(186, 220, 255, ${borderAlpha})`);
    root.style.setProperty(
      "--glass-highlight",
      `rgba(224, 242, 254, ${Number((0.22 * highlightScale).toFixed(3))})`
    );
    root.style.setProperty("--text-primary", "rgba(255, 255, 255, 0.96)");
    root.style.setProperty("--text-secondary", "rgba(226, 232, 240, 0.8)");
    root.style.setProperty("--text-muted", "rgba(203, 213, 225, 0.58)");
    root.style.setProperty("--label-shadow", "0 1px 4px rgba(0, 0, 0, 0.72)");
  } else {
    // "gray" — neutral modern slate-gray
    root.style.setProperty("--panel-bg-angle", "165deg");
    root.style.setProperty("--panel-bg-top", `rgba(98, 100, 108, ${alphaTop})`);
    root.style.setProperty("--panel-bg-bottom", `rgba(66, 68, 76, ${alphaBottom})`);
    root.style.setProperty("--glass-border", `rgba(255, 255, 255, ${borderAlpha})`);
    root.style.setProperty(
      "--glass-highlight",
      `rgba(255, 255, 255, ${Number((0.24 * highlightScale).toFixed(3))})`
    );
    root.style.setProperty("--text-primary", "rgba(255, 255, 255, 0.96)");
    root.style.setProperty("--text-secondary", "rgba(238, 238, 244, 0.82)");
    root.style.setProperty("--text-muted", "rgba(218, 218, 226, 0.62)");
    root.style.setProperty("--label-shadow", "0 1px 4px rgba(0, 0, 0, 0.72)");
  }

  root.style.setProperty("--radius-lg", `${s.cornerRadius}px`);
  root.style.setProperty("--icon-size", `${s.iconSize}px`);
  root.style.setProperty("--accent", s.accentColor);
  root.style.setProperty("--dot-display", s.showAccentDot ? "block" : "none");

  const fontSize =
    s.fontScale === "small" ? "11.5px" : s.fontScale === "large" ? "14px" : "12.5px";
  const labelSize =
    s.fontScale === "small" ? "10px" : s.fontScale === "large" ? "12.5px" : "11px";
  root.style.setProperty("--font-size-base", fontSize);
  root.style.setProperty("--font-size-label", labelSize);

  const gridCellMin =
    s.gridDensity === "compact" ? "64px" : s.gridDensity === "spacious" ? "92px" : "76px";
  const gridGap =
    s.gridDensity === "compact" ? "4px" : s.gridDensity === "spacious" ? "12px" : "8px";
  root.style.setProperty("--grid-cell-min", gridCellMin);
  root.style.setProperty("--grid-gap", gridGap);

  if (s.headerStyle === "minimal" || fill <= 0.005) {
    root.style.setProperty("--header-bg", "transparent");
    root.style.setProperty(
      "--header-border",
      s.headerStyle === "minimal" ? "transparent" : "rgba(255, 255, 255, 0.05)"
    );
  } else {
    const sheen = Number((0.06 * highlightScale).toFixed(3));
    const divider = isLightSurface
      ? "rgba(15, 23, 42, 0.08)"
      : `rgba(255, 255, 255, ${Number((0.04 + 0.04 * fill).toFixed(3))})`;
    root.style.setProperty(
      "--header-bg",
      `linear-gradient(180deg, rgba(255, 255, 255, ${sheen}) 0%, rgba(255, 255, 255, 0) 100%)`
    );
    root.style.setProperty("--header-border", divider);
  }

  root.dataset.theme = isLightSurface ? "light-solid" : s.theme;
  root.dataset.locked = s.lockLayout ? "true" : "false";

  if (root.dataset.themeReady !== "true") {
    requestAnimationFrame(() => {
      root.dataset.themeReady = "true";
    });
  }
}
