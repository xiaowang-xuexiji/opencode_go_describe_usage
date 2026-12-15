<p align="center">
  <img src="assets/logo-preview.png" width="120" alt="OpenCode Go 用量监控 Logo">
</p>

<h1 align="center">OpenCode Go 用量监控</h1>

<p align="center"><code>opencode-go-monitor</code> · 在 Windows 桌面查看 OpenCode Go 订阅用量，无需打开浏览器。</p>

<p align="center">
  <img alt="Rust 2021" src="https://img.shields.io/badge/Rust-2021-000000?logo=rust&logoColor=white">
  <img alt="Windows 10/11" src="https://img.shields.io/badge/Windows-10%2F11-0078D4?logo=windows&logoColor=white">
  <img alt="eframe 0.38" src="https://img.shields.io/badge/eframe-0.38-2F81F7">
</p>

## 简介

`opencode-go-monitor` 是一个原生 Windows 桌面应用：右上角 × 可设置为直接退出，或隐藏窗口并收进系统托盘。主窗口可自由调整大小与最大化；此外提供一个可停靠、始终置顶的「灵动岛」悬浮面板，透明无边框、浅色玻璃质感，点击胶囊（或在开启「自动收起」时悬停）即可展开查看所有账户的配额与设置。它通过 OpenCode Go 的用量接口读取滚动、每周与月度配额，支持同时管理多个 API Key，并把结果直接绘制在 eframe/egui 界面中。API Key 使用 Windows DPAPI 加密保存，解密后的明文只在进程内存中出现。

## 功能特性

- **多账号管理**：侧栏保存多个账户与 API Key，可随时新增、编辑、删除并切换；启动时恢复上次选中的账户。
- **三档用量**：展示 `rolling`（5 小时）、`weekly`、`monthly` 三项配额，以及每项的重置时间与剩余天数。接口只提供三档配额百分比，不提供套餐绝对额度、今日 / 近 7 日 Token 与费用；灵动岛中对应的今日 Token / 近 7 日 / 费用槽位统一显示 `—`，不做推算或占位数据。
- **自动与手动刷新**：每 60 秒轮询一次，界面底部显示倒计时；也可点击「刷新」「立即刷新」或状态栏的「立即同步」立即发起一轮请求；刷新进行中再次触发会排队，本轮结束后自动补跑。
- **阈值分级配色**：按已用百分比分级——达到 80% 显示警告色，达到 100% 或接口返回 `rate-limited` 显示危险色；剩余百分比由 `100 - percent` 向下取整得到。
- **端点自动回退**：优先请求 `/inference/go/v1/usage`，仅在返回 404/405 时切换到 `/zen/go/v1/usage`；401、403、429、5xx 等错误不会触发回退。
- **本地缓存与离线展示**：每轮成功结果写入配置；启动时先显示上次缓存并标注，请求失败时保留上一次成功数据，不会清空界面。
- **密钥安全**：API Key 经 Windows DPAPI（当前用户范围 + 固定 entropy）加密后以 Base64 落盘，解密结果仅驻留内存；错误信息与日志不包含明文 Key。
- **可调整窗口**：主窗口可自由缩放与最大化，最小内框 760×600；侧栏保持固定宽度，内容区、KPI、卡片与表格按窗口宽度重排，不会重叠或越界。窗口尺寸与位置在退出时保存、下次启动恢复。
- **灵动岛悬浮面板**：默认开启。一个透明无边框、浅色玻璃质感的置顶面板，按主窗口所在显示器的工作区定位。支持顶部 / 左侧 / 右侧 / 底部四档停靠。开启「自动收起」时，鼠标悬停约 140ms 自动展开、指针离开面板立即收起（不等待也不区分页签）；任何时候点击胶囊都会展开（形变约 240ms），点击面板右上角的收起按钮或按 `Esc` 可收回。四条停靠边共用同一套展开尺寸（与顶部一致：宽 520–700、高 352；窄工作区按工作区宽度收窄到 320–500 并加高到 380–540），停靠只改变面板位置；展开面板宽度小于 520 时退化为单列。展开后含用量、账户、同步三个导航页与设置页：设置页可关闭灵动岛、切换停靠位置、开关自动收起以及「打开主窗口」。点击用量页的服务列或账户页的账户行会前置主窗口并切换到对应账户。
- **收起胶囊**：收起态只显示状态圆点、月度额度环形进度、时钟与展开箭头，不再显示账户数量文字（无账户或首次同步中显示状态文字）；环形进度最多 5 个、包含月度额度已用完的账户（用完的环整个描红、环内数字为 0），按剩余降序排列，其余环内标注剩余百分比；顶部 / 底部停靠时横排、左侧 / 右侧停靠时竖排。点击整块胶囊即展开。
- **桌面集成**：单实例互斥锁（重复启动会唤醒已有窗口）、Per-Monitor V2 DPI 感知、深色标题栏、主窗口尺寸与位置记忆（位置仅在仍与显示器工作区相交至少 80×40 时恢复，尺寸不小于 760×600）。
- **× 行为可选**：默认「退出程序」，也可切换为「最小化到托盘」。收进托盘时主窗口与灵动岛一起隐藏，通知区域出现托盘图标；左键点击图标恢复窗口，右键菜单提供「打开主窗口」与「退出」。explorer 重启后会重新注册图标。
- **总览页**：账户数大于 1 时出现，可在表格与卡片两种布局间切换，并支持健康度筛选、剩余天数排序与账户搜索。

