# 纯粹日历

一款安静地待在 macOS 菜单栏里的日历：实时时钟、农历、节气、法定节假日、春节倒计时和每日一句。原生 Rust + Tauri 2，前端是无需构建的静态 HTML / CSS / JS。

![纯粹日历预览](docs/preview-light.png)

更新记录见 [CHANGELOG.md](CHANGELOG.md)。

## 功能

- 300×600 的无边框菜单栏面板，不占 Dock。
- 状态栏两种样式：「猫 + 时间」（4 帧小猫）与「小图标」（当天日期模板图）。
- 农历、24 节气、2026 / 2027 年法定节假日与调休，周末和今天清晰区分。
- 每周可从周一开始，也可切换为周日开始；设置原子写入应用数据目录。
- 自动 / 浅色 / 深色三档明暗主题，并可在设置里循环切换「暖阳 / 青瓷 / 樱霞 / 海盐」四套配色。
- 随机每日一句（124 条）与真正控制登录项的「开机启动」开关。
- 单击托盘面板居中弹出、失焦隐藏、300 ms 防抖，以及右键「退出」。
- 其它应用处于全屏 Space 时，面板仍会作为非激活 NSPanel 浮在当前全屏画面之上。

## 直接打开

已构建的应用位于：

```text
src-tauri/target/release/bundle/macos/PureCalendar.app
```

也可以解压可分发的 `dist/PureCalendar-0.1.0-arm64.app.zip` 后打开。本次构建为 Apple Silicon（arm64）版本，双击即可运行；首次启动只出现菜单栏图标，点击它展开面板。

DMG 安装镜像：[PureCalendar-0.1.0-arm64.dmg](dist/PureCalendar-0.1.0-arm64.dmg)。打开 DMG 后将「纯粹日历」拖入 Applications 即可；GitHub Releases 也提供 DMG、ZIP 与对应的 SHA-256 校验文件。

更多界面预览：[深色主题](docs/preview-dark.png)。

## 配色主题

设置面板的「主题」一行右侧是配色按钮，点击会在四套配色之间循环，浅色与深色外观下都各有一套对应色板。选择保存在 `localStorage['palette']`。

![四套配色总览](docs/palette-overview.png)

详细预览：[暖阳（默认）](docs/palette-warm.png) · [青瓷](docs/palette-jade.png) · [樱霞](docs/palette-sakura.png) · [海盐](docs/palette-sea.png)。

## 开发

需要 macOS、Rust（含 `cargo`）和 Tauri 2 CLI：

```bash
cargo install tauri-cli --version "^2"
cd src-tauri
cargo tauri dev
```

单独构建：

```bash
cd src-tauri
cargo tauri build --bundles app
```

运行测试与静态检查：

```bash
cd src-tauri
cargo test                 # 19 条：日历 15 + 设置 4
cargo clippy --all-targets # 零警告
```

如果 `~/.cargo` 不可写，可以先把 Cargo 缓存放到可写目录：

```bash
export CARGO_HOME="$HOME/.cache/cargo-home"
```

## 目录

```text
ui/                      静态前端：index.html / style.css / main.js
src-tauri/src/
  calendar.rs            农历、节气、节假日、月历、春节倒计时
  settings.rs            设置模型、原子持久化与单元测试
  tray.rs                托盘、猫动画、日期图标、面板定位、右键菜单
  lib.rs                 Tauri 命令、状态、失焦隐藏、开机启动
src-tauri/data/          节假日与 124 条语录（编译时嵌入）
src-tauri/icons/         应用图标、4 帧小猫、31 张日期模板图标
scripts/                 图标生成、性能测量脚本
docs/                    界面预览
```

## 设置文件

设置保存在：

```text
~/Library/Application Support/com.purecalendar.app/settings.json
```

格式为 `{"tray_style":"full","week_start":"monday"}`。写入采用「临时文件 → 同步 → 重命名」；失败时界面和内存保持原状，损坏或含旧字段的文件会被宽容解析并回退到默认值。

## 重新生成图标

```bash
swift scripts/gen-cat-icons.swift
swift scripts/gen-date-icons.swift
swift scripts/gen-app-icon.swift
cd src-tauri
cargo tauri icon icon-source.png
# 删掉只面向非 macOS 平台的生成结果，保留 32x32 / 128x128 / 128x128@2x / icon.icns
```

## 测量启动耗时与内存

```bash
swift scripts/bench.swift --runs 3
```

脚本只会启动并结束它自己创建的实例，不会干扰正在运行的纯粹果历。RSS 来自 `/bin/ps`；如果环境禁止读取进程信息，会只显示启动耗时。

## 说明

节假日数据只包含 2026 与 2027 年，年份缺失时该年不显示节假日标记，春节倒计时可能显示「已过」。新增年份只需编辑 `src-tauri/data/holidays.json`。应用当前为本地 ad-hoc 签名，分发给其他机器前应使用 Developer ID 签名并公证。
