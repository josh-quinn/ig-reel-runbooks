# 6. Plain HTML, CSS and JavaScript, with bundled fonts and icons

Status: accepted (2026-12-24)

Stitch exports static HTML styled with Tailwind from a CDN. The app keeps its measurements but not its code: React,
Next.js and Tailwind change how a page is built, not how it looks, and each would add a Node build step to a one-page
app for one user. Reconsider if the page grows to several screens that share many components.

The page may load nothing from the internet, so these are compiled in, with their licence files in `web/`:

- Inter and Space Grotesk, variable fonts from the Google Fonts repository (SIL Open Font License 1.1), about 1 MB.
- The Material Symbols used by the design, as SVG paths in `web/icons.js` (Apache License 2.0).
