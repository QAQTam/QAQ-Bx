# QAQ-Bx · GPUI 版

Linux 桌面端的哔哩哔哩第三方客户端，用 [GPUI](https://gpui.rs) 生态重写 UI。
**接口契约与 Windows 版完全共用**（`crates/qaq-bx-core` + `api/openapi/`），这里只重做
「界面与交互」，不重新发明 B 站接口。

```bash
cd gpui-version
cargo run                  # 直接跑（需要图形会话）
cargo run -- --selfcheck   # 无图形环境自检
cargo test                 # 单元 + 契约 + 自检集成测试
```

装了 [just](https://github.com/casey/just) 的话，两种入口都行：

- **仓库根**（跨平台入口，按平台自动分流）：`just gpui` / `just gpui-build` /
  `just gpui-release` / `just test` / `just gpui-check` / `just gpui-net-test` /
  `just gpui-selfcheck` / `just gpui-install`
- **本目录**（`cd gpui-version`）：`just build / run / test / release / install / fmt / lint`

`gpui-install`（或本目录的 `just install`）把 release 包、图标与桌面项装到
`~/.local/bin` 与 `~/.local/share`，不需要 root。

## 为什么单独一个 workspace

父仓工作区带有 Windows-only 的 path 依赖（`windows-sys` / `windows` /
`windows-reactor` 指向 `D:/Projects/...`），在 Linux 上无法解析。本目录自带
`[workspace]`，只通过 path 依赖复用与平台无关的契约层：

```
gpui-version/  →  ../crates/qaq-bx-core          （feed / search / reply / player / credentials / wbi）
               →  ../crates/qaq-bx-plugin-login  （扫码登录：QR generate/poll + 凭据落盘）
```

## 技术栈

| 层 | 选型 | 说明 |
| --- | --- | --- |
| UI 框架 | `gpui-kit 0.11.0` | 门面 crate，内部是 `gpui-pre 0.3.14`（Zed gpui 快照）+ `gpui-base` |
| 组件库 | `gpui-component 0.11.0` | 60+ 桌面组件（Button / Input / Skeleton / Spinner / Icon …） |
| 素材 | `gpui-kit-assets 0.11.0` | 1830 个 Lucide 图标，`AllAssets` 全量内嵌 |
| 主题 | `Theme::change` + 品牌令牌投影 | 哔哩哔哩粉 `#FB7299`，浅/深两套 |
| 网络 | `reqwest` on 独立 tokio 运行时 | UI 线程零阻塞，见 `src/async_rt.rs` |
| 播放 | 外部 mpv（`--audio-file` 吃 DASH 音轨） | 命令模板可在设置页改 |

## 分层（依赖只向下）

```
ui/          页面与视觉件        home / search / detail / login / settings / shell + widgets
state/       可观察状态实体      covers（图片 LRU）/ session（登录态）/ settings（偏好）
data.rs      网络服务装配        Services：一次装配，Arc 分发
models.rs    契约模型 → 视图模型  纯函数，可单测
theme/brand  视觉常量与主题投影   页面里不出现裸色值
async_rt     tokio ↔ GPUI 桥     dispatch() + bind()
```

页面之间**不互相引用**：点开视频只发 `OpenVideo` 事件，由 `shell::Shell` 决定路由。

## 已实现功能

- **首页**：推荐（`FeedSession` 跨页游标 + 去重 + 换一换）/ 热门 / 排行榜三栏，
  自适应网格（2–6 列）、骨架屏、分页加载、跨页 bvid 去重。
- **搜索**：Enter 或按钮提交，热词回填占位提示，结果分页、命中总数。
- **详情**：封面 + 标题 + 统计 + 简介 + 分 P + 评论（热度/时间双排序、分页）+
  相关推荐（可继续点进）。
- **播放**：解析 DASH → 选流（avc1 > hev1 > av01，清晰度上限可配）→ 调外部播放器；
  缺播放器时给出可操作提示而不崩。
- **登录**：扫码登录（复用 `qaq-bx-plugin-login`），2s 轮询、过期提示、
  成功后凭据写穿并刷新全局登录态；退出登录。
- **设置**：配色 / 清晰度上限 / 自动起播 / 播放器命令 / 首页默认栏 / 关于（版本与数据目录）。
- **图片**：封面与头像按 URL 去重、限流 6 并发、内存 LRU 400 条、失败态缓存。

## 数据与配置

| 内容 | 位置 |
| --- | --- |
| 默认数据目录 | `$XDG_DATA_HOME/qaq-bx` → `~/.local/share/qaq-bx` |
| 覆盖数据目录 | 环境变量 `QAQ_BX_DATA_DIR` |
| 偏好 | `<data>/prefs-gpui.json`（原子写） |
| 登录凭据 | `<data>/credentials.json`（与 Windows 版同格式） |
| UI 字体 | 环境变量 `QAQ_BX_FONT`（默认走系统字体 + fontconfig 回落，装有 Noto Sans CJK 时中文最佳） |

## 播放器

默认命令：

```
mpv --referrer=https://www.bilibili.com --force-media-title={title} --audio-file={audio} {url}
```

占位符：`{url}` 视频轨、`{audio}` 音频轨、`{title}` 标题。DASH 是**分离音视频轨**，
必须用 `--audio-file` 才能出声；`--referrer` 是 B 站 CDN 的防盗链要求。

## 测试

- 单元测试：`brand`（时长/计数/日期格式化）、`models`（三种卡片映射、封面归一化）、
  `prefs`（读写/损坏回退/旧配置兼容）、`paths`（XDG 优先级）、`player`（命令切词与占位符）、
  `covers`（LRU 驱逐）、`ui::GridMetrics`（列数/宽度不变量）。
- 契约集成测试：`tests/contract.rs` 用本仓真实抓包 fixture（`api/fixtures/*.json`）
  跑通「契约模型 → 视图模型」。
- 自检集成测试：`tests/selfcheck.rs` + `--selfcheck`，无图形会话也能验证装配不 panic。

## 已知边界

- 视频渲染交给外部播放器（GPUI 无内建视频层；要内嵌需接 `libmpv` 渲染 API + `wgpu` 纹理）。
- 弹幕尚未绘制（契约层 `qaq-bx-core::danmaku` 已具备，UI 侧待接）。
- 播放进度 / 续播 / 收藏写操作未接（与 Windows 版遗留项一致，均需登录态）。
- 列表目前是「分页 + 全量渲染」，未做虚拟滚动；单页 24 张卡在 8G 机器上实测无压力。
