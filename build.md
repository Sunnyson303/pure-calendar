# 纯粹日历 · AI 实现规格

给另一个 AI 编码工具看的实现文档。读完本文和仓库即可重新实现、重构或扩展本应用，不需要原对话。
所有数值、接口形状、期望输出都来自当前代码和实测。凡是没验证过的内容，在「第 11 节」单独列出。

## 1. 产品定义

macOS 菜单栏（状态栏）常驻小应用。点击状态栏上的图标（两种样式都一样）弹出 300×600 的面板，显示实时时间、农历、节气、法定节假日和励志语录。状态栏有两种样式：「猫 + 时间」（默认）和「小图标」（只显示当天日期的日历图标，不显示文字）。
硬约束：

- 只支持 macOS（最低 10.15）。不要加回 Windows、Linux、移动端的配置和代码。
- 技术栈是 Rust + Tauri 2，前端是无需构建的静态 HTML/CSS/JS（无 Node、无打包器）。
- 没有 Dock 图标，没有主窗口，只有托盘和弹出面板。
- 应用名「纯粹日历」，产品名 `PureCalendar`，bundle id `com.purecalendar.app`。

## 2. 目录与职责

```plaintext
ui/                      前端，静态文件，由 Tauri 直接加载（frontendDist = ../ui）
  index.html             DOM 结构，脚本只有 main.js
  style.css              样式（约 750 行），沿用原项目，不要重写
  main.js                渲染与交互，通过 invoke 调 Rust 命令
src-tauri/
  Cargo.toml             依赖与 release 优化
  tauri.conf.json        窗口、CSP、打包
  Info.plist             LSUIElement=true、CFBundleDisplayName=纯粹日历（打包时自动合并）
  capabilities/default.json   仅 core:default
  src/main.rs            入口，调用 pure_calendar_lib::run()
  src/lib.rs             命令注册、窗口失焦隐藏、开机启动、activation policy
  src/settings.rs        用户设置（状态栏样式、每周起始日）的读写与持久化 + 4 条单元测试
  src/tray.rs            托盘（完整样式：猫 + 时间文字 / 小图标：仅日期图标）、面板定位、右键菜单
  src/calendar.rs        农历、节气、节假日、月历网格、春节倒计时 + 15 条单元测试
  data/holidays.json     节假日数据（编译时 include_str! 嵌入）
  data/quotes.json       语录，{"quotes": [...]}，124 条（编译时嵌入）
  icons/tray/cat-frame{1..4}.png   托盘动画帧，32×32 RGBA
  icons/date/01.png … 31.png       状态栏日期图标（模板图），44×44，由 scripts/gen-date-icons.swift 生成
  icons/*.png, icon.icns           应用图标，由 `cargo tauri icon icon-source.png` 生成
scripts/bench.swift      内存与启动耗时测量
scripts/gen-date-icons.swift   生成 31 张日期图标
```

数据流：前端定时和事件 → `invoke` → Rust 命令 → 返回 JSON → 前端渲染 DOM。前端不做任何日期、农历、节假日计算，只用 JS `Date` 显示时钟和判断跨天。

## 3. 依赖

`src-tauri/Cargo.toml`：

| crate | 版本 | 用途 |
| --- | --- | --- |
| `tauri` | 2（实测 2.13.1），features `macos-private-api`、`tray-icon`、`image-png` | 框架 |
| `tauri-plugin-autostart` | 2 | 开机启动，`MacosLauncher::LaunchAgent` |
| `tyme4rs` | 1.5（实测 1.5.3） | 农历、生肖、节气 |
| `chrono` | 0.4 | 本地日期时间、网格日期运算 |
| `serde`、`serde_json` | 1 | JSON |
| `fastrand` | 2 | 随机语录 |
| `tauri-build` | 2（build-dependency） | 构建脚本 |

`[lib] crate-type = ["rlib"]`，库名 `pure_calendar_lib`。release 配置：`lto = true`、`codegen-units = 1`、`opt-level = "s"`、`strip = true`、`panic = "abort"`。

## 4. 窗口与应用配置（`tauri.conf.json`）

主窗口 label 必须是 `main`（`tray.rs` 按这个 label 查找）：

