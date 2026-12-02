#!/usr/bin/env bash
# 把 release 包、图标与桌面项装到当前用户目录（不需要 root）。
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

bin="target/release/qaq-bx-gpui"
if [[ ! -x "$bin" ]]; then
    echo "找不到 $bin，先跑 'just release' 或 'cargo build --release'" >&2
    exit 1
fi

bindir="${HOME}/.local/bin"
appdir="${HOME}/.local/share/applications"
icondir="${HOME}/.local/share/icons/hicolor/scalable/apps"

install -Dm755 "$bin" "${bindir}/qaq-bx-gpui"
install -Dm644 "${root}/assets/app-logo.svg" "${icondir}/qaq-bx.svg"
install -Dm644 "${root}/packaging/qaq-bx-gpui.desktop" "${appdir}/qaq-bx-gpui.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "${appdir}" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q "${HOME}/.local/share/icons/hicolor" >/dev/null 2>&1 || true
fi

echo "已安装：${bindir}/qaq-bx-gpui"
echo "桌面项：${appdir}/qaq-bx-gpui.desktop"
echo "提示：确保 ${bindir} 在 PATH 中，否则桌面项找不到可执行文件。"
