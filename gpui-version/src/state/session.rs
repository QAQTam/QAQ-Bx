//! 登录态：账号资料 + 是否已登录。
//!
//! 只存状态与刷新入口，不渲染；顶栏/登录页读它，登录成功后由登录页调用
//! [`Session::refresh`] 让全应用立刻看到新身份。

use std::sync::Arc;

use gpui::{Context, EventEmitter, Task};
use qaq_bx_core::account::UserProfile;

use crate::async_rt::{bind, dispatch};
use crate::data::Services;
use crate::models::normalize_face;
use crate::ui::LoadStatus;

/// 账号状态变化（Shell 用它刷新顶栏）。
#[derive(Clone, Debug)]
pub struct SessionChanged;

/// 账号状态实体。
pub struct Session {
    services: Arc<Services>,
    profile: Option<UserProfile>,
    status: LoadStatus,
    task: Option<Task<()>>,
}

impl Session {
    /// 创建并立刻发起一次资料拉取（未登录时得到未登录形态，不算错误）。
    pub fn new(services: Arc<Services>, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            services,
            profile: None,
            status: LoadStatus::Idle,
            task: None,
        };
        this.refresh(cx);
        this
    }

    /// 重新拉取账号资料（登录/登出后调用）。
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.status = LoadStatus::Loading;
        cx.emit(SessionChanged);
        cx.notify();

        let services = Arc::clone(&self.services);
        let job = dispatch(async move { services.profile().await });
        self.task = Some(bind(cx, job, move |this, result, cx| {
            match result {
                Ok(profile) => {
                    this.status = LoadStatus::Ready;
                    this.profile = Some(profile);
                }
                Err(e) => {
                    this.status = LoadStatus::Failed(e.to_string());
                    this.profile = None;
                }
            }
            cx.emit(SessionChanged);
        }));
    }

    pub fn profile(&self) -> Option<&UserProfile> {
        self.profile.as_ref()
    }

    pub fn status(&self) -> &LoadStatus {
        &self.status
    }

    pub fn is_logged_in(&self) -> bool {
        self.profile.as_ref().map(|p| p.is_login).unwrap_or(false)
    }

    /// 顶栏显示名。
    pub fn display_name(&self) -> String {
        match &self.profile {
            Some(p) if p.is_login => p.uname.clone(),
            _ => "未登录".to_string(),
        }
    }

    /// 头像 URL（已归一化到缩略规格）。
    pub fn avatar(&self) -> String {
        match &self.profile {
            Some(p) if p.is_login => normalize_face(&p.face),
            _ => String::new(),
        }
    }

    /// 会员/等级角标文案。
    pub fn badge(&self) -> String {
        match &self.profile {
            Some(p) if p.is_login && p.vip.is_vip() => format!("Lv{} · {}", p.level, p.vip_label),
            Some(p) if p.is_login => format!("Lv{}", p.level),
            _ => String::new(),
        }
    }

    pub async fn logout(&self) -> anyhow::Result<()> {
        self.services.logout().await
    }
}

impl EventEmitter<SessionChanged> for Session {}

#[cfg(test)]
mod tests {
    use super::*;

    /// 未登录形态的各种展示文案都有兜底。
    #[test]
    fn anonymous_display_is_safe() {
        let dir = tempfile::tempdir().unwrap();
        let services = Services::new(dir.path()).unwrap();
        let session = Session {
            services,
            profile: None,
            status: LoadStatus::Idle,
            task: None,
        };
        assert!(!session.is_logged_in());
        assert_eq!(session.display_name(), "未登录");
        assert_eq!(session.avatar(), "");
        assert_eq!(session.badge(), "");
    }
}
