# Update 0.8.0 — GPUI 版：Linux 桌面客户端

> 记录时间：2026-11-26。
> 入口：`gpui-version/`（独立 workspace）。Windows/AppX 侧（`crates/*`）本版本无改动。

## 1. 本次交付

`gpui-version/` 是一个**完整可编译、可测试**的 Linux 桌面哔哩哔哩三方客户端，
UI 层用 GPUI 生态重写（`gpui-kit 0.11.0` → `gpui-pre 0.3.14` + `gpui-component 0.11.0` +
`gpui-kit-assets 0.11.0`），**接口契约与 Windows 版共用**：

- `crates/qaq-bx-core`：feed / search / reply / player / credentials / wbi / settings
- `crates/qaq-bx-plugin-login`：扫码登录（QR generate/poll + 凭据落盘）
- `api/openapi/*.yaml` + `api/fixtures/*.json`：契约与抓包锚点

功能面：首页（推荐/热门/排行）、搜索、详情（信息/分P/评论/相关推荐）、
外部播放器播放（DASH 选流）、扫码登录、设置（配色/清晰度/播放器命令/默认分栏）、
封面与头像图片缓存。逐项见 §3。

## 2. 为什么另起 workspace

父仓 `Cargo.toml` 的 `[workspace.dependencies]` 里有 Windows-only 的 path 依赖
（`windows-sys` / `windows` / `windows-reactor` → `D:/Projects/...`），Linux 上无法解析。
`gpui-version/Cargo.toml` 自带 `[workspace]`，只通过 path 依赖复用平台无关的契约层，
所以 `cargo build` 在 Linux 上零额外配置。

## 3. 代码地图（分层单向依赖，页面互不引用）

| 路径 | 职责 |
| --- | --- |
| `src/app.rs` | 启动装配：数据目录 → Services → 主题 → 窗口 |
| `src/async_rt.rs` | tokio（2 worker）↔ GPUI 的桥：`dispatch()` 丢任务、`bind()` 回前台应用 |
| `src/data.rs` | `Services`：reqwest + core 五个客户端 + 插件，一次装配全局 Arc |
| `src/models.rs` | 契约模型 → 视图模型（`VideoItem`/`VideoDetail`/`PlayTarget`），纯函数 |
| `src/brand.rs` | 颜色/文案/尺寸唯一来源 + 时长/计数/日期格式化 |
| `src/theme.rs` | 品牌令牌投影到 `gpui-component::Theme`（浅/深双套） |
| `src/imaging.rs` | 图片容器类型嗅探（png/jpeg/webp/gif/bmp/svg） |
| `src/player.rs` | 外部播放器命令模板展开 + shell 风格切词 + 启动 |
| `src/prefs.rs` | 偏好数据结构与原子落盘（`prefs-gpui.json`） |
| `src/paths.rs` | XDG 数据目录解析（`QAQ_BX_DATA_DIR` 可覆盖） |
| `src/state/{covers,session,settings}.rs` | 图片 LRU 缓存 / 登录态 / 偏好实体（事件广播） |
| `src/ui/shell.rs` | 外壳：左侧导航 + 顶栏 + 页面宿主 + 详情路由（`OpenVideo` 事件） |
| `src/ui/{home,search,detail,login,settings}.rs` | 五个页面 |
| `src/ui/widgets.rs` | 视频卡 / 封面 / 骨架 / 空态 / 错误条 / 响应式网格 |
| `src/selfcheck.rs` | 无图形环境装配自检（`--selfcheck`） |

## 4. 验证证据（本机实测，Linux x86_64 / Arch）

```
cargo check                                  # 0 error / 0 warning
cargo test                                   # 56 通过
  ├─ 单元 48：prefs(6) player(6) imaging(5) models(4) paths(3) brand(3)
  │           assets(3) theme(3) ui-mod(2) ui/widgets(2) state/settings(2)
  │           state/covers(2) data(2) async_rt(2) ui/login(1)
  │           ui/detail(1) state/session(1)
  ├─ tests/contract.rs    4 通过（api/fixtures 真实抓包 → 视图模型）
  ├─ tests/selfcheck.rs   1 通过（装配闭环 + 偏好读写）
  └─ tests/ui_smoke.rs    3 通过（headless 真渲染）
        shell_renders_every_tab / video_card_renders_with_placeholder_cover /
        detail_page_renders_while_offline
cargo test --test net_smoke -- --ignored     # 2 通过（实网匿名接口）
  popular_feed_reaches_bilibili / search_reaches_bilibili
cargo build && ./target/debug/qaq-bx-gpui --selfcheck
  → selfcheck OK · QAQ-Bx 0.8.0 · <数据目录>
```

`tests/ui_smoke.rs` 用 `gpui-kit` 的 headless 测试平台（`TestAppContext` +
`render_frame`）真走 layout + paint，因此**四个一级导航、视频卡、详情页都不会 panic**
是可自动化的（对应宪法 #4 的「自动化点击测试」）；点击路径通过
`Shell::navigate(tab)` 公共入口驱动，与侧栏点击同一条代码路径。

## 5. 口径与坑（新队友必读）

