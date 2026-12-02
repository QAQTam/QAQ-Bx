//! 自检：不开窗口跑一遍装配与关键纯逻辑。
//!
//! 用途：CI / 无图形环境（`$DISPLAY` 与 `$WAYLAND_DISPLAY` 都为空）下验证
//! 「二进制能启动、数据目录可写、服务可装配、播放器命令可解析」，避免只能靠
//! 人眼确认是否会 panic。

use anyhow::{Result, bail};

use crate::brand;
use crate::data::Services;
use crate::models::PlayTarget;
use crate::player as external_player;
use crate::prefs::{Prefs, PrefsStore};

/// 逐项执行检查，返回失败清单（全部通过时为空）。
pub fn run() -> Result<()> {
    let mut failures: Vec<String> = Vec::new();

    // 1) 品牌与版本常量
    if brand::VERSION.is_empty() {
        failures.push("版本号为空".into());
    }

    // 2) 数据目录可写
    let data_dir = crate::paths::data_dir();
    if !crate::paths::ensure_dir(&data_dir) {
        failures.push(format!("数据目录不可写：{}", data_dir.display()));
    }

    // 3) 偏好读写闭环
    let store = PrefsStore::new(data_dir.join("prefs-selfcheck.json"));
    let prefs = Prefs::default();
    if let Err(e) = store.save(&prefs) {
        failures.push(format!("偏好写盘失败：{e}"));
    } else if store.load() != prefs {
        failures.push("偏好读写不一致".into());
    }
    let _ = std::fs::remove_file(store.path());

    // 4) 服务装配（不触网）
    match Services::new(&data_dir) {
        Ok(services) => {
            if services
                .http
                .clone()
                .get("https://api.bilibili.com")
                .build()
                .is_err()
            {
                failures.push("HTTP 客户端不可用".into());
            }
        }
        Err(e) => failures.push(format!("服务装配失败：{e:#}")),
    }

    // 5) 播放命令解析
    let target = PlayTarget {
        video_url: "https://example/v.m4s".into(),
        audio_url: "https://example/a.m4s".into(),
        quality: "1080P".into(),
        codec: "avc1".into(),
        duration_secs: 1,
    };
    match external_player::plan(&Prefs::default().player_cmd, &target, "自检") {
        Some(plan)
            if plan
                .args
                .iter()
                .any(|a| a.contains("https://example/v.m4s")) => {}
        Some(_) => failures.push("播放器命令模板未正确展开".into()),
        None => failures.push("播放器命令模板为空".into()),
    }

    if failures.is_empty() {
        println!(
            "selfcheck OK · {} {} · {}",
            brand::APP_NAME,
            brand::VERSION,
            data_dir.display()
        );
        Ok(())
    } else {
        for failure in &failures {
            eprintln!("selfcheck FAIL · {failure}");
        }
        bail!("selfcheck 失败（{} 项）", failures.len())
    }
}
