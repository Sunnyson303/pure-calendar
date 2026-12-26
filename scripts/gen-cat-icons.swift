#!/usr/bin/env swift

// 生成托盘「猫 + 时间」样式的 4 帧奔跑小猫（32×32 RGBA）。
// 用法：swift scripts/gen-cat-icons.swift [输出目录]

import CoreGraphics
import Foundation
import ImageIO

let pixelSize = 32
let supersample: CGFloat = 4
let arguments = CommandLine.arguments
let root = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
let outputDirectory = arguments.count > 1
    ? URL(fileURLWithPath: arguments[1], isDirectory: true)
    : root.appendingPathComponent("src-tauri/icons/tray", isDirectory: true)

try FileManager.default.createDirectory(
    at: outputDirectory,
    withIntermediateDirectories: true
)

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

let ink = color(0x57311f)
let orange = color(0xf3a347)
let orangeDark = color(0xe18f39)
let orangeLight = color(0xffb75d)
let cream = color(0xfff0d8)
let pink = color(0xf5a098)
let blush = color(0xf48f86, alpha: 0.42)
let whisker = color(0x6d412b, alpha: 0.68)
let nose = color(0xc85d55)
let eyeShine = color(0xffffff)

struct CatFrame {
    let bob: CGFloat
    let tail: [CGPoint]
    let frontFar: CGPoint
    let frontNear: CGPoint
    let backFar: CGPoint
    let backNear: CGPoint
}

let frames: [CatFrame] = [
    CatFrame(
        bob: 0.0,
        tail: [CGPoint(x: 24.8, y: 16.2), CGPoint(x: 29.3, y: 16.8),
               CGPoint(x: 29.9, y: 9.2), CGPoint(x: 26.2, y: 7.8)],
        frontFar: CGPoint(x: 10.3, y: 27.1),
        frontNear: CGPoint(x: 13.5, y: 28.6),
        backFar: CGPoint(x: 25.2, y: 27.3),
        backNear: CGPoint(x: 22.4, y: 28.9)
    ),
    CatFrame(
        bob: -0.55,
        tail: [CGPoint(x: 24.7, y: 16.0), CGPoint(x: 29.2, y: 19.1),
               CGPoint(x: 29.9, y: 12.2), CGPoint(x: 26.7, y: 9.2)],
        frontFar: CGPoint(x: 15.0, y: 27.3),
        frontNear: CGPoint(x: 13.3, y: 28.2),
        backFar: CGPoint(x: 21.3, y: 27.4),
        backNear: CGPoint(x: 22.8, y: 28.5)
    ),
    CatFrame(
        bob: 0.05,
        tail: [CGPoint(x: 24.8, y: 16.1), CGPoint(x: 28.8, y: 14.7),
               CGPoint(x: 30.1, y: 10.4), CGPoint(x: 27.7, y: 8.0)],
        frontFar: CGPoint(x: 14.1, y: 27.3),
        frontNear: CGPoint(x: 10.7, y: 28.5),
        backFar: CGPoint(x: 25.5, y: 28.2),
        backNear: CGPoint(x: 24.0, y: 26.9)
    ),
    CatFrame(
        bob: 0.25,
        tail: [CGPoint(x: 24.6, y: 16.2), CGPoint(x: 28.7, y: 18.0),
               CGPoint(x: 30.0, y: 13.4), CGPoint(x: 29.1, y: 10.7)],
        frontFar: CGPoint(x: 15.7, y: 27.1),
        frontNear: CGPoint(x: 14.1, y: 28.2),
        backFar: CGPoint(x: 22.4, y: 27.0),
        backNear: CGPoint(x: 20.9, y: 28.5)
    ),
]

func drawLeg(
    _ context: CGContext,
    from hip: CGPoint,
    to foot: CGPoint,
    fill: CGColor
) {
    let path = CGMutablePath()
    path.move(to: hip)
    path.addLine(to: foot)

    context.addPath(path)
    context.setLineCap(.round)
    context.setLineJoin(.round)
    context.setStrokeColor(ink)
    context.setLineWidth(4.2)
    context.strokePath()

    context.addPath(path)
    context.setStrokeColor(fill)
    context.setLineWidth(2.65)
    context.strokePath()

    // 奶油色的小脚掌。
    let paw = CGRect(x: foot.x - 1.65, y: foot.y - 1.15, width: 3.3, height: 2.65)
    context.setFillColor(cream)
    context.fillEllipse(in: paw)
    context.setStrokeColor(ink)
    context.setLineWidth(0.75)
    context.addEllipse(in: paw)
    context.strokePath()
}

