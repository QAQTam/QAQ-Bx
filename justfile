# QAQ-Bx 构建入口
#
# 平台分工（just 1.59 的 [unix]/[windows] 平台标注，同名 recipe 按平台取用）：
#   Windows —— AppX 打包 / 内部自测 / 演示录制（PowerShell，0.7.0 起的流程不变）
#   Linux   —— GPUI 版（gpui-version/ 独立 workspace）的构建、测试、安装
#
# 为什么 Linux 侧不碰父仓 workspace：父仓 [workspace.dependencies] 里有 Windows-only 的
# path 依赖（windows-sys / windows / windows-reactor → D:/Projects/...），Linux 上
# `cargo` 连工作区清单都读不出来（不是编不过，是 manifest 加载就失败），所以 Linux
# 一律走 gpui-version/，那里只依赖平台无关的 crates/qaq-bx-core 与 qaq-bx-plugin-login。
#
# Windows 用户自查：在 Windows 上 `just --list` 应能看到 dev / release-sign /
# release / store / test / demo / selftest / demo-record / promo*。
# （Windows 分支本次未在 Windows 实机跑过，Linux 侧只能确认文件解析通过。）

set shell := ["bash", "-eu", "-o", "pipefail", "-c"]

# 默认列出当前平台可用的命令
[unix]
default:
    @just --list

[windows]
[script("powershell.exe", "-NoLogo", "-ExecutionPolicy", "Bypass", "-Command")]
default:
    just --list

# ─────────────────────────── Linux / macOS：GPUI 版 ───────────────────────────

# GPUI 版：构建并运行（需要图形会话；无会话用 gpui-selfcheck）
[unix]
gpui:
    cd gpui-version && cargo run

# GPUI 版：debug 包
[unix]
gpui-build:
    cd gpui-version && cargo build

# GPUI 版：release 包（thin LTO）
[unix]
gpui-release:
    cd gpui-version && cargo build --release

# GPUI 版：全部测试（单元 + 契约 + 自检 + 无头 UI 真渲染）
[unix]
test:
    cd gpui-version && cargo test

# GPUI 版：类型检查含测试目标
[unix]
gpui-check:
    cd gpui-version && cargo check --all-targets

# GPUI 版：实网冒烟（匿名接口，不涉及登录态）
[unix]
gpui-net-test:
    cd gpui-version && cargo test --test net_smoke -- --ignored --test-threads=1

# GPUI 版：无图形环境的装配自检
[unix]
gpui-selfcheck:
    cd gpui-version && cargo run -- --selfcheck

# GPUI 版：release 包 + 图标 + 桌面项安装到 ~/.local（不需要 root）
[unix]
gpui-install:
    cd gpui-version && cargo build --release
    cd gpui-version && ./scripts/install.sh

# GPUI 版：格式化
[unix]
fmt:
    cd gpui-version && cargo fmt

# ───────────────────────────── Windows：AppX 打包 ─────────────────────────────

# 1. debug + 自签名（前 3 位取自 Cargo.toml，第 4 位按出包时序自动 +1）
[windows]
[script("powershell.exe", "-NoLogo", "-ExecutionPolicy", "Bypass", "-Command")]
dev:
    .\scripts\package-appx.ps1 -Profile debug -Sign -AutoBumpRevision

# 2. release + 自签名（可选传入版本号如: just release-sign 0.1.0）
[windows]
[script("powershell.exe", "-NoLogo", "-ExecutionPolicy", "Bypass", "-Command")]
release-sign ver="":
    .\scripts\package-appx.ps1 -Profile release -Sign -Version "{{ver}}"

# 3. release 无签名（微软商店上传包，可覆写 Partner Center 产品标识）
[windows]
[script("powershell.exe", "-NoLogo", "-ExecutionPolicy", "Bypass", "-Command")]
release ver="":
    .\scripts\package-appx.ps1 -Profile release -Version "{{ver}}"

# 4. Microsoft Store 打包入口（传入 Partner Center Product Identity 3 项 + 非零版本号）
[windows]
[script("powershell.exe", "-NoLogo", "-ExecutionPolicy", "Bypass", "-Command")]
store pkg="QAQ-Bx" pub="CN=QAQ" pub_name="QAQ" ver="0.1.0":
    .\scripts\package-appx.ps1 -Profile release -Version "{{ver}}" -PackageName "{{pkg}}" -Publisher "{{pub}}" -PublisherDisplayName "{{pub_name}}"

# 运行工作区全部单元测试
[windows]
[script("powershell.exe", "-NoLogo", "-ExecutionPolicy", "Bypass", "-Command")]
test:
    cargo test --workspace

# 运行自动化 UI 演示与逐场景截图（target/ui-demo/frames/）
[windows]
[script("powershell.exe", "-NoLogo", "-ExecutionPolicy", "Bypass", "-Command")]
demo:
    .\scripts\ui-demo.ps1

# 内部状态自测：不开窗口、直接派发 Message 断言（AGENTS.md #4 集成测试）
# 固定从 target/debug 启动:与打包应用共用同一 data 目录(settings 无 home_open_mode
# → 默认 FullPlayer),断言覆盖完整路由路径,且不触碰仓库根 data/ 的用户设置。
[windows]
[script("powershell.exe", "-NoLogo", "-ExecutionPolicy", "Bypass", "-Command")]
selftest scenario="all":
    cargo build -p qaq-bx-ui --features selftest
    cd .\target\debug; .\qaq-bx-ui.exe --selftest {{scenario}}

# 录制 60fps 宣传片 MP4（target/ui-demo/promo.mp4）
[windows]
[script("powershell.exe", "-NoLogo", "-ExecutionPolicy", "Bypass", "-Command")]
demo-record:
    .\scripts\ui-demo.ps1 -Record

[windows]
[script("powershell.exe", "-NoLogo", "-ExecutionPolicy", "Bypass", "-Command")]
promo-smoke:
    cd promo-video; bun run smoke

[windows]
[script("powershell.exe", "-NoLogo", "-ExecutionPolicy", "Bypass", "-Command")]
promo-render ratio="9:16":
    cd promo-video; bun run render -- --ratio={{ratio}} --fps=30

[windows]
[script("powershell.exe", "-NoLogo", "-ExecutionPolicy", "Bypass", "-Command")]
promo:
    .\scripts\ui-demo.ps1 -Record
    cd promo-video; bun run render -- --ratio=9:16 --fps=60