| 字段 | 值 | 原因 |
| --- | --- | --- |
| `width` / `height` | 300 / 600 | 面板尺寸。`.container` 宽 280px，两侧留 10px 给阴影。高度 600 是为了设置面板展开（4 行）后内容 591px 仍能完整显示，不出滚动条 |
| `visible` | false | 启动不显示，点托盘才显示 |
| `decorations` | false | 无边框 |
| `transparent` | true | 面板圆角和半透明背景。需要顶层 `macOSPrivateApi: true` |
| `resizable` | false |  |
| `alwaysOnTop` | true |  |
| `skipTaskbar` | true |  |
| `shadow` | false | 阴影由 CSS 的 `box-shadow` 画，系统阴影会在圆角外多一圈 |
| `url` | `index.html` |  |

其他：`app.withGlobalTauri = true`（前端用 `window.__TAURI__.core.invoke`，没有打包器）。CSP：`default-src 'self'; style-src 'self' 'unsafe-inline'; connect-src ipc: http://ipc.localhost`。
打包：`targets = ["app", "dmg"]`，`category = "Utility"`，`minimumSystemVersion = "10.15"`，图标 `32x32.png`、`128x128.png`、`128x128@2x.png`、`icon.icns`。
`Info.plist` 内容只有两个键：`CFBundleDisplayName = 纯粹日历`、`LSUIElement = true`。已验证打包后会合并进 `.app`。

## 5. Rust 命令契约

前端只能调用下面 9 个命令，名称、参数名、返回形状不要改（前端依赖它们）。参数用 camelCase 传（Tauri 默认），返回字段是 snake_case。

### 5.1 `get_month(year: i32, month: u32) -> Result<MonthView, String>`

`month` 是 **1–12**。每周起始日不是参数，而是命令内部从当前设置（见 5.4）读取。前端 JS 的月份是 0–11，调用时传 `currentMonth + 1`。
年份必须在 1901–2099，否则返回 `Err("年份超出支持范围 1901-2099: ...")`。`month` 不在 1–12 返回 `Err("无效月份: ...")`。

```json
{
  "title": "2026年12月",
  "cells": [
    {
      "day": 30,
      "other_month": true,
      "today": false,
      "weekend": false,
      "lunar_text": "廿二",
      "solar_term": null,
      "holiday": null
    },
    {
      "day": 22, "other_month": false, "today": true, "weekend": false,
      "lunar_text": "十四", "solar_term": "冬至", "holiday": null
    },
    {
      "day": 1, "other_month": false, "today": false, "weekend": false,
      "lunar_text": "正月", "solar_term": null,
      "holiday": { "name": "元旦", "kind": "legal" }
    }
  ]
}
```

规则：

- `cells` 恒为 42 个（6 行 × 7 列）。起点 = 当月 1 日往前退到最近的「周起始日」：设置为 `monday` 时退到周一，为 `sunday` 时退到周日。两种起始日包含的当月日期完全一样，只是前后补位格不同。
- `other_month`：该格日期的月份不等于 `month`。
- `today`：仅当 `!other_month` 且日期等于今天。查看 2025-12 时，尾部补位的 2026-01-01 即使是今天也不高亮。
- `weekend`：周六或周日（补位格也标记）。按真实星期判断，与起始日无关：周一起始时周末在第 5、6 列，周日起始时在第 0、6 列。
- `lunar_text`：农历初一显示月份名（如「正月」「闰六月」），其余显示日名（如「廿二」）。日期年份超出 1901–2099 时为空字符串。
- `solar_term`：节气当天为节气名，否则 `null`。
- `holiday.kind` 取值 `legal`、`workday`、`festival`。注意：JSON 数据文件里 `legal` 条目的 `type` 字段写的是 `"holiday"`，代码**忽略 **`type`** 字段**，只按所在分区（`legal`/`workday`/`festival`）决定 `kind`。
- 同一天出现在多个分区时优先级：`legal` > `workday` > `festival`。
- `holiday.name` 可以是空字符串（春节长假中间几天只标记为法定假日，不写名字）。

### 5.2 `get_today_info() -> Result<TodayInfo, String>`

```json
{ "lunar_text": "冬月十四 马年", "spring_days": 46 }
```

- `lunar_text` = 农历月名 + 日名 + 空格 + 生肖 + 「年」。
- `spring_days`：距春节的天数，当天为 0，数据缺失为 `null`。算法：依次取今年和明年的 `spring_festival`，返回第一个差值 ≥ 0 的天数。按**日期**比较，不带时刻。
- 前端显示：`null` → 「已过」，0 → 「今天」，其余 → 「N天」。

