#!/usr/bin/env swift

// 生成 1024×1024 应用图标母版 src-tauri/icon-source.png。
// 之后执行：cargo tauri icon icon-source.png（在 src-tauri 目录中）。
// 用法：swift scripts/gen-app-icon.swift [输出文件]

import AppKit
import CoreGraphics
import CoreText
import Foundation
import ImageIO

let canvas: CGFloat = 1024
let arguments = CommandLine.arguments
let root = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
let outputURL = arguments.count > 1
    ? URL(fileURLWithPath: arguments[1])
    : root.appendingPathComponent("src-tauri/icon-source.png")

let colorSpace = CGColorSpaceCreateDeviceRGB()
let bitmapInfo = CGImageAlphaInfo.premultipliedLast.rawValue

func color(_ hex: UInt32, alpha: CGFloat = 1) -> CGColor {
    CGColor(
        red: CGFloat((hex >> 16) & 0xff) / 255,
        green: CGFloat((hex >> 8) & 0xff) / 255,
        blue: CGFloat(hex & 0xff) / 255,
        alpha: alpha
    )
}

let ink = color(0x3d2b20)
let cream = color(0xfff8ec)
let creamTop = color(0xfffdf8)
let creamBottom = color(0xfff2dfc3)
let coral = color(0xec6842)
let coralDark = color(0xd94e35)
let coralLight = color(0xffa25a)
let pink = color(0xf6b19b)
let white = color(0xffffff)

// CoreGraphics 原生 y 轴向上；下面用 top-left 坐标描述所有形状。
func r(_ x: CGFloat, _ y: CGFloat, _ width: CGFloat, _ height: CGFloat) -> CGRect {
    CGRect(x: x, y: canvas - y - height, width: width, height: height)
}

func p(_ x: CGFloat, _ y: CGFloat) -> CGPoint {
    CGPoint(x: x, y: canvas - y)
}

func roundedPath(_ rect: CGRect, _ radius: CGFloat) -> CGPath {
    CGPath(roundedRect: rect, cornerWidth: radius, cornerHeight: radius, transform: nil)
}

func path(_ points: [CGPoint]) -> CGPath {
    let result = CGMutablePath()
    guard let first = points.first else { return result }
    result.move(to: first)
    for point in points.dropFirst() {
        result.addLine(to: point)
    }
    result.closeSubpath()
    return result
}

func drawCenteredText(
    _ text: String,
    in context: CGContext,
    font: NSFont,
    color: CGColor,
    center: CGPoint
) {
    let attributes: [NSAttributedString.Key: Any] = [
        .font: font,
        .foregroundColor: NSColor(cgColor: color) ?? NSColor.black,
    ]
    let line = CTLineCreateWithAttributedString(
        NSAttributedString(string: text, attributes: attributes)
    )
    let bounds = CTLineGetBoundsWithOptions(line, [.useGlyphPathBounds])
    context.textPosition = CGPoint(
        x: center.x - bounds.midX,
        y: center.y - bounds.midY
    )
    CTLineDraw(line, context)
}

func drawPaw(in context: CGContext, center: CGPoint, scale: CGFloat, fill: CGColor) {
    context.setFillColor(fill)
    // 掌心
    let padRect = CGRect(
        x: center.x - 42 * scale,
        y: center.y - 28 * scale,
        width: 84 * scale,
        height: 62 * scale
    )
    context.fillEllipse(in: padRect)
    // 四个脚趾
    let toes: [(CGFloat, CGFloat, CGFloat, CGFloat)] = [
        (-55, 14, 24, 34),
        (-20, 32, 24, 38),
        (20, 32, 24, 38),
        (55, 14, 24, 34),
    ]
    for (dx, dy, width, height) in toes {
        let rect = CGRect(
            x: center.x + dx * scale - width * scale / 2,
            y: center.y + dy * scale,
            width: width * scale,
            height: height * scale
        )
        context.fillEllipse(in: rect)
    }
}

