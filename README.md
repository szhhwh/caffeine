# Caffeine

Windows 系统托盘应用，用于阻止系统或屏幕自动休眠。

## 功能

- 左键单击托盘图标开关唤醒功能，开启时显示棕色热咖啡，关闭时显示灰色咖啡杯
- 右键单击选择模式，重新开启时恢复上次的模式和未用完的计时
- 无限保持屏幕和系统唤醒
- 30 分钟、1 小时、2 小时定时模式
- 允许屏幕熄灭，但保持系统运行
- 临时阻止笔记本合盖睡眠
- Windows 开机自启动
- 原生 Windows 托盘菜单和通知区域图标

## 技术栈

- Rust
- Win32 API
- `windows-sys`
- `winresource`

程序不使用 Python、WebView、GPU 窗口框架或托管运行时。

## 开发

需要安装 `mise`。

```powershell
mise install
mise exec -- cargo run
```

图标已随源码提供。修改杯形或配色后，在 Windows 上运行 `pwsh -File assets/draw-icons.ps1` 重新生成两套多尺寸 ICO。

### 源码结构

- `src/main.rs` 负责单实例检查、隐藏窗口和 Windows 消息循环。
- `src/app.rs` 协调用户操作、系统定时器、电源请求和托盘刷新。
- `src/mode.rs` 定义唤醒模式和倒计时规则，可独立测试。
- `src/tray.rs` 管理托盘图标和提示文字，`src/menu.rs` 管理右键菜单及命令映射。
- `src/config.rs` 读写上次使用的模式和剩余时间，`src/autostart.rs` 管理开机自启动。
- `src/power.rs` 管理唤醒请求，以及合盖电源设置的备份与恢复。

## 构建

```powershell
mise exec -- cargo build --release
```

生成文件：

```text
target\release\Caffeine.exe
```

## 构建安装包

先构建 Release，再用 Inno Setup 编译 `installer.iss`。

```powershell
mise exec -- cargo build --release
iscc installer.iss
```

## 系统要求

- Windows 10 或 Windows 11
- x64