### 5.3 其余命令

| 命令 | 参数 | 返回 | 行为 |
| --- | --- | --- | --- |
| `get_quote` | 无 | `String` | 从嵌入的 `quotes.json` 随机取一条。解析失败或为空时从 3 条内置语录里取 |
| `get_auto_launch` | 无 | `Result<bool, String>` | 读取开机启动状态 |
| `set_auto_launch` | `enabled: bool` | `Result<bool, String>` | 启用或禁用，返回设置后的真实状态。前端用返回值回填开关，失败时回滚开关 |
| `quit_app` | 无 | 无 | `app.exit(0)` |

### 5.4 设置命令

设置保存在应用数据目录的 `settings.json`（macOS：`~/Library/Application Support/com.purecalendar.app/settings.json`），内容形如 `{"tray_style":"compact","week_start":"sunday"}`。主题不在这里，仍在前端 localStorage。

| 命令 | 参数 | 返回 | 行为 |
| --- | --- | --- | --- |
| `get_settings` | 无 | `Result<Settings, String>` | 返回当前设置 |
| `set_tray_style` | `style`: `"full"` \| `"compact"` | `Result<Settings, String>` | 更新状态栏样式，返回更新后的完整设置 |
| `set_week_start` | `weekStart`: `"monday"` \| `"sunday"` | `Result<Settings, String>` | 更新每周起始日，返回更新后的完整设置 |

`Settings` 的 JSON：`{ "tray_style": "full", "week_start": "monday" }`。字段值是 snake_case 字符串。
规则：

- 默认值 `full` + `monday`，与加入设置功能之前的行为一致。
- 文件不存在、无法解析、取值非法时回退默认值，不报错、不崩溃。缺失字段用默认值，未知字段忽略。
- 写入顺序：先写临时文件再重命名，**写盘成功后才更新内存**。写盘失败时命令返回 `Err`，内存和界面都保持原状。
- 命令参数名注意：`set_tray_style` 的参数叫 `style`，`set_week_start` 的参数叫 `weekStart`（前端传 camelCase，Rust 里是 `week_start`）。
- 设置文件由更早的版本写入时可能含已不存在的字段（例如曾用过的 `tray_icon`）。解析时会被忽略，该项取默认值，其余字段保留。已用代码验证：`{"tray_icon":"date","week_start":"sunday"}` 解析为 `tray_style=Full`、`week_start=Sunday`。

## 6. 业务规则细节

### 6.1 农历（`tyme4rs`）

```rust
use tyme4rs::tyme::{solar::SolarDay, Culture};   // Culture trait 必须引入，否则 get_name 不可见
let lunar_day = SolarDay::from_ymd(y as isize, m as usize, d as usize).get_lunar_day();
let lunar_month = lunar_day.get_lunar_month();
lunar_month.get_month()    // usize, 1..=12
lunar_month.is_leap()      // bool
lunar_day.get_day()        // usize, 1..=30
lunar_month.get_lunar_year().get_sixty_cycle().get_earth_branch().get_zodiac().get_name()  // 生肖
```

**不要用 **`LunarMonth::get_name()`** 显示月份**。它返回「十一月」「十二月」，而本应用要显示「冬月」「腊月」。使用自己的表：

```plaintext
月：正月 二月 三月 四月 五月 六月 七月 八月 九月 十月 冬月 腊月   （闰月前缀「闰」）
日：初一…初十 十一…十九 二十 廿一…廿九 三十
```

### 6.2 节气

```rust
let term_day = SolarDay::from_ymd(y, m, d).get_term_day();
(term_day.get_day_index() == 0).then(|| term_day.get_name())   // 节气当天才返回
```

### 6.3 单元格显示优先级（前端 `createDayCell`）

1. 徽章：`legal` → 右上角「休」；`workday` → 右上角「班」；`festival` 无徽章。徽章与是否有 `name` 无关。
2. 文字行（只显示一行）：`holiday.name` 非空 → 节假日名；否则 `solar_term` 非空 → 节气名；否则 → `lunar_text`。
3. 单元格 class：`day-cell` + 按需 `other-month`、`today`、`weekend`、`holiday`（legal）、`workday`、`festival`。
4. 文字行 class：节假日名 `day-holiday-name`；节气 `day-lunar day-solar-term`；农历 `day-lunar`。公历数字用 `day-number`，徽章用 `day-badge day-badge-holiday` 或 `day-badge day-badge-workday`。