func drawEar(
    _ context: CGContext,
    points: [CGPoint],
    inner: [CGPoint]
) {
    let ear = CGMutablePath()
    ear.move(to: points[0])
    ear.addLine(to: points[1])
    ear.addLine(to: points[2])
    ear.closeSubpath()

    context.addPath(ear)
    context.setFillColor(orange)
    context.fillPath()
    context.addPath(ear)
    context.setStrokeColor(ink)
    context.setLineWidth(1.5)
    context.setLineJoin(.round)
    context.strokePath()

    let innerPath = CGMutablePath()
    innerPath.move(to: inner[0])
    innerPath.addLine(to: inner[1])
    innerPath.addLine(to: inner[2])
    innerPath.closeSubpath()
    context.addPath(innerPath)
    context.setFillColor(pink)
    context.fillPath()
}

func drawTail(_ context: CGContext, points: [CGPoint]) {
    let path = CGMutablePath()
    path.move(to: points[0])
    path.addCurve(to: points[3], control1: points[1], control2: points[2])

    context.setLineCap(.round)
    context.setLineJoin(.round)
    context.addPath(path)
    context.setStrokeColor(ink)
    context.setLineWidth(4.4)
    context.strokePath()

    context.addPath(path)
    context.setStrokeColor(orangeLight)
    context.setLineWidth(2.55)
    context.strokePath()
}

func drawCat(_ context: CGContext, frame: CatFrame) {
    let oy = frame.bob

    // 在身体后面画尾巴和后腿。
    drawTail(context, points: frame.tail)
    drawLeg(
        context,
        from: CGPoint(x: 22.1, y: 20.1 + oy),
        to: frame.backFar,
        fill: orangeDark
    )
    drawLeg(
        context,
        from: CGPoint(x: 24.4, y: 20.0 + oy),
        to: frame.backNear,
        fill: orange
    )

    // 前腿：远侧略深，近侧略亮。
    drawLeg(
        context,
        from: CGPoint(x: 12.3, y: 20.3 + oy),
        to: frame.frontFar,
        fill: orangeDark
    )
    drawLeg(
        context,
        from: CGPoint(x: 14.6, y: 20.4 + oy),
        to: frame.frontNear,
        fill: orange
    )

    // 躯干。
    let bodyRect = CGRect(x: 10.3, y: 12.6 + oy, width: 15.2, height: 9.1)
    context.setFillColor(orange)
    context.fillEllipse(in: bodyRect)

    context.saveGState()
    context.addEllipse(in: bodyRect)
    context.clip()
    context.setFillColor(cream)
    context.fillEllipse(in: CGRect(x: 15.5, y: 18.4 + oy, width: 9.4, height: 3.7))
    context.restoreGState()

    context.addEllipse(in: bodyRect)
    context.setStrokeColor(ink)
    context.setLineWidth(1.65)
    context.strokePath()

    // 耳朵在头部后面。
    drawEar(
        context,
        points: [CGPoint(x: 3.8, y: 10.3 + oy), CGPoint(x: 4.8, y: 3.6 + oy),
                 CGPoint(x: 10.1, y: 8.4 + oy)],
        inner: [CGPoint(x: 5.7, y: 8.8 + oy), CGPoint(x: 5.6, y: 5.7 + oy),
                CGPoint(x: 8.3, y: 8.1 + oy)]
    )
    drawEar(
        context,
        points: [CGPoint(x: 8.0, y: 8.1 + oy), CGPoint(x: 13.1, y: 3.6 + oy),
                 CGPoint(x: 14.2, y: 11.2 + oy)],
        inner: [CGPoint(x: 9.9, y: 8.0 + oy), CGPoint(x: 12.2, y: 5.5 + oy),
                CGPoint(x: 12.6, y: 9.7 + oy)]
    )

    // 圆脑袋。
    let headRect = CGRect(x: 3.0, y: 8.2 + oy, width: 12.1, height: 10.7)
    context.setFillColor(orange)
    context.fillEllipse(in: headRect)
    context.addEllipse(in: headRect)
    context.setStrokeColor(ink)
    context.setLineWidth(1.65)
    context.strokePath()

    // 额头两道小斑纹。
    context.setStrokeColor(orangeDark)
    context.setLineWidth(1.0)
    context.setLineCap(.round)
    for x in [7.0, 9.5] {
        context.move(to: CGPoint(x: x, y: 9.4 + oy))
        context.addLine(to: CGPoint(x: x + 0.4, y: 10.8 + oy))
        context.strokePath()
    }

    // 腮红与眼睛。
    context.setFillColor(blush)
    context.fillEllipse(in: CGRect(x: 3.9, y: 15.3 + oy, width: 2.4, height: 1.4))
    context.fillEllipse(in: CGRect(x: 12.0, y: 15.3 + oy, width: 2.4, height: 1.4))

    for x in [6.6, 11.4] {
        context.setFillColor(ink)
        context.fillEllipse(in: CGRect(x: x - 1.0, y: 12.1 + oy, width: 2.0, height: 2.35))
        context.setFillColor(eyeShine)
        context.fillEllipse(in: CGRect(x: x - 0.55, y: 12.45 + oy, width: 0.62, height: 0.62))
    }

    // 鼻子、嘴巴。
    let nosePath = CGMutablePath()
    nosePath.move(to: CGPoint(x: 8.25, y: 15.05 + oy))
    nosePath.addLine(to: CGPoint(x: 9.75, y: 15.05 + oy))
    nosePath.addLine(to: CGPoint(x: 9.0, y: 16.05 + oy))
    nosePath.closeSubpath()
    context.addPath(nosePath)
    context.setFillColor(nose)
    context.fillPath()

    context.setStrokeColor(ink)
    context.setLineWidth(0.68)
    context.setLineCap(.round)
    context.move(to: CGPoint(x: 9.0, y: 16.0 + oy))
    context.addLine(to: CGPoint(x: 9.0, y: 16.65 + oy))
    context.strokePath()
    context.move(to: CGPoint(x: 9.0, y: 16.65 + oy))
    context.addQuadCurve(to: CGPoint(x: 7.6, y: 16.8 + oy),
                         control: CGPoint(x: 8.25, y: 17.3 + oy))
    context.strokePath()
    context.move(to: CGPoint(x: 9.0, y: 16.65 + oy))
    context.addQuadCurve(to: CGPoint(x: 10.4, y: 16.8 + oy),
                         control: CGPoint(x: 9.75, y: 17.3 + oy))
    context.strokePath()

    // 胡须。
    context.setStrokeColor(whisker)
    context.setLineWidth(0.58)
    let whiskers: [(CGPoint, CGPoint)] = [
        (CGPoint(x: 4.7, y: 14.8 + oy), CGPoint(x: 1.5, y: 14.0 + oy)),
        (CGPoint(x: 4.7, y: 15.8 + oy), CGPoint(x: 1.5, y: 16.4 + oy)),
        (CGPoint(x: 13.4, y: 14.8 + oy), CGPoint(x: 16.7, y: 14.1 + oy)),
        (CGPoint(x: 13.4, y: 15.8 + oy), CGPoint(x: 16.7, y: 16.4 + oy)),
    ]
    for (start, end) in whiskers {
        context.move(to: start)
        context.addLine(to: end)
        context.strokePath()
    }
}

