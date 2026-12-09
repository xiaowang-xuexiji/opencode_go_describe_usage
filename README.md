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

`opencode-go-monitor` 是一个原生 Windows 桌面应用（不驻留系统托盘）。主窗口可自由调整大小与最大化，并可另开一个置顶的「悬浮总览」小窗。它通过 OpenCode Go 的用量接口读取滚动、每周与月度配额，支持同时管理多个 API Key，并把结果直接绘制在 eframe/egui 界面中。API Key 使用 Windows DPAPI 加密保存，解密后的明文只在进程内存中出现。

## 功能特性

- **多账号管理**：侧栏保存多个账户与 API Key，可随时新增、编辑、删除并切换；启动时恢复上次选中的账户。
- **三档用量**：展示 `rolling`（5 小时）、`weekly`、`monthly` 三项配额，以及每项的重置时间与剩余天数。
- **自动与手动刷新**：每 60 秒轮询一次，界面底部显示倒计时；也可点击「刷新」立即发起一轮请求，刷新进行中再次点击会排队。
- **阈值分级配色**：按已用百分比分级——达到 80% 显示警告色，达到 100% 或接口返回 `rate-limited` 显示危险色；剩余百分比由 `100 - percent` 向下取整得到。
- **端点自动回退**：优先请求 `/inference/go/v1/usage`，仅在返回 404/405 时切换到 `/zen/go/v1/usage`；401、403、429、5xx 等错误不会触发回退。
- **本地缓存与离线展示**：每轮成功结果写入配置；启动时先显示上次缓存并标注，请求失败时保留上一次成功数据，不会清空界面。
- **密钥安全**：API Key 经 Windows DPAPI（当前用户范围 + 固定 entropy）加密后以 Base64 落盘，解密结果仅驻留内存；错误信息与日志不包含明文 Key。
- **可调整窗口**：主窗口可自由缩放与最大化，最小内框 760×600；侧栏保持固定宽度，内容区、KPI、卡片与表格按窗口宽度重排，不会重叠或越界。窗口尺寸与位置在退出时保存、下次启动恢复。
- **置顶悬浮总览**：侧栏底部的「悬浮总览」可打开/关闭一个独立的置顶小窗，显示所有账户的名称、状态、5 小时/每周/月度剩余百分比与重置天数；点击账户卡片会切回主窗口对应账户。开关状态、位置与尺寸随配置持久化。
- **桌面集成**：单实例互斥锁（重复启动会唤醒已有窗口）、Per-Monitor V2 DPI 感知、深色标题栏、主窗口与悬浮窗的位置记忆（仅在仍与显示器工作区相交至少 80×40 时恢复）。
- **总览页**：账户数大于 1 时出现，可在表格与卡片两种布局间切换，并支持健康度筛选、剩余天数排序与账户搜索。

## 截图

以下均为应用实际运行的界面（4 个账户、深色主题）。为保护账户隐私，截图中的账户名称已替换为示例名称，API Key 已遮挡。

### 总览

一屏对比所有账户的 5 小时、每周与月度余量，支持健康度筛选、剩余天数排序，以及表格与卡片两种布局切换。

![总览页](docs/screenshots/overview.png)

### 用量看板

单个账户的套餐剩余天数、三档额度进度与重置时间，底部为 API Key 管理与后台轮询状态。

![用量看板](docs/screenshots/dashboard.png)

### 添加账户

填写账户名称并粘贴 API Key，保存后立即发起第一轮请求。

![添加账户表单](docs/screenshots/form.png)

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

### 测试

```powershell
cargo test
```

单元测试位于各模块的 `#[cfg(test)]` 中，覆盖用量解析、阈值、端点回退、配置读写与加解密辅助逻辑。

## 使用说明

1. 首次启动且没有账户时，应用直接进入表单页；填写账户名称，粘贴 OpenCode Go 的 API Key（可在 `opencode.ai/console` 的 API Keys 页面创建），然后保存。
2. 保存后立即开始第一轮请求；此后每 60 秒自动刷新，也可点击「刷新」手动触发。
3. 通过侧栏添加更多账户；账户数大于 1 时会出现「总览」入口，可集中对比各账户配额。任何账户数量下都可点击侧栏底部的「悬浮总览」，打开一个始终置顶的小窗快速查看所有账户余量。
4. 主窗口可直接拖拽边缘调整大小或最大化；退出时保存内框尺寸与位置，下次启动恢复（小于 760×600 的保存值按最小值处理）。
5. 配置保存在 `%APPDATA%\OpenCodeGoMonitor\config.json`；若 `APPDATA` 不可用，则回退到 `%USERPROFILE%\.opencode-go-monitor\config.json`。窗口位置与尺寸（`window_x` / `window_y` / `window_w` / `window_h`）和悬浮总览状态（`popup_open` / `popup_x` / `popup_y` / `popup_w` / `popup_h`）都保存在同一份 `config.json` 中。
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
| `src/app.rs` | 应用状态与视图切换、悬浮总览视口宿主、60 秒轮询调度、工作线程通信、缓存合并、配置保存 |
| `src/ui.rs` | egui 渲染：Dashboard、总览、表单、悬浮总览、响应式几何、主题 |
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