### 6.4 节假日数据格式（`holidays.json`）

```json
{
  "2026": {
    "legal":    { "01-01": { "name": "元旦", "type": "holiday" } },
    "workday":  { "02-14": { "name": "", "type": "workday" } },
    "festival": { "02-14": { "name": "情人节", "type": "festival" } },
    "spring_festival": "02-17"
  }
}
```

目前只有 2026（legal 33 条、workday 2、festival 7，春节 02-17）和 2027（legal 29、workday 5、festival 7，春节 02-06）。当前数据里有 3 天同时出现在多个分区，按上面的优先级只取一个，另一个被盖掉（已用代码验证）：

| 日期 | 命中分区 | 实际结果 | 被盖掉的内容 |
| --- | --- | --- | --- |
| 2026-06-21 | `legal`（端午节）> `festival`（父亲节） | 端午节，休 | 父亲节 |
| 2026-02-14 | `workday`（名称为空）> `festival`（情人节） | 「班」徽章，名称为空，所以文字行回落到节气或农历 | 情人节 |
| 2027-02-14 | `workday`（春节调休）> `festival`（情人节） | 春节调休，「班」 | 情人节 |

这是原项目 `holiday.js` 的既有行为（先查 `legal`，再 `workday`，再 `festival`），本项目保持一致。如果要同时显示，需要改单元格的数据结构，属于功能变更，不要在重构中顺手改。
年份缺失时该年没有任何节假日标记，春节倒计时可能显示「已过」。新增年份只改这个文件，不改代码。

### 6.5 语录

- 启动时取一条，之后每 60 秒随机换一条，纯随机，不保证不重复。
- 数据 124 条，每条末尾带 emoji。原项目的 `CLAUDE.md` 写的是 129 条，是错的，以实际文件为准。

## 7. 托盘与窗口行为（`tray.rs`、`lib.rs`）

### 7.1 启动

- `app.set_activation_policy(ActivationPolicy::Accessory)`，隐藏 Dock 图标。
- 启动时先读 `settings.json` 并放入应用状态，再创建托盘。`tooltip = "纯粹日历"`，右键菜单只有「退出」，`show_menu_on_left_click(false)`。初始图标和标题由设置决定，见 7.2：`full` 用第 1 帧猫并设置标题，`compact` 用当天日期图标且不设标题。

### 7.2 托盘样式

后台线程每 **200 ms** 一个 tick，每个 tick 先读一次当前设置的 `tray_style`，再按样式处理。设置命令不直接碰托盘，所以切换最多延迟 200 ms 生效，且不会有两处同时改托盘。

| 样式 | 状态栏内容 | 每个 tick 的行为 |
| --- | --- | --- |
| `full`（默认） | 猫图标 + 日期时间文字 | 切换到下一帧猫（4 帧循环，`set_icon`，彩色非模板图）；标题字符串变化时（即每秒）调用 `set_title` |
| `compact` | **只有**一个当天日期的小日历图标，没有任何文字 | 只在「今天几号」变化时换图，用 `set_icon_templated` 设置 `icons/date/DD.png`（模板图，系统按浅色/深色菜单栏自动着色，每天零点自动更新）；`set_title(None)` 清空标题，只在刚切换过来时执行一次 |

启动时按设置直接创建对应内容（`compact` 创建时不设标题），避免选了小图标的用户看到猫和文字一闪而过。从 `compact` 切回 `full` 时会重新写入标题。

- 完整样式的标题格式：`\u2007{YYYY年MM月DD日}\u2007{HH:MM:SS}\u2007{周X}\u2007`，其中 `\u2007` 是等宽数字空格，用来减少数字宽度变化引起的抖动。周几用「周日、周一…周六」。
- 日期图标：44×44 像素，托盘按 22pt 显示。日历外框 + 顶部实心色块 + 两个装订环 + 数字。1–9 号用 19pt、10–31 号用 16.5pt 的粗体数字，按字形高度而不是文字行框垂直居中（行框含下伸部分的留白，会让数字偏低）。
- 猫图标不是模板图，日期图标是模板图。

### 7.3 点击托盘图标

两种样式的点击行为完全一致，小图标样式下状态项更窄，面板定位仍以图标中心为准。

