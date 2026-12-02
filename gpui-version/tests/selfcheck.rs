//! 启动自检集成测试：无图形环境也能验证「二进制可装配」。
//!
//! 单独成文件（一个测试一个进程）以便独占设置 `QAQ_BX_DATA_DIR`。

#[test]
fn selfcheck_passes_in_isolated_data_dir() {
    let dir = tempfile::tempdir().expect("tempdir");
    // SAFETY: 本测试文件只包含这一个测试，进程内不存在并发读写该变量。
    unsafe { std::env::set_var("QAQ_BX_DATA_DIR", dir.path()) };
    qaq_bx_gpui::selfcheck::run().expect("selfcheck 应通过");
    assert!(dir.path().exists());
}
