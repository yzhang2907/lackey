// Keeps the interface on the scale in src/app.css: spacing, font sizes, radii,
// heights and colours come from its variables. A size that belongs to a picture
// or a drawn part is allowed with a disable comment that says why.
const px = "/(^|[\\s(,])-?\\.?\\d[\\d.]*(px|rem|em)\\b/";

/** @type {import("stylelint").Config} */
export default {
  reportNeedlessDisables: true,
  rules: {
    "declaration-property-value-disallowed-list": {
      "/^(margin|padding)/": [px],
      "/^(gap|row-gap|column-gap)$/": [px],
      "/^border(-\\w+)*-radius$/": [px],
      "font-size": [px],
      height: [px, "/\\dvh/"],
    },
    "color-no-hex": true,
    "color-named": "never",
    "function-disallowed-list": ["rgb", "rgba", "hsl", "hsla", "oklch", "color-mix"],
    "no-duplicate-selectors": true,
    "declaration-block-no-duplicate-properties": true,
    "property-no-unknown": true,
  },
  overrides: [
    { files: ["src/**/*.svelte"], customSyntax: "postcss-html" },
    {
      files: ["src/app.css"],
      rules: {
        "color-no-hex": null,
        "function-disallowed-list": null,
        "no-duplicate-selectors": null,
      },
    },
    {
      // Drawn over any wallpaper in its own window, which does not load app.css.
      files: ["src/components/HaloWheel.svelte"],
      rules: {
        "declaration-property-value-disallowed-list": null,
        "color-no-hex": null,
        "function-disallowed-list": null,
      },
    },
  ],
};
