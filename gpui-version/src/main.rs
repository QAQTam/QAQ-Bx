use std::process::ExitCode;

use qaq_bx_gpui::brand;

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--version" | "-V" => {
                println!("{} {}", brand::APP_NAME, brand::VERSION);
                return ExitCode::SUCCESS;
            }
            "--selfcheck" => {
                return match qaq_bx_gpui::selfcheck::run() {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(e) => {
                        eprintln!("{e:#}");
                        ExitCode::FAILURE
                    }
                };
            }
            "--help" | "-h" => {
                println!(
                    "{} {}\n\n用法：qaq-bx-gpui [--version] [--selfcheck]\n\n\
                     环境变量：\n  QAQ_BX_DATA_DIR  数据目录（默认 $XDG_DATA_HOME/qaq-bx）\n  \
                     QAQ_BX_FONT      UI 字体族（默认系统字体）",
                    brand::APP_NAME,
                    brand::VERSION
                );
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("未知参数：{other}（试试 --help）");
                return ExitCode::FAILURE;
            }
        }
    }

    match qaq_bx_gpui::app::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{} 启动失败：{e:#}", brand::APP_NAME);
            ExitCode::FAILURE
        }
    }
}