## 截图

以下均为应用实际运行的界面（4 个示例账户、深色主题）；截图使用演示数据，账户名称为示例名称，API Key 为占位值且已遮挡。

### 总览

一屏对比所有账户的 5 小时、每周与月度余量，支持健康度筛选、剩余天数排序，以及表格与卡片两种布局切换。

![总览页](docs/screenshots/overview.png)

### 用量看板

单个账户的套餐剩余天数、三档额度进度与重置时间，底部为 API Key 管理与后台轮询状态；侧栏提供灵动岛开关、停靠位置、× 行为与「+ 添加账户」入口。

![用量看板](docs/screenshots/dashboard.png)

### 添加账户

填写账户名称并粘贴 API Key，保存后立即发起第一轮请求。

![添加账户表单](docs/screenshots/form.png)

### 灵动岛

展开后的灵动岛（账户页）：浅色玻璃面板列出每个示例账户的健康状态、月度剩余百分比与重置时间；右上角可刷新、进入设置、切换用量 / 账户 / 同步页或收起，点击账户行会前置主窗口并打开对应账户。

![灵动岛](docs/screenshots/island.png)

界面设计评审稿位于 [`design/management-page-demo.html`](design/management-page-demo.html)，它用静态 HTML 描述布局、配色与组件状态，是设计演示而非运行截图。

## 快速开始

### 环境要求

- Windows 10 / 11（x64）
- Rust stable，MSVC toolchain
- Visual Studio Build Tools 的「使用 C++ 的桌面开发」工作负载（提供链接器与 Windows SDK，`build.rs` 需要其中的 `rc.exe`）

### 构建与运行

```powershell
cargo build --release
.\target\release\opencode-go-monitor.exe
```

`build.rs` 通过 `embed-resource` 编译 `assets/app.rc`，把 `assets/app.ico` 与版本信息嵌入可执行文件。

