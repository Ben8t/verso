import AppKit

let output = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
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
        context.cgContext.scaleBy(x: CGFloat(pixels) / 1024, y: CGFloat(pixels) / 1024)
        let paper = NSBezierPath(roundedRect: NSRect(x: 72, y: 72, width: 880, height: 880),
            xRadius: 196, yRadius: 196)
        NSColor(white: 0.98, alpha: 1).setFill()
        paper.fill()
        NSColor(white: 0.85, alpha: 1).setStroke()
        paper.lineWidth = 2
        paper.stroke()
        let font = NSFont(name: "Menlo-Bold", size: 560) ?? .monospacedSystemFont(ofSize: 560, weight: .bold)
        let word = NSAttributedString(string: "V", attributes: [.font: font, .foregroundColor: NSColor.black])
        word.draw(at: NSPoint(x: (1024 - word.size().width) / 2, y: 210))
        NSColor(calibratedRed: 0.54, green: 0.48, blue: 0.66, alpha: 1).setStroke()
        let line = NSBezierPath()
        line.move(to: NSPoint(x: 330, y: 284))
        line.line(to: NSPoint(x: 694, y: 284))
        line.lineWidth = 7
        line.stroke()
        for index in 0..<3 {
            let dot = NSBezierPath(ovalIn: NSRect(x: 460 + index * 42, y: 226, width: 20, height: 20))
            dot.lineWidth = 4
            if index == 0 {
                NSColor(calibratedRed: 0.54, green: 0.48, blue: 0.66, alpha: 1).setFill()
                dot.fill()
            } else { dot.stroke() }
        }
        NSGraphicsContext.restoreGraphicsState()
        let suffix = scale == 2 ? "@2x" : ""
        try bitmap.representation(using: .png, properties: [:])!.write(
            to: output.appendingPathComponent("icon_\(size)x\(size)\(suffix).png"))
    }
}
