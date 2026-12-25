# miniserve-gui

[English](README.md) | 简体中文

为 [miniserve](https://github.com/svenstaro/miniserve) 提供轻量级跨平台图形化客户端，基于纯 Rust 和 [gpui-kit](https://github.com/longbridge/gpui-kit) 原生渲染构建。

![Screenshot](screenshot.png)

## 功能特性

- ✅ **纯 Rust 原生界面** - 基于 `gpui-kit` GPU 加速渲染，无需 WebView 与 Node.js 运行时
- ✅ **引擎自动管理** - 自动检测/下载最新版本的 `miniserve` 二进制文件
- ✅ **可视化配置** - 支持常用 `miniserve` CLI 参数图形化配置与分享路径历史记录
- ✅ **服务控制** - 一键启动/重启/停止服务，实时查看监听地址与合批日志
- ✅ **二维码分享** - 内存即时生成二维码，移动端扫码即访问
- ✅ **配置持久化** - 全部参数（含语言、主题、静默启动、路径历史）统一自动保存到 `config.json`
- ✅ **多语言支持** - 自动检测系统语言（非中文默认英文），支持在设置中实时切换中/英文
- ✅ **系统托盘与开机自启** - 关窗最小化到托盘、单实例唤醒、开机自启与可选静默启动
- ✅ **自动更新** - 代理失败自动回退直连、minisign 验签，支持 Windows 安装版/便携版与 Linux AppImage

## 下载

从 [Releases](https://github.com/ISuuuu/miniserve-gui/releases) 下载最新版本：

| 平台        | 安装版                   | 便携版 (Portable)              |
| ----------- | ------------------------ | ------------------------------ |
| **Windows** | `-setup.exe` (NSIS)      | `_portable_x64.zip` (自动更新) |
| **Linux**   | `.deb` (系统安装包)      | `.AppImage` (通用便携版)       |

## 支持的参数

| 分类     | 参数               | 说明                                                          |
| -------- | ------------------ | ------------------------------------------------------------- |
| 基础运行 | `PATH`             | 要分享的文件夹路径（支持历史记录浮层）                        |
|          | `-p, --port`       | 服务端口（默认 `8080`，支持 `1~65535`）                       |
|          | `-i, --interfaces` | 绑定网卡（`::` 双栈或 `127.0.0.1`）                           |
| 安全控制 | `-a, --auth`       | 用户名:密码 HTTP 认证                                         |
|          | `-u, --upload`     | 允许访客上传文件                                              |
|          | `-u -U`            | 允许创建目录                                                  |
| 界面展示 | `--color-scheme`   | 配色主题（`squirrel`, `archlinux`, `ayu-dark`, `zenburn`, `monokai`） |
|          | `--title`          | 自定义网页标题                                                |
| 高级进阶 | `-H, --hidden`     | 显示以 `.` 开头的隐藏文件                                     |
|          | `--random-route`   | 随机路径后缀                                                  |
|          | `--readme`         | 自动渲染目录中的 `README.md`                                  |
|          | `-z`               | 允许打包下载 ZIP                                              |
|          | `--enable-webdav`  | 启用 WebDAV 协议支持                                          |

## 技术栈

- **界面**：[gpui-kit](https://github.com/longbridge/gpui-kit)（纯 Rust GPU 渲染，无 WebView / Node.js 运行时）
- **托盘**：`tray-icon`（Windows 原生 Win32；Linux 采用零 GTK 依赖的 `ksni` D-Bus）
- **核心**：纯 Rust（`tokio`、`reqwest`、`qrcode`、`image`、`minisign-verify`、`sysproxy`）
- **引擎**：[miniserve](https://github.com/svenstaro/miniserve)

## 项目结构

```text
├── Cargo.toml                      # Workspace 根配置
├── crates/
│   ├── miniserve-core/             # 纯 Rust 核心库（零 GUI 依赖）
│   │   └── src/
│   │       ├── config.rs           # ServerConfig 读写与旧配置兼容
│   │       ├── state.rs            # AppState、AppEvent、状态类型
│   │       ├── engine.rs           # miniserve 引擎检测与下载
│   │       ├── server.rs           # 子进程启停与日志合批
│   │       ├── http.rs             # 代理检测与回退直连下载
│   │       ├── autostart.rs        # Windows Run / Linux XDG 自启
│   │       ├── job_object.rs       # Windows Job Object 清理
│   │       ├── portable_updater.rs # 便携版 zip 更新与 helper 协议
│   │       ├── updater.rs          # 清单拉取、minisign 验签与安装
│   │       ├── qr.rs               # 内存二维码图像生成
│   │       ├── i18n.rs             # 中英文文案与错误码翻译
│   │       └── utils.rs            # 路径解析、校验、IP 与参数构建
│   ├── miniserve-app/              # 桌面可执行文件（miniserve-gui）
│   │   ├── build.rs                # Windows 图标与元信息嵌入
│   │   └── src/
│   │       ├── main.rs             # helper 入口拦截、单实例与启动
│   │       ├── app.rs              # 根视图与异步事件循环
│   │       ├── assets.rs           # 编译期内嵌图标资源
│   │       ├── single_instance.rs  # 单实例锁与 Named Pipe / Unix Socket 唤醒
│   │       ├── tray.rs             # 系统托盘与多语言菜单刷新
│   │       ├── window_ctrl.rs      # 窗口显示/隐藏/激活辅助
│   │       └── ui/                 # 顶栏、配置、状态卡、日志、设置/关于弹窗
│   └── release-tool/               # 纯 Rust 签名与版本号同步工具
├── packaging/
│   ├── icons/                      # 应用图标（32x32、128x128、ico、png）
│   ├── windows/nsis/installer.nsi
│   └── linux/                      # .desktop、metainfo、deb/AppImage 脚本
└── .github/workflows/
    ├── release.yml                 # 自动发布、签名与生成 latest.json
    └── build-linux.yml             # 手动触发 Linux 打包测试工作流
```

## 开发

### 环境要求

- Rust（stable 工具链）
- **Linux 额外开发依赖**（Ubuntu/Debian）：

```bash
sudo apt-get install -y \
  libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libwayland-dev \
  libvulkan-dev libfontconfig1-dev libdbus-1-dev pkg-config
```

### 运行开发版

```bash
cargo run -p miniserve-app
```

### 测试与检查

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

### 发布构建

```bash
cargo build --release -p miniserve-app
```

单文件产物位于 `target/release/miniserve-gui(.exe)`。

## 从旧版 Tauri 升级说明

- 既有 `config.json` 与已下载的 `miniserve` 引擎完全兼容，存放路径保持不变。
- 旧版 Tauri 发布版（Windows NSIS 安装版、Windows 便携版、Linux AppImage）均支持通过既有更新协议原地自动更新到 `gpui-kit` 新版。
- **注意**：原保存在 WebView `localStorage` 中的 3 项偏好（**界面语言**、**深浅色主题**、**静默启动**）在去掉 WebView 后无法读取，首次升级会恢复默认值，之后统一持久化至 `config.json`。若旧版同时开启了「开机启动」与「静默启动」，升级后需在设置中重新开启「静默启动」。
- **Linux 运行环境提示**：新版基于 `gpui-kit` GPU 渲染，Linux 下运行 `.AppImage` 或 `.deb` 需系统具备 `libvulkan1`（及可用 Vulkan 驱动，无独立 GPU / 虚拟机环境可安装 Mesa lavapipe / `mesa-vulkan-drivers`）以及 `libxkbcommon-x11-0`、`libxcb1`、`libwayland-client0`、`libfontconfig1`、`libdbus-1-3` 等基础库。

## 配置文件位置

引擎二进制:

- **Windows（安装版）**: `%LOCALAPPDATA%/miniserve-gui/bin/miniserve.exe`
- **Windows（便携版）**: `<程序目录>/data/bin/miniserve.exe`
- **Linux/macOS**: `~/.local/share/miniserve-gui/bin/miniserve`

配置 JSON:

- **Windows（安装版）**: `%APPDATA%/miniserve-gui/config.json`
- **Windows（便携版）**: `<程序目录>/data/config.json`
- **Linux/macOS**: `~/.config/miniserve-gui/config.json`

## 许可证

MIT