也可以直接从 [v1.0.0 Release](https://github.com/xiaowang-xuexiji/opencode_go_describe_usage/releases/tag/v1.0.0) 下载已编译的 `opencode-go-monitor.exe`。

### 测试

```powershell
cargo test
```

单元测试位于各模块的 `#[cfg(test)]` 中，覆盖用量解析、阈值、端点回退、配置读写与加解密辅助逻辑。

## 使用说明

1. 首次启动且没有账户时，应用直接进入表单页；填写账户名称，粘贴 OpenCode Go 的 API Key（可在 `opencode.ai/console` 的 API Keys 页面创建），然后保存。
2. 保存后立即开始第一轮请求；此后每 60 秒自动刷新，也可点击「刷新」「立即刷新」或底部状态栏的「立即同步」手动触发。
3. 通过侧栏继续添加账户；账户数大于 1 时会出现「总览」入口，可集中对比各账户配额。账户列表下方依次是：「灵动岛」开关（控制灵动岛显示）、「退出程序 / 最小化到托盘」两段按钮（决定右上角 × 的行为）、顶部 / 左侧 / 右侧 / 底部四个停靠图标，以及最底部的「+ 添加账户」按钮；切换停靠位置后立即生效。
4. 主窗口可直接拖拽边缘调整大小或最大化；退出时保存内框尺寸与位置，下次启动恢复（小于 760×600 的保存值按最小值处理）。
5. 配置保存在 `%APPDATA%\OpenCodeGoMonitor\config.json`；若 `APPDATA` 不可用，则回退到 `%USERPROFILE%\.opencode-go-monitor\config.json`。窗口位置与尺寸（`window_x` / `window_y` / `window_w` / `window_h`）与灵动岛设置保存在同一份 `config.json` 中：`island_enabled` 控制是否显示（默认 `true`），`island_anchor` 取 `top` / `left` / `right` / `bottom`（默认 `top`），`island_auto_collapse` 控制鼠标离开后是否自动收起（默认 `true`），`close_action` 取 `exit` / `tray`（默认 `exit`，即点击 × 直接退出）。旧版本配置中遗留的独立小窗状态字段会被忽略，缺失的新字段按默认值填充。
6. 配置文件无法解析或版本不匹配时，会重命名为 `config.corrupt-YYYYMMDD-HHMMSS.json` 备份，然后以空配置启动；旧版本配置缺少新增字段时仍可正常加载。
7. 若已保存的 Key 无法被当前 Windows 用户解密，应用会提示重新输入，不会回退到明文。

## 数据与隐私

- API Key 使用 Windows DPAPI 的 `CryptProtectData` 加密，作用域为当前 Windows 用户，并附加应用固定 entropy；配置文件中只保存 Base64 密文。
- 明文 Key 只在进程内存中使用，不写入磁盘、不写入日志，也不会出现在错误提示里。
- 唯一的对外网络请求是 HTTPS 到 `opencode.ai:443`，依次尝试 `/inference/go/v1/usage` 与 `/zen/go/v1/usage`；请求通过 WinHTTP 发起，启用 TLS 1.2/1.3。
- 请求会携带本地随机生成的 `install_id` 作为 `x-opencode-session` 请求头；该值保存在配置中，用于区分安装实例。
- 应用不包含遥测、崩溃上报或自动更新检查。

## 项目结构

| 路径 | 职责 |
| --- | --- |
| `src/main.rs` | Win32 启动流程：DPI 感知、单实例互斥、窗口尺寸/位置校验与恢复、深色标题栏、eframe 入口 |
| `src/app.rs` | 应用状态与视图切换、灵动岛状态与视口入口、60 秒轮询调度、工作线程通信、缓存合并、配置保存 |
| `src/ui.rs` | egui 渲染：Dashboard、总览、表单、侧栏开关与停靠图标、× 行为、响应式几何、主题 |
| `src/tray.rs` | 系统托盘：隐藏宿主窗口、`Shell_NotifyIconW` 图标与右键菜单、explorer 重启重注册 |
| `src/island/` | 灵动岛：视口宿主与状态机、几何、统一服务快照、视觉组件、面板与 Win32 平台调用 |
| `src/http.rs` | WinHTTP 客户端：TLS、请求头、状态码到中文错误的映射、端点回退 |
| `src/usage.rs` | `usage` 数据模型、JSON 解析、剩余百分比与 80/100 阈值、时间文案 |
| `src/crypto.rs` | Windows DPAPI 加解密 API Key |
| `src/config.rs` | 配置路径、读写、损坏备份、`install_id` 与账户 ID 生成 |
| `build.rs` | 通过 `embed-resource` 嵌入图标与版本资源 |
| `assets/` | 图标、Logo 源文件、GDI 绘制规范与图标生成脚本 |
| `design/` | 界面设计评审稿（静态 HTML） |

## 架构

```mermaid
flowchart LR
    subgraph UI["UI 线程 · eframe / egui"]
        A["Dashboard / 总览 / 表单"] --> B["App 状态<br/>accounts · usage · view"]
    end

    B -- "start_cycle()<br/>每 60 秒或手动" --> C["worker 线程<br/>usage-fetch"]
    C --> D["WinHTTP<br/>TLS 1.2 / 1.3"]
    D -- "HTTPS" --> E[("opencode.ai:443<br/>/inference/go/v1/usage<br/>/zen/go/v1/usage")]
    E -- "usage JSON" --> C
    C -- "mpsc WorkerMsg" --> B

    B -- "API Key" --> G["crypto.rs<br/>Windows DPAPI"]
    G -- "api_key_enc" --> F["config.rs<br/>config.json"]
    F -- "api_key_enc" --> G
    G -- "仅内存明文" --> B
    F -- "last_usage 缓存" --> B
```

UI 线程只负责绘制与交互；网络请求在独立的 `usage-fetch` 线程中串行执行，结果通过 channel 回到 UI 线程。配置写入沿用同一份 `Config`，其中账户的 `last_usage` / `last_updated` 即离线缓存。

## 设计资源

| 文件 | 说明 |
| --- | --- |
| [`assets/logo.svg`](assets/logo.svg) | Logo 矢量源文件 |
| [`assets/logo-preview.png`](assets/logo-preview.png) | 位图预览，本 README 顶部使用 |
| [`assets/logo-spec.md`](assets/logo-spec.md) | Logo 的 GDI 实现契约：三色调色板（`#161B22` / `#21262D` / `#2F81F7`）、65% 圆环与几何尺寸 |
| [`assets/generate_icons.py`](assets/generate_icons.py) | 从矢量源生成 `app.ico` 各尺寸位图 |
| [`assets/app.rc`](assets/app.rc) / [`assets/app.ico`](assets/app.ico) | 编译期嵌入的图标与版本信息 |
| [`design/management-page-demo.html`](design/management-page-demo.html) | 界面设计评审稿（非运行时截图） |

## 构建配置

`Cargo.toml` 的 release profile 以体积为目标：

```toml
[profile.release]
opt-level = "z"
lto = true
codegen-units = 1
strip = true
```

`opt-level = "z"` 优先压缩代码体积，LTO 与单 codegen unit 减少跨单元冗余，`strip = true` 去除符号信息。调试构建（`cargo build`）不受此配置影响。

## 许可证

本仓库目前未声明任何许可证，也未附带 `LICENSE` 文件。在未明确授权的情况下，默认保留所有权利（All rights reserved）。
