import AppKit

// Resize the selected artwork into every macOS icon representation. The image
// keeps its composition, with only the standard rounded tile and clear margins.
guard CommandLine.arguments.count == 3 else {
    fatalError("Usage: icon.swift <source.png> <output.iconset>")
}
let sourceURL = URL(fileURLWithPath: CommandLine.arguments[1])
guard let source = NSImage(contentsOf: sourceURL), source.size.width > 0,
      source.size.width == source.size.height else {
    fatalError("App icon source must be a valid square image: \(sourceURL.path)")
}
let output = URL(fileURLWithPath: CommandLine.arguments[2], isDirectory: true)
try FileManager.default.createDirectory(at: output, withIntermediateDirectories: true)
for size in [16, 32, 128, 256, 512] {
    for scale in [1, 2] {
        let pixels = size * scale
        let bitmap = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: pixels, pixelsHigh: pixels,
            bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
            colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
        NSGraphicsContext.saveGraphicsState()
        let context = NSGraphicsContext(bitmapImageRep: bitmap)!
        NSGraphicsContext.current = context
        context.imageInterpolation = .high
        context.cgContext.scaleBy(x: CGFloat(pixels) / 1024, y: CGFloat(pixels) / 1024)
        let tile = NSRect(x: 72, y: 72, width: 880, height: 880)
        NSBezierPath(roundedRect: tile, xRadius: 196, yRadius: 196).addClip()
        // macOS normalizes the tile, so inset the artwork inside its background.
        let background = NSColor(srgbRed: 236.0 / 255, green: 225.0 / 255,
            blue: 219.0 / 255, alpha: 1)
        background.setFill()
        tile.fill()
        let artwork = tile.insetBy(dx: 80, dy: 80)
        source.draw(in: artwork, from: NSRect(origin: .zero, size: source.size),
            operation: .sourceOver, fraction: 1)
        // Blend only the source image's empty outer edge into the warm canvas.
        // This retains the selected artwork and avoids a rectangular seam.
        let feather: CGFloat = 16
        let fade = NSGradient(starting: background, ending: background.withAlphaComponent(0))!
        for (rect, angle) in [
            (NSRect(x: artwork.minX, y: artwork.minY, width: feather, height: artwork.height), CGFloat(0)),
            (NSRect(x: artwork.maxX - feather, y: artwork.minY, width: feather, height: artwork.height), CGFloat(180)),
            (NSRect(x: artwork.minX, y: artwork.minY, width: artwork.width, height: feather), CGFloat(90)),
            (NSRect(x: artwork.minX, y: artwork.maxY - feather, width: artwork.width, height: feather), CGFloat(270)),
        ] {
            fade.draw(in: rect, angle: angle)
        }
        NSGraphicsContext.restoreGraphicsState()
        let suffix = scale == 2 ? "@2x" : ""
        try bitmap.representation(using: .png, properties: [:])!.write(
            to: output.appendingPathComponent("icon_\(size)x\(size)\(suffix).png"))
    }
}
