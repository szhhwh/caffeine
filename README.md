# Caffeine

Windows 系统托盘应用，用于阻止系统或屏幕自动休眠。

## 功能

- 左键单击托盘图标切换开关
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
