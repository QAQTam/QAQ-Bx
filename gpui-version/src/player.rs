//! 外部播放器启动。
//!
//! GPUI 没有内建视频层；DASH 又是**分离音视频轨**，浏览器外的通用做法是交给
//! mpv（`--audio-file` 吃第二条音轨）。这里负责：
//!
//! 1. 命令行模板展开（`{url}` / `{audio}` / `{title}`）；
//! 2. 带引号的 shell 风格切词（标题里有空格也不会被拆碎）；
//! 3. 明确的「播放器不存在」错误，而不是静默失败。

use std::process::{Command, Stdio};

use crate::models::PlayTarget;

/// 一次播放请求的最终命令行（argv）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchPlan {
    pub program: String,
    pub args: Vec<String>,
    /// 便于 UI 展示 / 日志。
    pub preview: String,
}

/// 按模板展开成 argv。模板里未出现的占位符静默忽略。
pub fn plan(template: &str, target: &PlayTarget, title: &str) -> Option<LaunchPlan> {
    let tokens = split_command(template);
    if tokens.is_empty() {
        return None;
    }
    let substituted: Vec<String> = tokens
        .iter()
        .map(|token| {
            token
                .replace("{url}", &target.video_url)
                .replace("{audio}", &target.audio_url)
                .replace("{title}", title)
        })
        .collect();
    let program = substituted[0].clone();
    let args = substituted[1..].to_vec();
    let preview = std::iter::once(program.clone())
        .chain(args.iter().cloned())
        .collect::<Vec<_>>()
        .join(" ");
    Some(LaunchPlan {
        program,
        args,
        preview,
    })
}

/// 子进程启动并立刻脱离（不阻塞 UI，不接管 stdio）。
pub fn launch(plan: &LaunchPlan) -> std::io::Result<u32> {
    let child = Command::new(&plan.program)
        .args(&plan.args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let pid = child.id();
    log::info!("已启动播放器 pid={pid}: {}", plan.preview);
    Ok(pid)
}

/// 检查模板里的程序是否在 PATH 中。
pub fn program_exists(program: &str) -> bool {
    if program.contains('/') {
        return std::path::Path::new(program).is_file();
    }
    std::env::var_os("PATH")
        .map(|paths| {
            std::env::split_paths(&paths).any(|dir| {
                let candidate = dir.join(program);
                candidate.is_file()
            })
        })
        .unwrap_or(false)
}

/// shell 风格切词：支持单引号（原样）、双引号（原样，不展开变量）与反斜杠转义。
pub fn split_command(input: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut has_token = false;
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            ' ' | '\t' | '\n' | '\r' => {
                if has_token {
                    out.push(std::mem::take(&mut current));
                    has_token = false;
                }
            }
            '\'' => {
                has_token = true;
                for c in chars.by_ref() {
                    if c == '\'' {
                        break;
                    }
                    current.push(c);
                }
            }
            '"' => {
                has_token = true;
                for c in chars.by_ref() {
                    if c == '"' {
                        break;
                    }
                    current.push(c);
                }
            }
            '\\' => {
                has_token = true;
                if let Some(next) = chars.next() {
                    current.push(next);
                }
            }
            _ => {
                has_token = true;
                current.push(c);
            }
        }
    }
    if has_token {
        out.push(current);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target() -> PlayTarget {
        PlayTarget {
            video_url: "https://cdn/v.m4s".into(),
            audio_url: "https://cdn/a.m4s".into(),
            quality: "1080P".into(),
            codec: "avc1".into(),
            duration_secs: 300,
        }
    }

    #[test]
    fn splits_plain_command() {
        assert_eq!(split_command("mpv --vo=gpu"), vec!["mpv", "--vo=gpu"]);
    }

    #[test]
    fn splits_quoted_arguments() {
        assert_eq!(
            split_command(r#"mpv --title="a b c" --x='1 2'"#),
            vec!["mpv", "--title=a b c", "--x=1 2"]
        );
    }

    #[test]
    fn keeps_empty_quoted_argument() {
        assert_eq!(split_command(r#"echo "" ok"#), vec!["echo", "", "ok"]);
    }

    #[test]
    fn expands_placeholders() {
        let plan = plan(
            "mpv --force-media-title={title} --audio-file={audio} {url}",
            &target(),
            "标题 有空格",
        )
        .expect("plan");
        assert_eq!(plan.program, "mpv");
        assert_eq!(
            plan.args,
            vec![
                "--force-media-title=标题 有空格".to_string(),
                "--audio-file=https://cdn/a.m4s".to_string(),
                "https://cdn/v.m4s".to_string(),
            ]
        );
    }

    #[test]
    fn empty_template_has_no_plan() {
        assert!(plan("   ", &target(), "t").is_none());
    }

    #[test]
    fn detects_missing_program() {
        assert!(!program_exists("qaq-bx-definitely-not-installed"));
    }
}
