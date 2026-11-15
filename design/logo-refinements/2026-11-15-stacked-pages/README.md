# Verso — refined stacked-page mark

The three-page stack and branching cut are retained, with more controlled proportions and simpler vector construction.

## Refinements

- Consistent 30° page edges and matching curvature across the stack.
- Equal 8-unit page gaps and 9-unit lower page bands on a 256-unit canvas.
- Smoother branch junction and a rounded stem terminal.
- Optical centering with comfortable clear space.
- Four filled paths, transparent cutouts, and `currentColor`; no masks, clip paths, strokes, IDs, or external assets.

## Files

- [Editable master SVG](verso-mark.svg)
- [Transparent 1024px PNG](verso-mark.png)
- [Original versus refined comparison](comparison.png)
- [Light preview](preview.png)
- [Inverse preview](preview-inverse.png)
- PNG exports at 16, 24, 32, 64, 128, and 256px.
- [Original supplied SVG](original.svg), preserved as a reference.

The SVG defaults to the original warm charcoal, `#24201a`. When used inline, recolor it through CSS:

```css
svg.logo {
  width: 32px;
  height: 32px;
  color: #24201a;
}
```

The mark was refined as native SVG geometry and rendered for inspection at large and small sizes. No generated bitmap is embedded in the SVG.