guard let context = CGContext(
    data: nil,
    width: Int(canvas),
    height: Int(canvas),
    bitsPerComponent: 8,
    bytesPerRow: 0,
    space: colorSpace,
    bitmapInfo: bitmapInfo
) else {
    fatalError("无法创建应用图标绘图上下文")
}

context.setAllowsAntialiasing(true)
context.setShouldAntialias(true)
context.clear(CGRect(x: 0, y: 0, width: canvas, height: canvas))

// ── 圆角底板与投影 ─────────────────────────────────────────────

let plateRect = r(72, 72, 880, 880)
let plate = roundedPath(plateRect, 207)
context.saveGState()
context.setShadow(offset: CGSize(width: 0, height: -24), blur: 46, color: color(0x35140b, alpha: 0.38))
context.setFillColor(color(0xf17c48))
context.addPath(plate)
context.fillPath()
context.restoreGState()

context.saveGState()
context.addPath(plate)
context.clip()
let backgroundGradient = CGGradient(
    colorsSpace: colorSpace,
    colors: [color(0xffb15f), color(0xf5824b), color(0xe45438)] as CFArray,
    locations: [0, 0.55, 1]
)!
context.drawLinearGradient(
    backgroundGradient,
    start: p(250, 112),
    end: p(820, 950),
    options: []
)
let glowGradient = CGGradient(
    colorsSpace: colorSpace,
    colors: [color(0xfff6d9, alpha: 0.5), color(0xfff6d9, alpha: 0)] as CFArray,
    locations: [0, 1]
)!
context.drawRadialGradient(
    glowGradient,
    startCenter: p(308, 188),
    startRadius: 10,
    endCenter: p(308, 188),
    endRadius: 480,
    options: []
)
context.restoreGState()

// 底板内侧的一圈柔和高光。
context.saveGState()
context.addPath(roundedPath(r(86, 86, 852, 852), 196))
context.setStrokeColor(color(0xffffff, alpha: 0.19))
context.setLineWidth(5)
context.strokePath()
context.restoreGState()

// ── 猫耳朵：藏在日历卡片后面 ────────────────────────────────────

let leftEar = path([p(233, 316), p(297, 170), p(401, 252)])
let rightEar = path([p(624, 252), p(728, 170), p(792, 316)])
for ear in [leftEar, rightEar] {
    context.addPath(ear)
    context.setFillColor(cream)
    context.fillPath()
}

let leftInnerEar = path([p(272, 286), p(300, 213), p(350, 257)])
let rightInnerEar = path([p(675, 257), p(725, 213), p(753, 286)])
for ear in [leftInnerEar, rightInnerEar] {
    context.addPath(ear)
    context.setFillColor(pink)
    context.fillPath()
}

// ── 日历卡片 ───────────────────────────────────────────────────

let cardRect = r(213, 240, 598, 620)
let card = roundedPath(cardRect, 64)

context.saveGState()
context.setShadow(offset: CGSize(width: 0, height: -18), blur: 34, color: color(0x4a160a, alpha: 0.28))
context.setFillColor(cream)
context.addPath(card)
context.fillPath()
context.restoreGState()

context.saveGState()
context.addPath(card)
context.clip()

let pageGradient = CGGradient(
    colorsSpace: colorSpace,
    colors: [creamTop, creamBottom] as CFArray,
    locations: [0, 1]
)!
context.drawLinearGradient(
    pageGradient,
    start: p(500, 240),
    end: p(500, 862),
    options: []
)

// 顶部珊瑚色横幅，下缘是一条舒展的弧线。
let band = CGMutablePath()
band.move(to: p(213, 240))
band.addLine(to: p(811, 240))
band.addLine(to: p(811, 356))
band.addQuadCurve(to: p(213, 356), control: p(512, 436))
band.closeSubpath()
context.addPath(band)
context.clip()
let bandGradient = CGGradient(
    colorsSpace: colorSpace,
    colors: [coralLight, coral, coralDark] as CFArray,
    locations: [0, 0.55, 1]
)!
context.drawLinearGradient(
    bandGradient,
    start: p(500, 240),
    end: p(500, 424),
    options: []
)
context.restoreGState()