func renderFrame(_ frame: CatFrame) -> CGImage {
    let bigSize = Int(CGFloat(pixelSize) * supersample)
    guard let context = CGContext(
        data: nil,
        width: bigSize,
        height: bigSize,
        bitsPerComponent: 8,
        bytesPerRow: 0,
        space: colorSpace,
        bitmapInfo: bitmapInfo
    ) else {
        fatalError("无法创建猫图标绘图上下文")
    }

    context.scaleBy(x: supersample, y: supersample)
    context.translateBy(x: 0, y: CGFloat(pixelSize))
    context.scaleBy(x: 1, y: -1)
    context.setAllowsAntialiasing(true)
    context.setShouldAntialias(true)
    context.clear(CGRect(x: 0, y: 0, width: pixelSize, height: pixelSize))

    drawCat(context, frame: frame)
    let bigImage = context.makeImage()!

    guard let output = CGContext(
        data: nil,
        width: pixelSize,
        height: pixelSize,
        bitsPerComponent: 8,
        bytesPerRow: 0,
        space: colorSpace,
        bitmapInfo: bitmapInfo
    ) else {
        fatalError("无法创建图标缩放上下文")
    }
    output.interpolationQuality = .high
    output.draw(bigImage, in: CGRect(x: 0, y: 0, width: pixelSize, height: pixelSize))
    return output.makeImage()!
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

for (index, frame) in frames.enumerated() {
    let image = renderFrame(frame)
    let file = outputDirectory.appendingPathComponent("cat-frame\(index + 1).png")
    writePNG(image, to: file)
}

print("已生成 4 张 32×32 小猫托盘图标：\(outputDirectory.path)")
