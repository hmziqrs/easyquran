/** @type {import("@inlang/paraglide-js").ParaglideVitePluginOptions} */
export const paraglideOptions = {
  project: "./project.inlang",
  outdir: "./src/lib/paraglide",
  strategy: ["url", "baseLocale"],
  emitTsDeclarations: true,
  outputStructure: "message-modules",
};