// 卡片描边，加强纸页的厚度感。
context.saveGState()
context.addPath(roundedPath(r(216, 243, 592, 614), 61))
context.setStrokeColor(color(0xffffff, alpha: 0.5))
context.setLineWidth(3.5)
context.strokePath()
context.restoreGState()

// 两只装订环。
for centerX in [338.0, 686.0] {
    let ringRect = r(CGFloat(centerX) - 23, 194, 46, 134)
    context.saveGState()
    context.setShadow(offset: CGSize(width: 0, height: -8), blur: 12, color: color(0x5a1c0b, alpha: 0.25))
    context.addPath(roundedPath(ringRect, 23))
    context.setFillColor(creamTop)
    context.fillPath()
    context.restoreGState()
    context.addPath(roundedPath(ringRect, 23))
    context.setStrokeColor(color(0xeac6a0, alpha: 0.9))
    context.setLineWidth(3)
    context.strokePath()
}

// 大日期数字。
let baseFont = NSFont.systemFont(ofSize: 352, weight: .heavy)
let roundedDescriptor = baseFont.fontDescriptor.withDesign(.rounded) ?? baseFont.fontDescriptor
let numberFont = NSFont(descriptor: roundedDescriptor, size: 352) ?? baseFont
context.saveGState()
context.setShadow(offset: CGSize(width: 0, height: -8), blur: 9, color: color(0x9a4a15, alpha: 0.16))
drawCenteredText(
    "17",
    in: context,
    font: numberFont,
    color: ink,
    center: p(512, 592)
)
context.restoreGState()

// 页脚的小爪印作为品牌点睛。
drawPaw(in: context, center: p(512, 786), scale: 0.82, fill: color(0xec8a61, alpha: 0.82))

// 背景两侧的细小星芒。
func drawSparkle(center: CGPoint, radius: CGFloat, fill: CGColor) {
    let sparkle = CGMutablePath()
    sparkle.move(to: CGPoint(x: center.x, y: center.y + radius))
    sparkle.addQuadCurve(
        to: CGPoint(x: center.x + radius, y: center.y),
        control: CGPoint(x: center.x + radius * 0.18, y: center.y + radius * 0.18)
    )
    sparkle.addQuadCurve(
        to: CGPoint(x: center.x, y: center.y - radius),
        control: CGPoint(x: center.x + radius * 0.18, y: center.y - radius * 0.18)
    )
    sparkle.addQuadCurve(
        to: CGPoint(x: center.x - radius, y: center.y),
        control: CGPoint(x: center.x - radius * 0.18, y: center.y - radius * 0.18)
    )
    sparkle.addQuadCurve(
        to: CGPoint(x: center.x, y: center.y + radius),
        control: CGPoint(x: center.x - radius * 0.18, y: center.y + radius * 0.18)
    )
    sparkle.closeSubpath()
    context.addPath(sparkle)
    context.setFillColor(fill)
    context.fillPath()
}

drawSparkle(center: p(148, 186), radius: 24, fill: color(0xfff9eb, alpha: 0.8))
drawSparkle(center: p(878, 190), radius: 18, fill: color(0xfff9eb, alpha: 0.68))
drawSparkle(center: p(877, 812), radius: 14, fill: color(0xfff9eb, alpha: 0.45))

guard let image = context.makeImage() else {
    fatalError("无法生成应用图标位图")
}

try FileManager.default.createDirectory(
    at: outputURL.deletingLastPathComponent(),
    withIntermediateDirectories: true
)
guard let destination = CGImageDestinationCreateWithURL(
    outputURL as CFURL,
    "public.png" as CFString,
    1,
    nil
) else {
    fatalError("无法创建 PNG 输出: \(outputURL.path)")
}
CGImageDestinationAddImage(destination, image, nil)
guard CGImageDestinationFinalize(destination) else {
    fatalError("写入 PNG 失败: \(outputURL.path)")
}

print("已生成 1024×1024 应用图标母版：\(outputURL.path)")
