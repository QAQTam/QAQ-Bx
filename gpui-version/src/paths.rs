//! 本地路径解析。
//!
//! 契约层的 `resolve_data_dir()` 是「CLI 视角」（回退 `<cwd>/data`），对桌面
//! 应用不合适：Linux 下应为 XDG 数据目录。这里独立实现，并保留
//! `QAQ_BX_DATA_DIR` 覆盖（便于集成测试与绿色便携运行）。

use std::path::PathBuf;

/// 数据目录，满足以下优先级：
///
/// 1. `QAQ_BX_DATA_DIR`（非空）
/// 2. `$XDG_DATA_HOME/qaq-bx`
/// 3. `$HOME/.local/share/qaq-bx`
/// 4. `<tmp>/qaq-bx-<uid>`（兜底，保证永远可写）
pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("QAQ_BX_DATA_DIR")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
    {
        return dir;
    }
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
    {
        return xdg.join("qaq-bx");
    }
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from)
        && !home.as_os_str().is_empty()
    {
        return home.join(".local/share/qaq-bx");
    }
    std::env::temp_dir().join(format!("qaq-bx-{}", std::process::id()))
}

/// 确保目录存在（幂等）。失败只记日志，让调用方的文件写入自行报错。
pub fn ensure_dir(path: &std::path::Path) -> bool {
    std::fs::create_dir_all(path).is_ok()
}

/// 数据目录下的具体文件路径。
pub fn data_file(name: &str) -> PathBuf {
    data_dir().join(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_override_wins() {
        // 注意：测试进程共享环境变量，串行执行（cargo 默认多线程 → 加锁）。
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let prev = std::env::var_os("QAQ_BX_DATA_DIR");
        unsafe { std::env::set_var("QAQ_BX_DATA_DIR", "/tmp/qaq-bx-test") };
        assert_eq!(data_dir(), PathBuf::from("/tmp/qaq-bx-test"));
        match prev {
            Some(v) => unsafe { std::env::set_var("QAQ_BX_DATA_DIR", v) },
            None => unsafe { std::env::remove_var("QAQ_BX_DATA_DIR") },
        }
    }

    #[test]
    fn falls_back_to_home() {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let prev_dir = std::env::var_os("QAQ_BX_DATA_DIR");
        let prev_xdg = std::env::var_os("XDG_DATA_HOME");
        let prev_home = std::env::var_os("HOME");
        unsafe {
            std::env::remove_var("QAQ_BX_DATA_DIR");
            std::env::remove_var("XDG_DATA_HOME");
            std::env::set_var("HOME", "/home/zz");
        }
        assert_eq!(data_dir(), PathBuf::from("/home/zz/.local/share/qaq-bx"));
        unsafe {
            match prev_dir {
                Some(v) => std::env::set_var("QAQ_BX_DATA_DIR", v),
                None => std::env::remove_var("QAQ_BX_DATA_DIR"),
            }
            if let Some(v) = prev_xdg {
                std::env::set_var("XDG_DATA_HOME", v);
            }
            match prev_home {
                Some(v) => std::env::set_var("HOME", v),
                None => std::env::remove_var("HOME"),
            }
        }
    }

    #[test]
    fn xdg_beats_home() {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let prev_dir = std::env::var_os("QAQ_BX_DATA_DIR");
        let prev_xdg = std::env::var_os("XDG_DATA_HOME");
        unsafe {
            std::env::remove_var("QAQ_BX_DATA_DIR");
            std::env::set_var("XDG_DATA_HOME", "/xdg");
        }
        assert_eq!(data_dir(), PathBuf::from("/xdg/qaq-bx"));
        unsafe {
            if let Some(v) = prev_dir {
                std::env::set_var("QAQ_BX_DATA_DIR", v);
            }
            match prev_xdg {
                Some(v) => std::env::set_var("XDG_DATA_HOME", v),
                None => std::env::remove_var("XDG_DATA_HOME"),
            }
        }
    }
}
