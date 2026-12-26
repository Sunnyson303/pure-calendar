#!/usr/bin/env swift

// 粗略测量应用启动耗时与启动稳定后的常驻内存。
// 仅启动脚本自己创建的实例，并在每次测量后结束它，不会干扰已经运行的纯粹果历。
//
// 用法：
//   swift scripts/bench.swift
//   swift scripts/bench.swift --runs 3 --settle-ms 1500
//   swift scripts/bench.swift --app /Applications/PureCalendar.app

import AppKit
import Darwin
import Foundation

struct Options {
    var appPath: String
    var runs: Int
    var settleMilliseconds: Int
}

func printUsage() {
    print("用法: swift scripts/bench.swift [--runs N] [--settle-ms N] [--app /path/to/PureCalendar.app]")
}

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data("错误: \(message)\n".utf8))
    exit(1)
}

func parseOptions() -> Options {
    let root = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
    var options = Options(
        appPath: root
            .appendingPathComponent("src-tauri/target/release/bundle/macos/PureCalendar.app")
            .path,
        runs: 5,
        settleMilliseconds: 1200
    )

    var arguments = Array(CommandLine.arguments.dropFirst())
    while !arguments.isEmpty {
        let flag = arguments.removeFirst()
        guard let value = arguments.first else {
            fail("缺少 \(flag) 的参数")
        }
        arguments.removeFirst()
        switch flag {
        case "--app":
            options.appPath = URL(fileURLWithPath: value).standardizedFileURL.path
        case "--runs":
            guard let runs = Int(value), runs > 0, runs <= 50 else {
                fail("--runs 需要 1–50 的整数")
            }
            options.runs = runs
        case "--settle-ms":
            guard let settle = Int(value), settle >= 0, settle <= 60000 else {
                fail("--settle-ms 需要 0–60000 的整数")
            }
            options.settleMilliseconds = settle
        case "--help", "-h":
            printUsage()
            exit(0)
        default:
            fail("未知参数 \(flag)；使用 --help 查看用法")
        }
    }
    return options
}

func executablePath(inApp path: String) -> String {
    URL(fileURLWithPath: path)
        .appendingPathComponent("Contents/MacOS/PureCalendar")
        .path
}

func residentBytes(pid: pid_t) -> UInt64? {
    // ps 的 RSS 单位是 KiB。这里只测量脚本刚创建的进程，不读取其他进程。
    let process = Process()
    process.executableURL = URL(fileURLWithPath: "/bin/ps")
    process.arguments = ["-o", "rss=", "-p", String(pid)]
    let pipe = Pipe()
    process.standardOutput = pipe
    process.standardError = FileHandle.nullDevice

    do {
        try process.run()
        process.waitUntilExit()
    } catch {
        return nil
    }
    guard process.terminationStatus == 0 else { return nil }
    let output = pipe.fileHandleForReading.readDataToEndOfFile()
    guard let text = String(data: output, encoding: .utf8) else { return nil }
    let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
    guard let kilobytes = UInt64(trimmed) else { return nil }
    return kilobytes * 1024
}

func stop(_ process: Process) {
    if !process.isRunning { return }
    process.terminate()
    let deadline = Date().addingTimeInterval(2)
    while process.isRunning && Date() < deadline {
        usleep(20_000)
    }
    if process.isRunning {
        kill(process.processIdentifier, SIGKILL)
    }
    process.waitUntilExit()
}

func median(_ values: [Double]) -> Double {
    let sorted = values.sorted()
    guard !sorted.isEmpty else { return 0 }
    let middle = sorted.count / 2
    if sorted.count % 2 == 0 {
        return (sorted[middle - 1] + sorted[middle]) / 2
    }
    return sorted[middle]
}

let options = parseOptions()
let executable = executablePath(inApp: options.appPath)
guard FileManager.default.isExecutableFile(atPath: executable) else {
    fail("找不到应用可执行文件：\(executable)\n请先运行 cargo tauri build --bundles app，或使用 --app 指定。")
}

let bundleIdentifier = "com.purecalendar.app"
if !NSRunningApplication.runningApplications(withBundleIdentifier: bundleIdentifier).isEmpty {
    fail("纯粹果历已经在运行，请先退出它，再重新测量。")
}

print("应用: \(options.appPath)")
print("轮次: \(options.runs)，稳定等待: \(options.settleMilliseconds) ms")
print("")
print("轮次    启动耗时      常驻内存 (RSS)")
print("----    --------      --------------")

var timings: [Double] = []
var memory: [UInt64] = []

for run in 1...options.runs {
    let process = Process()
    process.executableURL = URL(fileURLWithPath: executable)
    process.standardOutput = FileHandle.nullDevice
    process.standardError = FileHandle.nullDevice

    let started = CFAbsoluteTimeGetCurrent()
    do {
        try process.run()
    } catch {
        fail("无法启动应用：\(error.localizedDescription)")
    }

    var runningApp: NSRunningApplication?
    while CFAbsoluteTimeGetCurrent() - started < 10 {
        if !process.isRunning { break }
        if let candidate = NSRunningApplication(processIdentifier: process.processIdentifier),
           candidate.isFinishedLaunching
        {
            runningApp = candidate
            break
        }
        usleep(2_000)
    }

    guard runningApp != nil, process.isRunning else {
        stop(process)
        fail("应用在第 \(run) 轮没有成功完成启动（可能已崩溃）。")
    }

    let elapsed = (CFAbsoluteTimeGetCurrent() - started) * 1000
    Thread.sleep(forTimeInterval: Double(options.settleMilliseconds) / 1000)
    let rss = residentBytes(pid: process.processIdentifier)

    timings.append(elapsed)
    if let rss = rss {
        memory.append(rss)
        print(
            String(
                format: "%4d    %8.1f ms    %8.1f MB",
                run,
                elapsed,
                Double(rss) / 1_048_576
            )
        )
    } else {
        print(String(format: "%4d    %8.1f ms    ps 不可用", run, elapsed))
    }

    stop(process)
    Thread.sleep(forTimeInterval: 0.25)
}

print("")
if let minimum = timings.min(), let maximum = timings.max(), !timings.isEmpty {
    print(
        String(
            format: "启动耗时: 中位数 %.1f ms，最快 %.1f ms，最慢 %.1f ms",
            median(timings),
            minimum,
            maximum
        )
    )
}
if let minimum = memory.min(), let maximum = memory.max(), !memory.isEmpty {
    print(
        String(
            format: "常驻内存: 中位数 %.1f MB，最低 %.1f MB，最高 %.1f MB",
            Double(median(memory.map { Double($0) })) / 1_048_576,
            Double(minimum) / 1_048_576,
            Double(maximum) / 1_048_576
        )
    )
}