- 仅响应**左键抬起**（`MouseButton::Left` + `MouseButtonState::Up`）。
- 窗口可见 → 隐藏。
- 窗口不可见 → 先判断防抖：若距上次「因失焦被隐藏」不到 **300 ms**，视为用户在点图标关闭面板，直接返回，不重新弹出。
- 定位：`x = 图标中心 - 窗口宽/2`，`y = 图标底部 + 4 逻辑像素`。用物理像素计算（乘以 scale factor）。`x` 限制在图标所在屏幕的 `[左边缘, 右边缘 - 窗口宽]` 内。随后 `show()` 并 `set_focus()`。

### 7.4 失焦隐藏

窗口 `Focused(false)` 且当前可见时：记录 `Instant::now()` 到 `HideState`，然后 `hide()`。debug 构建下，如果开发者工具已打开则不隐藏。

## 8. 前端行为（`ui/main.js`）

### 8.1 DOM ID（`index.html`，改动结构时必须保留）

`currentDate`、`currentTime`、`currentLunar`、`dailyQuote`、`settingsToggle`、`settingsPanel`、`themeToggle`（内含 `.theme-icon`、`.theme-text`）、`autoLaunchToggle`（checkbox）、`prevMonth`、`nextMonth`、`todayBtn`、`navTitle`、`calendarGrid`、`daysToSpring`、`quitBtn`、`weekdays`（周标题容器，由 JS 渲染）、`trayStyleToggle`（内含 `.theme-icon`、`.theme-text`）、`weekStartToggle`（内含 `.theme-text`）。

### 8.2 定时与事件

| 触发 | 行为 |
| --- | --- |
| 每 1 秒 | 用 JS `Date` 更新日期 `YYYY年MM月DD日`（月日补零）和时间 `HH:MM:SS`；检测日期变化 |
| 日期变化（跨天） | 重新调用 `get_today_info`；若当前查看的是本月，重新渲染月历（更新「今天」高亮） |
| 每 60 秒 | 换一条语录 |
| 启动 | 应用主题、读开机启动状态、**先读设置再渲染周标题和月历**（避免先按周一渲染一次再跳变）、取今日信息、取语录 |
| 状态栏样式按钮 | 在两档间切换：🐱「猫 + 时间」⇄ 📅「小图标」。调用 `set_tray_style`，成功后用返回值刷新按钮 |
| 每周开始于按钮 | 在「周一」和「周日」间切换。调用 `set_week_start`，成功后重绘周标题和月历 |
| 上月 / 下月 | 用 `new Date(year, month + delta, 1)` 归一化年月后重新渲染 |
| 今天 | 回到当前年月 |
| 设置按钮 | 切换 `#settingsPanel` 的 `show` 类和按钮的 `active` 类 |
| 退出按钮 | `invoke('quit_app')` |
| 拖放文件到窗口 | `preventDefault`，不响应 |

连续快速翻月时，用递增序号 `renderSeq` 丢弃过期的响应，只渲染最后一次请求的结果。`get_month` 报错时只打印日志，保持上次的显示。

### 8.3 周标题

周标题不写死在 HTML 里，由 `renderWeekdays()` 按设置渲染：周一起始为「一二三四五六日」，周日起始为「日一二三四五六」。设置失败时保持原状，只打日志。

### 8.4 主题

- `localStorage['theme']` 取值 `auto`、`light`、`dark`，非法值按 `auto`。
- 点击按钮循环：`auto → light → dark → auto`。显示：🔄 自动、☀️ 浅色、🌙 深色。
- 应用方式：先移除 `body` 上的 `dark-mode`、`light-mode`，非 `auto` 时加 `<theme>-mode`。
- `auto` 靠 CSS 的 `@media (prefers-color-scheme: dark)` 配合 `body:not(.light-mode)` 选择器。样式里**同时**存在媒体查询版本和 `body.dark-mode` 版本，新增深色样式时两处都要写。

## 9. CSS 注意事项（踩过的坑）

