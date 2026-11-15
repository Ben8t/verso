# Bundled fonts

Unmodified fonts from Vercel’s [Geist release v1.9.2](https://github.com/vercel/geist-font/releases/tag/v1.9.2), linked from the [official font page](https://vercel.com/font?type=serif).

- Geist Sans: Regular, Bold, Italic, Bold Italic (OpenType).
- Geist Serif: Regular (TrueType; the default serif design).
- Geist Mono: Regular, Medium (OpenType), from the same release. Used for the interface.

Newsreader is the house reading face, from [productiontype/Newsreader](https://github.com/productiontype/Newsreader) at commit `cfcb4f7`, `fonts/static/ttf`: the 16pt optical size in Regular, Italic, Medium, SemiBold, and SemiBold Italic for text, and the 72pt Medium for titles. Its SIL Open Font License is `Newsreader-LICENSE.txt` (the repository’s `OFL.txt`).

Fonts are embedded in the Rust executable and registered with GPUI at startup, without installing fonts on the system. The original SIL Open Font Licenses are included here and copied to the app’s Resources directory.

The Geist files are copied directly from `geist-font-v1.9.2.zip`. `LICENSE.txt` is from the same Git tag. `SHA256SUMS` records the files shipped in this repository.
