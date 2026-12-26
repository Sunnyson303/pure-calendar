#!/usr/bin/env swift

// 生成 31 张 44×44 的模板日历图标。
// 所有图形只使用不透明黑色 + 透明背景；macOS 菜单栏会按模板图重新着色。
// 用法：swift scripts/gen-date-icons.swift [输出目录]

import AppKit
import CoreGraphics
import CoreText
import Foundation

let canvasSize = 44
let arguments = CommandLine.arguments
let root = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
let outputDirectory = arguments.count > 1
    ? URL(fileURLWithPath: arguments[1], isDirectory: true)
    : root.appendingPathComponent("src-tauri/icons/date", isDirectory: true)

try FileManager.default.createDirectory(
    at: outputDirectory,
    withIntermediateDirectories: true
)

let colorSpace = CGColorSpaceCreateDeviceRGB()
let bitmapInfo = CGImageAlphaInfo.premultipliedLast.rawValue
let black = CGColor(gray: 0, alpha: 1)

func roundedRectPath(_ rect: CGRect, radius: CGFloat) -> CGPath {
    CGPath(
        roundedRect: rect,
        cornerWidth: radius,
        cornerHeight: radius,
        transform: nil
    )
}

func drawGlyphCentered(
    _ text: String,
    in context: CGContext,
    fontSize: CGFloat,
    center: CGPoint
) {
    let font = NSFont.systemFont(ofSize: fontSize, weight: .bold)
    let attributes: [NSAttributedString.Key: Any] = [
        .font: font,
        .foregroundColor: NSColor.black,
    ]
    let attributed = NSAttributedString(string: text, attributes: attributes)
    let line = CTLineCreateWithAttributedString(attributed)
    let glyphBounds = CTLineGetBoundsWithOptions(line, [.useGlyphPathBounds])

    // 用字形轮廓的中点对齐，而不是含行高/下伸留白的文字行框。
    context.textPosition = CGPoint(
        x: center.x - glyphBounds.midX,
        y: center.y - glyphBounds.midY
    )
    CTLineDraw(line, context)
}

func makeDateIcon(day: Int) -> CGImage {
    guard let context = CGContext(
        data: nil,
        width: canvasSize,
        height: canvasSize,
        bitsPerComponent: 8,
        bytesPerRow: 0,
        space: colorSpace,
        bitmapInfo: bitmapInfo
    ) else {
        fatalError("无法创建图标绘图上下文")
    }

    context.clear(CGRect(x: 0, y: 0, width: canvasSize, height: canvasSize))
    context.setAllowsAntialiasing(true)
    context.setShouldAntialias(true)
    context.setFillColor(black)
    context.setStrokeColor(black)

    // 日历外框。
    let bodyRect = CGRect(x: 5.5, y: 4.5, width: 33, height: 34)
    let bodyPath = roundedRectPath(bodyRect, radius: 6)
    context.addPath(bodyPath)
    context.setLineWidth(2.6)
    context.setLineJoin(.round)
    context.strokePath()

    // 顶部实心色块，裁剪在圆角外框内，保留干净的圆角。
    context.saveGState()
    context.addPath(bodyPath)
    context.clip()
    context.fill(CGRect(x: 3, y: 29.5, width: 38, height: 14))
    context.restoreGState()

    // 两个装订环：圆头竖条，上端突出日历顶部 4px。
    for x in [14.5, 29.5] {
        let ring = roundedRectPath(
            CGRect(x: x - 2.1, y: 36.4, width: 4.2, height: 6.4),
            radius: 2.1
        )
        context.addPath(ring)
        context.fillPath()
    }

    // 数字位于顶部色块下方的视觉中心。1–9 用 19pt，10–31 用 16.5pt。
    let label = String(day)
    let fontSize: CGFloat = day < 10 ? 19 : 16.5
    drawGlyphCentered(
        label,
        in: context,
        fontSize: fontSize,
        center: CGPoint(x: 22, y: 16.9)
    )

    return context.makeImage()!
}

func writePNG(_ image: CGImage, to url: URL) {
    guard let destination = CGImageDestinationCreateWithURL(
        url as CFURL,
        "public.png" as CFString,
        1,
        nil
    ) else {
        fatalError("无法创建 PNG 输出: \(url.path)")
    }
    CGImageDestinationAddImage(destination, image, nil)
    guard CGImageDestinationFinalize(destination) else {
        fatalError("写入 PNG 失败: \(url.path)")
    }
}

for day in 1...31 {
    let image = makeDateIcon(day: day)
    let name = String(format: "%02d.png", day)
    writePNG(image, to: outputDirectory.appendingPathComponent(name))
}

print("已生成 31 张 44×44 日期模板图标：\(outputDirectory.path)")
