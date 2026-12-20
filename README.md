<div align="center">
  <img src="src/icons/mark.svg" width="112" height="112" alt="Caffeine 图标">
</div>

<h1 align="center">Caffeine</h1>

<p align="center">
  <strong>Windows 10 / 11 x64 原生防休眠工具</strong><br>
  一键保持唤醒，也可以通过场景、跟随应用和自动化规则管理屏幕与合盖行为。托盘常驻，控制中心按需打开。
</p>

<p align="center">
  <a href="https://github.com/szhhwh/caffeine/releases/latest"><img alt="最新版本" src="https://img.shields.io/github/v/release/szhhwh/caffeine?style=flat-square&logo=github&label=release"></a>
  <a href="https://github.com/szhhwh/caffeine/actions/workflows/build.yml"><img alt="构建状态" src="https://github.com/szhhwh/caffeine/actions/workflows/build.yml/badge.svg?branch=main"></a>
  <img alt="Windows 10 / 11 x64" src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-0078D4?style=flat-square&logo=windows11&logoColor=white">
  <img alt="Rust 2024" src="https://img.shields.io/badge/Rust-2024-000000?style=flat-square&logo=rust&logoColor=white">
</p>

<p align="center">
  <a href="https://github.com/szhhwh/caffeine/releases/latest"><strong>下载最新版本</strong></a>
  · <a href="#-界面一览">界面一览</a>
  · <a href="#-核心能力">核心能力</a>
  · <a href="#-快速开始">快速开始</a>
  · <a href="#-开发与构建">开发与构建</a>
  · <a href="README.en.md">English</a>
</p>

# 🌠 界面一览

<p align="center">
  <img src=".github/images/readme/home-light-zh.png" width="410" alt="Caffeine 中文首页，显示保持唤醒开关、时长、屏幕与场景">
  <img src=".github/images/readme/scenes-light-zh.png" width="410" alt="Caffeine 中文场景菜单，列出日常使用、阅读、会议演示与夜间下载">
</p>
<p align="center"><sub><strong>首页与场景</strong> — 一键控制保持唤醒，预设场景随取随用。</sub></p>

<p align="center">
  <img src=".github/images/readme/automation-light-zh.png" width="380" alt="Caffeine 中文自动化规则页面">
  <img src=".github/images/readme/preferences-dark-zh.png" width="380" alt="Caffeine 中文深色偏好设置页面">
</p>
<p align="center"><sub><strong>自动化与偏好设置</strong> — 按进程、显示器、电源或时间自动启动场景，支持明暗主题与中英文切换。</sub></p>

# 🌟 核心能力

## 🖱️ 快捷控制与托盘

- ⚡ 点击首页的 **保持唤醒** 开关，或左键单击托盘图标，即可开启、结束、暂停或继续任务。
- ⏱️ 支持 **不限时**、**倒计时** 和 **指定结束时刻**；首页与托盘提供相同的快捷时长。
- ☕ 中键单击托盘图标，立即给本次计时 **续杯 15 分钟**。
- 🪟 关闭控制中心会释放界面进程，后台任务继续运行；需要彻底退出时，从托盘菜单退出。

## 🎬 场景预设

- 🎯 内置 **日常使用**、**阅读**、**会议演示**、**夜间下载**，也可以创建自己的场景。
- 🧩 场景统一管理时长、屏幕和合盖行为；临时调整不会改写场景或常用设置。
- 📌 将常用场景固定到托盘，排序在保存后生效。
- 🛡️ 已有任务运行时切换场景会先确认，避免误触打断当前工作。

## 🧲 跟随应用

- 🔍 按进程名或 PID 选择应用，开始跟随后，它运行多久就保持唤醒多久。
- 🧯 应用退出或计时结束，两者先发生的一项会让任务自动结束。
- 🧵 同名的新进程不会误接手；跟随应用与首页开关互不干扰。
- 🧮 多个任务同时运行时自动合并效果：只要还有一个任务要求亮屏，屏幕就会保持点亮。

## ⏰ 自动化规则