1. **`gpui-kit` 是门面，不把底层 crate 名带进 extern prelude**。要么
   `extern crate gpui_kit as gpui;`，要么在 `Cargo.toml` 显式声明 `gpui-pre = "=0.3.14"`
   （它的 lib 名就是 `gpui`）与 `gpui-kit-assets = "0.11.0"`。本仓选了后者，并靠
   cargo 版本统一避免双份编译。
2. **组件不在根上**：`Skeleton` / `Spinner` 是 `gpui_kit::component::skeleton::Skeleton`
   与 `component::spinner::Spinner`；`Button::primary()` 需要
   `use gpui_kit::component::button::ButtonVariants;` 才能用。
3. **主题覆盖顺序**：`Theme::change()` 会把颜色重置回主题文件里的值，品牌色必须
   在它之后投影（`theme::apply`），所以换肤走同一条路径。
4. **`Theme` 的 `list` 字段是 `ListSettings` 不是颜色**；列表底色是
   `theme.colors.list`（`Theme` 对 `ThemeColor` 有 Deref，容易踩）。
5. **图片格式**：`gpui::ImageFormat` 不是 `image::ImageFormat`；本项目不引 `image`
   做解码，只用文件头嗅探容器类型（`imaging::sniff_format`），解码交给 gpui。
6. **reqwest 与 GPUI executor 不兼容**：必须在独立 tokio 运行时上跑，再用
   `oneshot` + `bind()` 把结果送回前台线程；不要在 UI 回调里 `block_on`。
7. **`bind` 的闭包必须 `move`**：它要求 `'static`，捕获的局部值（页码、bool、
   Entity 句柄）一律 move 进去；需要 `Window` 的 API（如 `set_placeholder`）
   不能在里面调，改走「先取自有值、渲染期再展示」。
8. **卡片网格**是定宽 + 手动分行（`GridMetrics`），不用 `ListDelegate`：
   卡片高度必须严格一致才对齐，定宽方案在 resize 时不会抖动。

## 6. 未完成 / 下一轮

- **内嵌播放**：现为外部 mpv（`--audio-file` 吃 DASH 音轨）；内嵌需接 `libmpv`
  渲染 API + `wgpu` 纹理，工作量大但路径清晰。
- **弹幕**：契约层 `qaq-bx-core::danmaku` 已具备（分段拉取/过滤规则/密度），
  UI 侧未画；建议先做「详情页弹幕列表」再上滚动层。
- **写操作**：收藏/投币/发评论/播放心跳均需登录态，UI 入口未接。
- **虚拟滚动**：当前是分页 + 全量渲染（单页 24 张卡，8G 机器无压力）；若做
  无限流需换 `v_virtual_list`。
- **release 包**：已验证 `cargo build --release`（thin LTO）通过，产物 66 MB，
  `--selfcheck` / `--version` 正常；启动到「等待显示服务器」阶段无 panic
  （本机无 `$DISPLAY`/`$WAYLAND_DISPLAY`，无法继续）。
- **未验证**：无图形会话（本机 `$DISPLAY`/`$WAYLAND_DISPLAY` 均空），
  所以**真窗口下的视觉与交互未人眼验收**；能证明的是 headless 渲染不 panic
  + 实网数据通路打通。

## 7. 环境

### 7.1 `just` 入口（本轮顺带修好的坑）

父仓 `justfile` 原本是 `set shell := ["powershell.exe", ...]` 全局设定，在 Linux 上
连 `just --list` 都跑不了（`could not find the shell powershell.exe`）。改成
**平台标注双入口**（just 1.59 的 `[unix]` / `[windows]` 同名 recipe 覆盖 +
`[script("powershell.exe", ...)]` 只给 Windows 用）：

| 平台 | 可见 recipe |
| --- | --- |
| Linux/macOS | `just`（列命令）、`just gpui` / `gpui-release` / `test` / `gpui-check` / `gpui-net-test` / `gpui-selfcheck` / `gpui-install` / `fmt` |
| Windows | 原有 `dev` / `release-sign` / `release` / `store` / `test` / `demo` / `selftest` / `demo-record` / `promo*` 全部保持原样 |

同名 `test` 按平台分流：Windows 是 `cargo test --workspace`，Linux 是
`cd gpui-version && cargo test`（Linux 上父仓 workspace 连清单都加载不出来）。
实测：`just` / `just test`（56 通过）/ `just gpui-selfcheck` / `just gpui-check` / `just fmt` 全绿。

**未验证**：Windows 侧分支（`[windows]` + `[script(powershell.exe …)]`）只确认了
Linux 上 justfile 解析通过、且同名的 `[unix]` 变体正常覆盖；没有 Windows 实机，
`just dev` / `just selftest` 等未在本轮跑过——Windows 上执行 `just --list` 应能看到这
9 个 recipe，如缺失说明平台标注需要调整。

- `cargo/rustc 1.100.0`（edition 2024）
- 系统依赖：fontconfig / freetype2 / libxkbcommon / wayland / vulkan-icd-loader / mesa
  （仅运行时 `dlopen`，无需 `-dev` 头文件）
- 中文字体：装上 `Noto Sans CJK SC` 时渲染最佳（gpui 走 fontconfig 回落）；
  可用 `QAQ_BX_FONT` 指定字体族
- 播放器：`mpv`（可选，未装时详情页会给出可操作提示而不是崩溃）