1. **网格列必须用 **`repeat(7, minmax(0, 1fr))`，不能用 `1fr`。`1fr` 的最小宽度由内容决定，2027 年 1 月 31 日的「春节调休」会把列撑宽，容器出现横向滚动条。`.weekdays` 和 `.calendar-grid` 两处都要改，`.day-cell` 加 `min-width: 0`，`.container` 加 `overflow-x: hidden`。
2. `.container` 宽 280px、`max-height: 600px`、`overflow-y: auto`，窗口比容器宽 20px 用来显示阴影。设置面板 4 行展开后内容高 591px，所以窗口高度和 `max-height` 都是 600；`.setting-row` 的内边距收紧为 `4px 10px`、`min-height: 32px`、`margin-bottom: 4px`，`.settings-panel.show` 的 `max-height` 为 220px。新增设置行时要重新量高度。
3. 节气文字用 `.day-lunar.day-solar-term`：浅色 `#0d9488`，深色 `#2dd4bf`，`font-weight: 600`。深色要在媒体查询版和 `body.dark-mode` 版各写一份。
4. `-webkit-app-region` 的设置沿用原样式：`body` 为 `drag`，`.container` 为 `no-drag`。

## 10. 构建、测试与验收

### 10.1 命令

```bash
cd src-tauri
cargo test                          # 19 条单元测试
cargo clippy --all-targets          # 要求零警告
cargo tauri dev                     # 开发运行
cargo tauri build --bundles app     # 产物：target/release/bundle/macos/PureCalendar.app
```

需要 `cargo install tauri-cli --version "^2"`。如果运行环境的 `~/.cargo` 不可写（沙箱），先 `export CARGO_HOME=$HOME/.cache/cargo-home`。重新生成应用图标：`cargo tauri icon icon-source.png`，生成后删除 `icons/android`、`icons/ios`、`Square*.png`、`StoreLogo.png`、`64x64.png`、`icon.ico`（只保留 macOS 需要的）。

### 10.2 必须通过的测试断言

| 输入 | 期望 |
| --- | --- |
| 2026-02-17 农历 | 正月初一，生肖「马」 |
| 2025-07-25 农历月名 | 闰六月 |
| 2026-01-07 农历月名 / 日 | 冬月 / 十九；`today_info.lunar_text` = `冬月十九 蛇年` |
| 2026-02-16 农历 | 腊月廿九（该年腊月只有 29 天，不是三十） |
| 2026-01-07 的 `spring_days` | 41 |
| 2026-02-17 的 `spring_days` | 0（春节当天） |
| 2026-12-22 的 `spring_days` | 46（取明年 02-06） |
| 2040-01-01 的 `spring_days` | `null` |
| `month_view(2026, 1, 今天=2026-01-07)` | `title="2026年1月"`；42 格；`cells[0].day=29` 且 `other_month`；`cells[3].day=1`；恰有 1 个 `today`（day=7）；`cells[5]`、`cells[6]` 是周末，`cells[4]` 不是 |
| `month_view(2025, 12, 今天=2026-01-01)` | 没有任何 `today` |
| 2026-01-01 的 holiday | `kind="legal"`、`name="元旦"` |
| 2026-02-18 的 holiday | `kind="legal"`、`name=""` |
| 2026-12-22、2026-02-04、2027-01-05 的节气 | 冬至、立春、小寒；2026-12-23 为 `None` |
| `month_view(2026, 12, ...)` 里 `!other_month` 且有节气的格子 | 恰为 `[(7,"大雪"), (22,"冬至")]` |
| 1901–2099 每一天的农历转换 | 不 panic，月名和生肖非空，且出现过「三十」 |
| 抽样 1901、1984、2000、2026、2027、2050、2099 每年 | 恰有 24 个互不相同的节气 |
| `month_view(2026, 13, …)`、`(1800, 1, …)`、`(2100, 1, …)` | 返回 `Err` |
| `month_view(2026, 1, 今天=2026-01-07, 周日起始)` | 42 格；`cells[0].day=28` 且 `other_month`（2025-12-28 是周日）；`cells[4].day=1`；每行第 0 列和第 6 列都是 `weekend`，第 1–5 列都不是；恰有 1 个 `today` |
| `month_view(2026, 2, 今天=2026-02-01, 周日起始)` | 2026-02-01 是周日：`cells[0].day=1` 且 `!other_month`；同月周一起始时 1 日在 `cells[6]` |
| 对 2026-01、02、03、2027-01、2024-09、2025-06 分别用两种起始日 | `!other_month` 的日期序列完全相同，只有补位格不同 |
| `Settings::default()` | `tray_style=Full`、`week_start=Monday` |
| `Settings` 序列化 | `{"tray_style":"compact","week_start":"sunday"}` |
| 解析 `{}`、`{"week_start":"sunday"}`、`{"future":1,"tray_style":"compact"}` | 都成功；缺失字段取默认，未知字段忽略 |
| 解析 `{"tray_style":"dog"}` | 返回错误（调用方 `load` 会回退默认值） |
| 解析 `{"tray_icon":"date","week_start":"sunday"}`（旧版本写入的字段） | 成功，`tray_style=Full`、`week_start=Sunday`。此行为已手工验证，目前没有对应的单元测试，重构时建议补上 |

