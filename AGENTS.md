# AGENTS.md - 开发指南

## 项目概述

纯 Rust + `gpui-kit` 跨平台桌面应用，为 [miniserve](https://github.com/svenstaro/miniserve) 提供图形化界面（无 WebView 与 Node.js 运行时）。
- **GUI**: `gpui-kit 1.1.0`（GPU 加速渲染，`component` + `assets`）
- **系统托盘**: `tray-icon 0.29`（Windows 原生 Win32；Linux `ksni` 纯 D-Bus，零 GTK 依赖）
- **核心架构**: Cargo Workspace（`miniserve-core` + `miniserve-app` + `release-tool`）

## 编码指导原则 (Coding Guidelines)

**权衡：** 这些原则倾向于谨慎而非速度。对于微不足道的任务，请自行判断。

### 1. 编码前思考 (Think Before Coding)

**不要假设。不要隐瞒困惑。展现权衡。**

- **明确陈述你的假设**：如果不确定，请进行询问。
- **展现多种解释**：如果存在多种解释，请展示它们 —— 不要默默选择其中一种。
- **提倡更简单的方法**：如果有更简单的方法，请指出。在必要时进行反驳/建议。
- **停止并提问**：如果有不清楚的地方，请停下来，指出令人困惑的点，并进行询问。

### 2. 简洁第一 (Simplicity First)

**用最少的代码解决问题。不做任何投机性的编写。**

- **不要添加超出需求的功能**。
- **不要为单次使用的代码进行抽象**。
- **不要添加未要求的“灵活性”或“可配置性”**。
- **不要为不可能发生的情景编写错误处理**。
- **如果写了 200 行代码，而 50 行就能搞定，请重写**。
- **思考**：问问自己：“资深工程师会觉得这太复杂了吗？”如果是，请简化。

### 3. 外科手术式修改 (Surgical Changes)

**只改必须改动的。只清理你自己的烂摊子。**

- **不要“改进”相邻的代码、注释或格式**。
- **不要重构没有损坏/正常工作的代码**。
- **匹配现有的代码风格**，即使你有不同的习惯。
- **对于不相关的死代码，请提及 —— 不要直接删除它**。
- **清理引入的无用代码**：移除因**你的**修改而不再使用的 imports、变量或函数。
- **不要移除预先存在的死代码**，除非被明确要求。
- **检测标准**：修改的每一行都应该能直接追溯到用户的需求。

### 4. 目标驱动执行 (Goal-Driven Execution)

**定义 success 准则。循环直到验证通过。**

- **多步骤任务需陈述简短计划**：
  ```
  1. [步骤] → 验证: [检查项]
  2. [步骤] → 验证: [检查项]
  3. [步骤] → 验证: [检查项]
  ```

## 核心开发与门禁命令

```bash
cargo run -p miniserve-app                               # 运行桌面应用（debug）
cargo build --release -p miniserve-app                   # 生产构建（单文件二进制）
cargo fmt --all -- --check                               # 格式检查
cargo clippy --workspace --all-targets -- -D warnings    # 静态检查（零告警）
cargo test --workspace                                   # 全量单元测试
```

## 项目结构

```text
├── Cargo.toml                      # Workspace 根配置
├── crates/
│   ├── miniserve-core/             # 纯 Rust 业务核心（严禁引入 GUI 依赖）
│   │   └── src/
│   │       ├── lib.rs              # 模块导出与 helper 入口包装
│   │       ├── config.rs           # ServerConfig（含 language/theme/silent_start）
│   │       ├── state.rs            # AppState、AppEvent、EngineStatus、ServerStatus
│   │       ├── engine.rs           # 引擎版本探测缓存与下载
│   │       ├── server.rs           # 子进程管理、端口探测与 100ms 日志合批
│   │       ├── http.rs             # 代理规范化/检测/回退直连/流式写入
│   │       ├── autostart.rs        # Windows HKCU Run / Linux XDG autostart
│   │       ├── job_object.rs       # Windows Job Object（KILL_ON_JOB_CLOSE）
│   │       ├── portable_updater.rs # 便携版 zip 校验与 helper 替换协议
│   │       ├── updater.rs          # 清单拉取、minisign 验签与安装分发
│   │       ├── qr.rs               # 二维码内存 RGBA/PNG 生成
│   │       ├── i18n.rs             # 中英文文案与更新错误码翻译
│   │       └── utils.rs            # 路径解析、校验、IP 枚举、CLI 参数构建
│   ├── miniserve-app/              # 桌面应用二进制（miniserve-gui）
│   │   ├── build.rs                # Windows winresource 图标与元信息嵌入
│   │   └── src/
│   │       ├── main.rs             # helper 判定、单实例锁、启动 gpui_kit
│   │       ├── app.rs              # MiniserveApp 主视图、事件消费、防抖保存
│   │       ├── assets.rs           # 静态内嵌图标资源（保证单文件 exe）
│   │       ├── single_instance.rs  # 单实例锁 + Named Pipe / Unix Socket 唤醒
│   │       ├── tray.rs             # tray-icon 托盘与多语言菜单刷新
│   │       ├── window_ctrl.rs      # Windows HWND 隐藏/恢复/置顶激活
│   │       └── ui/                 # header/config_panel/status_card/log_panel/settings_modal/licenses/theme/toggle_pill
│   └── release-tool/               # 纯 Rust 签名（Tauri Base64 minisign 格式）与版本同步 CLI
├── packaging/
│   ├── icons/                      # 应用图标
│   ├── windows/nsis/installer.nsi  # NSIS 安装脚本
│   └── linux/                      # .desktop、metainfo.xml、build-deb.sh、build-appimage.sh
└── .github/workflows/
    ├── release.yml                 # Windows + Linux 自动打包签名并发布 latest.json
    └── build-linux.yml             # 手动触发 Linux 打包验证
```

## 关键架构点

- **线程与事件桥接**: `miniserve-core` 在 Tokio / 独立线程执行 IO 与子进程管理，通过 `AppEvent` channel 经 `async_channel` 推送到 `MiniserveApp` 前台消费，零轮询。
- **Windows 特殊处理**:
  - 使用 Job Object 确保 `miniserve.exe` 随父进程退出。
  - 所有子进程调用设置 `CREATE_NO_WINDOW`。
  - `build.rs` 通过 `winresource` 嵌入 `packaging/icons/icon.ico`。
- **单文件便携版**: 所有图标/SVG 均在编译期静态内嵌，禁止引入散落资源文件或外置 DLL。
- **配置统一**: 原前端 `localStorage` 的 `language`、`theme`、`silent_start` 已并入 `config.json`（均带 `#[serde(default)]`）。

## 配置文件位置

- **引擎二进制**: `%LOCALAPPDATA%/miniserve-gui/bin/miniserve.exe`（便携版：`<exe_dir>/data/bin/miniserve.exe`）
- **配置 JSON**: `%APPDATA%/miniserve-gui/config.json`（便携版：`<exe_dir>/data/config.json`）
- **Linux/macOS**: `~/.local/share/miniserve-gui/bin/` 和 `~/.config/miniserve-gui/`

## 发布与旧版自动更新兼容红线

1. **版本同步与签名**:
   ```bash
   cargo run --release -p release-tool -- sync-version vX.Y.Z
   cargo run --release -p release-tool -- sign <artifact_path>
   ```
   - 签名输出必须保持“明文 minisign Ed25519 签名 → 单行标准 Base64 编码”格式，沿用 `TAURI_SIGNING_PRIVATE_KEY`（对应公钥 Key ID `83B99EDB1151390B`）。
2. **`latest.json` 固定契约**: 平台键名必须保持 `windows-x86_64`、`windows-x86_64-portable`、`linux-x86_64`。
3. **Windows 便携版红线**:
   - zip 顶层目录固定 `miniserve-gui-portable/`，除 `data/` 外**仅允许** `miniserve-gui.exe` 与 `portable.flag`。
   - `main.rs` 第一行必须保留 `miniserve_core::run_portable_update_helper_if_requested()`。
4. **Windows NSIS 红线**: 保持 `perMachine`、卸载注册表键 `HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\miniserve-gui`，兼容 `/S`、`/D=<dir>`、`/R`。
5. **Linux AppImage 红线**: URL 必须以 `.AppImage` 结尾，继续支持 `--autostart`。

## 代码风格

- **Rust**: 标准 rustfmt 风格，零 `clippy -D warnings` 告警，使用 `log` crate 记录日志；新增逻辑必须补充对应单元测试。
- **中文约定**: 注释、提交信息与用户可见文案统一保持现有风格（界面支持 `zh-CN` / `en`）。