- 🔌 根据接通电源、多屏显示、进程运行或本地时间段触发场景。
- 🕒 支持每日或工作日时段、跨午夜规则，并可选 **仅接通电源时生效**。
- 🎛️ 每条规则独立启停；条件失效或场景到期即结束，待条件重新成立后再次触发。
- 📋 首页和托盘会提示 **另有 N 个任务正在保持唤醒**，可查看来源、剩余时间与合并效果，并单独结束任务。

## 🔋 电源保护与恢复

- 🪫 默认在电量低于或等于 **20%** 时触发保护，设为 `0` 可关闭。
- 🔒 合盖运行默认仅允许接电使用；修改保护设置前会提示会影响哪些任务。
- 💾 修改合盖设置前先保存原值，最后一个相关任务结束或退出时自动恢复；异常中断后下次启动会重试恢复。
- ⚠️ 合盖任务请保持设备通风，装包前先结束任务；硬件、组织策略或系统强制休眠仍可能限制唤醒。

## 🪶 原生体验与本地数据

- 🦀 Win32 后台负责托盘、电源与计时，GPUI 控制中心按需打开；空闲且无事可做时不会空跑周期定时器。
- 🌐 简体中文 / English 即时切换，支持浅色、深色、跟随系统与 **减少动画**。
- ⌨️ 完整键盘操作：方向键、`Tab` / `Shift+Tab` 切换选项，`Enter` 确认，`Esc` 关闭菜单或返回上一级。
- 🔐 进程只在本机枚举，配置与恢复备份保存在 `%APPDATA%\Caffeine`，无需账号或云服务。

# 🚀 快速开始