### 10.3 人工验收清单

- 状态栏出现奔跑的猫和 `YYYY年MM月DD日 HH:MM:SS 周X`，时间每秒走动。
- 点击图标弹出面板，位于图标下方居中；再点一下关闭，不会立刻重新弹出。
- 点击面板外部，面板消失。
- 翻到 2027 年 1 月，没有横向滚动条，31 号显示「班」徽章。
- 2026 年 12 月 7 日显示「大雪」，22 日（蓝底今天）显示「冬至」。
- 三种主题切换后重启仍保持。
- 开关「开机启动」后，`~/Library/LaunchAgents` 出现对应 plist；关闭后消失。
- Dock 里没有图标，`.app` 体积约 3.7 MB。
- 设置里把「状态栏样式」切到「小图标」：状态栏只剩一个带今天几号的日历图标，**没有任何文字**，浅色和深色菜单栏下都清晰；切回「猫 + 时间」后猫动画和日期时间文字都恢复。切换 200 ms 内生效。
- 把「每周开始于」切到「周日」：周标题变成「日一二三四五六」，网格第一列是周日，翻月后仍保持；切回「周一」恢复。
- 小图标样式下点击日历图标，面板同样弹出，位于图标下方居中。
- 以上两项设置在退出并重新打开后保持。
- 设置面板展开时 4 行完整显示，面板没有纵向滚动条。

已在真机菜单栏截图确认：完整样式是猫加日期时间文字，小图标样式只有一个日历图标、没有文字（用不运行本应用的基线截图对照，确认这个图标是本应用添加的）。上面其余条目是需要你在真机上点一遍的人工检查项。

## 11. 尚未验证的事项

下面这些在当前环境没法确认，实现时请重点测：

- 真实 Tauri 窗口里，前端通过 `window.__TAURI__.core.invoke` 调用 9 个命令是否都正常，尤其是点击两个新设置按钮后，设置是否真的写盘、托盘是否真的切换。目前只用无头 Chrome 配合 stub 验证过渲染，用冒烟测试验证过进程在各种设置下不崩溃、损坏的设置文件会回退默认。
- 设置面板里改完设置后，是否需要在面板重新打开时才能看到周标题变化（当前是点击后立即重绘，未在真窗口里确认）。
- 托盘猫图标的实际显示大小。原项目加载 16×16 并让 Electron 自动取 `@2x`，这里直接使用 32×32，没确认与原版同样大。
- 开机启动开关的实际写入和重启后行为。
- 多显示器下面板定位，以及小图标样式（状态项很窄）下面板是否仍然居中对齐。
- x64 构建、DMG 构建、签名与公证（当前未签名，在其他机器上会被 Gatekeeper 拦截）。

## 12. 重构时可以做和不要做

可以做：

- 在不改变第 5 节命令契约的前提下重构 Rust 内部结构，例如把 `calendar.rs` 拆成多个模块。
- 把节假日数据改成运行时可更新（需新增读取外部文件的逻辑和失败回退）。
- 空闲时偏高的 CPU（实测约 6% 单核）：猫动画 200 ms、标题 1 秒、面板定时器 1 秒是可能的来源，但没有用 profiler 分项验证，优化前先测量。上面的 6% 是在完整样式下测的，小图标样式下后台线程只在换日期时才改图，没有单独测过。

不要做：

- 不要把日期、农历、节假日的计算搬回前端。
- 不要加回 Windows 或移动端支持。
- 不要给 `style.css` 做大改版，除非明确要换视觉设计。
- 不要用 `LunarMonth::get_name()` 显示月份。
- 不要把 `1fr` 改回网格列定义。
- 不要给前端加 Node 集成或放宽 CSP。

## 13. 参考
- tyme4rs：[https://crates.io/crates/tyme4rs](https://crates.io/crates/tyme4rs)。

---