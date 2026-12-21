#!/usr/bin/env swift
import AppKit
import CoreGraphics
import Foundation

// Renders a crisp macOS squircle icon for Hush: warm alabaster paper + subtle layered editorial lines + terracotta mark.
func renderIcon(size: CGFloat) -> NSImage {
    let image = NSImage(size: NSSize(width: size, height: size))
    image.lockFocus()
    guard let ctx = NSGraphicsContext.current?.cgContext else {
        image.unlockFocus()
        return image
    }

    ctx.setAllowsAntialiasing(true)
    ctx.setShouldAntialias(true)

    let inset = size * 0.08
    let rect = CGRect(x: inset, y: inset, width: size - inset * 2, height: size - inset * 2)
    let radius = rect.width * 0.225

    // Soft ambient shadow
    ctx.saveGState()
    ctx.setShadow(
        offset: CGSize(width: 0, height: -size * 0.02),
        blur: size * 0.04,
        color: NSColor(srgbRed: 0.12, green: 0.1, blue: 0.08, alpha: 0.25).cgColor
    )

    let squircle = CGPath(roundedRect: rect, cornerWidth: radius, cornerHeight: radius, transform: nil)
    ctx.addPath(squircle)
    ctx.setFillColor(NSColor(srgbRed: 0.98, green: 0.968, blue: 0.945, alpha: 1.0).cgColor)
    ctx.fillPath()
    ctx.restoreGState()

    // Subtle warm paper vertical gradient inside squircle
    ctx.saveGState()
    ctx.addPath(squircle)
    ctx.clip()
    let colors = [
        NSColor(srgbRed: 0.988, green: 0.978, blue: 0.960, alpha: 1.0).cgColor,
        NSColor(srgbRed: 0.945, green: 0.922, blue: 0.885, alpha: 1.0).cgColor
    ] as CFArray
    if let gradient = CGGradient(colorsSpace: CGColorSpaceCreateDeviceRGB(), colors: colors, locations: [0, 1]) {
        ctx.drawLinearGradient(
            gradient,
            start: CGPoint(x: rect.midX, y: rect.maxY),
            end: CGPoint(x: rect.midX, y: rect.minY),
            options: []
        )
    }

    // Subtle inner hairline border
    ctx.addPath(squircle)
    ctx.setStrokeColor(NSColor(srgbRed: 0.86, green: 0.82, blue: 0.76, alpha: 0.9).cgColor)
    ctx.setLineWidth(max(1.0, size * 0.012))
    ctx.strokePath()

    // Minimalist editorial "h" / page motif: three quiet horizontal ink bars + terracotta caret dot
    let inkDark = NSColor(srgbRed: 0.16, green: 0.145, blue: 0.13, alpha: 0.92).cgColor
    let inkSoft = NSColor(srgbRed: 0.45, green: 0.41, blue: 0.36, alpha: 0.42).cgColor
    let terracotta = NSColor(srgbRed: 0.722, green: 0.361, blue: 0.220, alpha: 1.0).cgColor

    let leftX = rect.minX + rect.width * 0.23
    let barH = rect.height * 0.052

    // Heading stroke
    let bar1 = CGRect(x: leftX, y: rect.minY + rect.height * 0.62, width: rect.width * 0.42, height: barH * 1.15)
    ctx.addPath(CGPath(roundedRect: bar1, cornerWidth: bar1.height / 2, cornerHeight: bar1.height / 2, transform: nil))
    ctx.setFillColor(inkDark)
    ctx.fillPath()

    // Body line 1
    let bar2 = CGRect(x: leftX, y: rect.minY + rect.height * 0.47, width: rect.width * 0.54, height: barH * 0.85)
    ctx.addPath(CGPath(roundedRect: bar2, cornerWidth: bar2.height / 2, cornerHeight: bar2.height / 2, transform: nil))
    ctx.setFillColor(inkSoft)
    ctx.fillPath()

    // Body line 2
    let bar3 = CGRect(x: leftX, y: rect.minY + rect.height * 0.34, width: rect.width * 0.36, height: barH * 0.85)
    ctx.addPath(CGPath(roundedRect: bar3, cornerWidth: bar3.height / 2, cornerHeight: bar3.height / 2, transform: nil))
    ctx.setFillColor(inkSoft)
    ctx.fillPath()

    // Terracotta editorial caret dot at end of line 2
    let dotDiameter = rect.width * 0.095
    let dotRect = CGRect(
        x: bar3.maxX + rect.width * 0.055,
        y: bar3.midY - dotDiameter / 2,
        width: dotDiameter,
        height: dotDiameter
    )
    ctx.setFillColor(terracotta)
    ctx.fillEllipse(in: dotRect)

    ctx.restoreGState()
    image.unlockFocus()
    return image
}

let outputDir = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : "dist/Hush.iconset"
let fm = FileManager.default
try fm.createDirectory(atPath: outputDir, withIntermediateDirectories: true)

let specs: [(String, CGFloat)] = [
    ("icon_16x16.png", 16),
    ("icon_16x16@2x.png", 32),
    ("icon_32x32.png", 32),
    ("icon_32x32@2x.png", 64),
    ("icon_128x128.png", 128),
    ("icon_128x128@2x.png", 256),
    ("icon_256x256.png", 256),
    ("icon_256x256@2x.png", 512),
    ("icon_512x512.png", 512),
    ("icon_512x512@2x.png", 1024)
]

for (name, px) in specs {
    let img = renderIcon(size: px)
    guard let tiff = img.tiffRepresentation,
          let rep = NSBitmapImageRep(data: tiff) else { continue }
    rep.size = NSSize(width: px, height: px)
    guard let png = rep.representation(using: .png, properties: [:]) else { continue }
    let outURL = URL(fileURLWithPath: outputDir).appendingPathComponent(name)
    try png.write(to: outURL)
}
print("Generated iconset at \(outputDir)")
