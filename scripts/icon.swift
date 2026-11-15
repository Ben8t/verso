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
        // The source includes a white surround. Crop to its rounded tile and
        // clip it to the standard macOS icon silhouette with transparent margins.
        let inset = source.size.width * 0.065
        let crop = NSRect(x: inset, y: inset,
            width: source.size.width - inset * 2, height: source.size.height - inset * 2)
        source.draw(in: tile, from: crop, operation: .sourceOver, fraction: 1)
        NSGraphicsContext.restoreGraphicsState()
        let suffix = scale == 2 ? "@2x" : ""
        try bitmap.representation(using: .png, properties: [:])!.write(
            to: output.appendingPathComponent("icon_\(size)x\(size)\(suffix).png"))
    }
}
