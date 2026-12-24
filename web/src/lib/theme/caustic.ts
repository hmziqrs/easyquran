import { shaderLooks, type ShaderRecipe } from "@hmziqrs/brand-core/shaders/catalog";

import poster from "#lib/assets/caustic/dark-blue.webp";

function darkBlueWater(): ShaderRecipe {
  const base = shaderLooks.find((look) => look.id === "caustic-glass");
  if (!base) throw new Error("brand-core no longer ships the caustic-glass look");
  return {
    ...base,
    a: { ...base.a, scale: 0.42, warp: 0.6, grain: 0, contrast: 1, balance: 0.05 },
    mix: 0,
    grain: 0,
    vignette: 0,
    saturation: 1.05,
    palette: ["#06143d", "#1957d2", "#a9c8ff"],
  };
}

export const CAUSTIC = { recipe: darkBlueWater(), poster } as const;