前往 **[Releases](https://github.com/szhhwh/caffeine/releases/latest)** 下载最新版本：

| 版本 | 文件 | 说明 |
| --- | --- | --- |
| **安装版（推荐）** | `Caffeine_Setup_<version>_x64.exe` | 从开始菜单或桌面快捷方式启动，适合日常使用 |
| **便携版** | `Caffeine_Portable_<version>_x64.zip` | 解压即用，不写入安装目录 |
| **单文件** | `Caffeine.exe` | 直接运行，或供脚本、快捷方式调用 |

> **系统要求：** Windows 10 / 11 x64。安装版、便携版和单文件版共享当前用户设置与单实例后台。

## 30 秒上手

1. 打开控制中心，点击 **保持唤醒** 开关，或左键单击托盘图标。
2. 在 **时长** 与 **屏幕** 中选择本次策略；定时模式会在开关下方显示预计结束时间。
3. 想一键切换整套设置？打开 **场景**，选择日常使用、阅读、会议演示或夜间下载。
4. 点击标题栏的 **···**，进入 **跟随应用**、**自动化**、**电源与合盖** 或 **偏好设置**。
5. 关闭控制中心只会释放界面进程；需要彻底退出时，从托盘菜单选择 **退出 Caffeine**。

## 托盘速查

| 操作 | 效果 |
| --- | --- |
| 左键单击 | 开启或结束不限时任务，暂停或继续定时任务 |
| 中键单击 | 给正在运行的计时增加 15 分钟，仅本次有效 |
| 右键单击 | 查看剩余时间，暂停、继续或结束任务，调整设置或打开控制中心 |
| 关闭控制中心 | 保留后台任务，释放界面进程 |
| 托盘菜单「退出」 | 保留定时任务进度，结束不限时和其他任务，并恢复合盖设置 |

# 🧭 使用细节

## ⏱️ 时长、暂停与续杯

- **常用设置** 记住平时选择的时长、屏幕和合盖行为；直接点击开关或左键单击托盘图标即可使用。
- **自定义时长** 可输入分钟数或本地 24 小时制结束时刻；已过去的时刻按次日处理。
- **暂停** 只适用于倒计时和指定时刻。倒计时保留剩余进度；指定时刻即使暂停也会到期。
- 运行中确认更改时长会从现在重新计时；暂停时确认更改会重置进度并保持暂停。
- **续杯 15 分钟** 只延长本次任务；不限时任务关闭后会直接结束。

## 🎬 场景与常用设置

- 场景会临时应用一组时长、屏幕和合盖设置。例如启动 **夜间下载** 后把时长改成 30 分钟并允许熄屏，场景会显示 **自定义**，但不会改写原场景或常用设置。
- 任务结束或到期后恢复常用设置；即使连续切换多个场景，也会恢复到最初的常用设置。
- 在 **场景 → 管理场景** 中可新建、重命名、编辑、排序，并将常用场景固定到托盘。
- 编辑已经启动的场景不会影响正在运行的任务；删除被自动化规则使用的场景前，需要先修改对应规则。

## 🧲 跟随应用与自动化

- **跟随应用** 默认不限时、允许熄屏、由系统管理合盖。进程退出或计时结束中先发生的一项会结束任务，相同名称的其他进程不会接手。
- **自动化** 的进程名规则会持续到最后一个同名进程退出；跨午夜时段按开始日判断工作日；启用规则会在保存时和后台重启后立即求值。
- 跟随应用和自动化任务独立运行，首页开关不会停止它们。首页和托盘的「另有 N 个任务正在保持唤醒」只统计这些任务。
- 在 **运行中的任务** 中可查看每项任务的来源、剩余时间和合并效果，也可单独结束或确认后全部结束。
- 主动结束或计时到期后，持续满足的规则需要等到条件重新成立才会再次启动。保护设置中断任务后，重新接电可继续定时任务；不限时任务、已结束的跟随应用需要重新开启或创建。

## 🔋 电源、合盖与数据

- 合盖防睡眠会临时修改当前电源方案。程序先保存原值，最后一个相关任务结束或退出时恢复；异常中断后下次启动会重试恢复，也可在 **电源与合盖** 中手动恢复。
- 卸载和升级前请先从托盘菜单退出。安装程序会等待应用退出；卸载会保留用户配置和恢复备份。
- 进程匹配只在本机完成，跟随应用任务会随后台进程退出而结束。

| 位置 | 用途 |
| --- | --- |
| `%APPDATA%\Caffeine\settings.json` | 外观、语言、常用设置、唤醒进度、场景、规则与保护设置 |
| `%APPDATA%\Caffeine\state.txt` | 旧版配置；仅在缺少 JSON 配置时读取并迁移 |
| `%APPDATA%\Caffeine\lid-settings-backup.txt` | 合盖恢复备份，恢复完成前请保留 |
| `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` | 启用登录启动后写入 `Caffeine` 值 |

# 💻 开发与构建

需要 Rust MSVC 工具链、Visual Studio C++ 生成工具和 Windows SDK；`mise.toml` 固定 Rust 版本。构建安装包需要 Inno Setup 6.5 或更高版本。

```powershell
cargo run --locked -- --ui
cargo fmt -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --release --locked -- --nocapture
cargo build --release --locked
iscc installer.iss
```

- 可执行文件输出到 `target\release\caffeine.exe`，安装包输出到 `installer_output`。
- 应用图标统一放在 `src/icons`；修改 `src/icons/mark.svg` 后运行 `pwsh -File src/icons/draw-icons.ps1` 重新生成图标。
- 发布工作流会校验标签与 EXE 版本，并打包独立 EXE、安装包和便携 ZIP。

## 实现一览

- `src/app.rs`：统一处理电源请求与命令。
- `src/automation.rs`：决定触发条件和检查频率。空闲且没有规则或待恢复操作时不启动周期定时器；启用进程名规则时约每 4 秒扫描，时间段规则约每 15 秒检查，倒计时和进程句柄约每秒更新。
- `src/ipc.rs`：通过继承管道传递命令和最新快照；只有可见的「运行中的任务」页订阅逐秒计时。
- `src/ui/`：GPUI 控制中心、自绘标题栏、菜单、表单与统一动效；调试测试用虚拟窗口检查中英文布局、点击范围、键盘导航和动画中间帧。

发布版测试覆盖页面渲染、任务生命周期、进程退出、消息边界与满载状态。无桌面测试未覆盖真实显卡、跨显示器缩放、中文输入法、物理合盖和安装卸载，发布前请在目标设备验证。

# 🤝 反馈与参与

遇到问题或有新想法，欢迎到 **[GitHub Issues](https://github.com/szhhwh/caffeine/issues)** 反馈。提交问题时附上 Windows 版本、复现步骤和预期结果，会更容易定位。

<p align="center"><sub>Caffeine · Windows 10 / 11 x64 · 本地运行 · 控制中心按需打开</sub></p>
