//! 数据服务：一次装配、全局共享的网络客户端集合。
//!
//! 分层口径：
//! - 这里**只**做「请求 → 契约模型」，不碰 gpui、不碰视图模型；
//! - UI 层拿到契约模型后由 `models.rs` 翻译成 `VideoItem` 等；
//! - 所有重活都由 `async_rt::dispatch` 丢到 tokio，UI 线程零阻塞。

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context as _, Result};
use qaq_bx_core::account::{NavClient, UserProfile};
use qaq_bx_core::auth::{LoginEvent, LoginFlow};
use qaq_bx_core::credentials::{
    CredentialProvider, CredentialStore, DefaultCredentialProvider, FileCredentialStore,
};
use qaq_bx_core::feed::{ArchiveCard, FeedClient, FeedKind, FeedSession, fetch_rcmd_batch};
use qaq_bx_core::player::{PlayerClient, ResolvedMedia};
use qaq_bx_core::plugin::PluginContext;
use qaq_bx_core::reply::{ReplyClient, ReplyCursor, ReplyPage, ReplySort};
use qaq_bx_core::search::SearchClient;
use qaq_bx_plugin_login::QrAuthPlugin;

use crate::models::{PlayRequest, VideoItem};

/// 浏览器 UA：B 站对非浏览器 UA 的 WBI 签名与风控有明显差异。
const UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 \
                  (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

/// 共享服务集合（构建一次，`Arc` 分发到各页面）。
pub struct Services {
    pub http: reqwest::Client,
    pub creds: Arc<DefaultCredentialProvider>,
    pub nav: Arc<NavClient>,
    pub feed: Arc<FeedClient>,
    pub search: Arc<SearchClient>,
    pub reply: Arc<ReplyClient>,
    pub player: Arc<PlayerClient>,
    pub auth: Arc<QrAuthPlugin>,
    /// 推荐流会话（跨页游标 + 去重窗口，需在进程内累积）。
    rcmd: Mutex<FeedSession>,
    pub data_dir: PathBuf,
}

impl Services {
    /// 按数据目录装配全部客户端。凭据文件不存在时以未登录态工作。
    pub fn new(data_dir: impl AsRef<Path>) -> Result<Arc<Self>> {
        let data_dir = data_dir.as_ref().to_path_buf();
        crate::paths::ensure_dir(&data_dir);

        let http = build_http()?;
        let store: Arc<dyn CredentialStore> = Arc::new(FileCredentialStore::new(
            data_dir.join(qaq_bx_plugin_login::CREDENTIALS_FILE),
        ));
        let creds = Arc::new(DefaultCredentialProvider::new(store.clone()));
        let creds_dyn: Arc<dyn CredentialProvider> = creds.clone();

        let nav = Arc::new(NavClient::new(http.clone(), creds_dyn.clone()));
        let feed = Arc::new(FeedClient::with_nav(
            http.clone(),
            creds_dyn.clone(),
            nav.clone(),
        ));
        let search = Arc::new(SearchClient::with_nav(
            http.clone(),
            creds_dyn.clone(),
            nav.clone(),
        ));
        let reply = Arc::new(ReplyClient::with_nav(
            http.clone(),
            creds_dyn.clone(),
            nav.clone(),
        ));
        let player = Arc::new(PlayerClient::with_nav(
            http.clone(),
            creds_dyn.clone(),
            nav.clone(),
        ));

        let auth = Arc::new(QrAuthPlugin::new(store));
        // 插件基座：注入 http（扫码请求用它；data_dir 供实现留存，当前未消费）。
        let ctx = PluginContext {
            http: http.clone(),
            data_dir: data_dir.clone(),
        };
        if let Err(e) = futures::executor::block_on(qaq_bx_core::plugin::Plugin::init(&*auth, &ctx))
        {
            log::warn!("扫码登录插件初始化失败：{e}");
        }

        Ok(Arc::new(Self {
            http,
            creds,
            nav,
            feed,
            search,
            reply,
            player,
            auth,
            rcmd: Mutex::new(FeedSession::new()),
            data_dir,
        }))
    }

    /// 是否已登录（只看内存/磁盘凭据，不发请求）。
    pub async fn is_logged_in(&self) -> bool {
        self.creds.get().await.is_ok()
    }

    // ── 首页流 ────────────────────────────────────────────────

    /// 推荐流一页（内部按 `ps<=30` 多轮合并 + 去重，见 core 的 FeedSession）。
    pub async fn recommend(&self, kind: FeedKind, target: usize) -> Result<Vec<VideoItem>> {
        let batch = fetch_rcmd_batch(&self.feed, &self.rcmd, kind, target)
            .await
            .context("推荐流请求失败")?;
        Ok(batch
            .cards
            .into_iter()
            .filter(|c| c.is_av())
            .map(VideoItem::from)
            .collect())
    }

    pub async fn popular(&self, page: u32, ps: u32) -> Result<Vec<VideoItem>> {
        let cards: Vec<ArchiveCard> = self.popular_raw(page, ps).await?;
        Ok(cards.into_iter().map(VideoItem::from).collect())
    }

    async fn popular_raw(&self, page: u32, ps: u32) -> Result<Vec<ArchiveCard>> {
        self.feed
            .popular(page, ps)
            .await
            .context("热门列表请求失败")
    }

    pub async fn ranking(&self, rid: u32) -> Result<Vec<VideoItem>> {
        let cards = self
            .feed
            .ranking(rid, "all")
            .await
            .context("排行榜请求失败")?;
        Ok(cards.into_iter().map(VideoItem::from).collect())
    }

    // ── 搜索 ─────────────────────────────────────────────────

    /// 搜索视频组一页，返回 `(视频, 命中总数)`。
    pub async fn search(
        &self,
        keyword: &str,
        page: u32,
        page_size: u32,
    ) -> Result<(Vec<VideoItem>, Option<u64>)> {
        let page = self
            .search
            .all_v2(keyword, page, page_size)
            .await
            .context("搜索请求失败")?;
        let total = page.total;
        Ok((
            page.videos.into_iter().map(VideoItem::from).collect(),
            total,
        ))
    }

    /// 搜索框默认热词（失败不阻塞 UI）。
    pub async fn search_default_word(&self) -> Result<String> {
        self.search.default_word().await.context("取默认搜索词失败")
    }

    // ── 详情 / 评论 ───────────────────────────────────────────

    /// 视频详情：元信息 + 相关推荐（相关推荐失败不影响详情）。
    pub async fn detail(
        &self,
        bvid: &str,
    ) -> Result<(qaq_bx_core::player::VideoMeta, Vec<VideoItem>)> {
        let meta = self
            .player
            .video_meta(bvid)
            .await
            .context("视频信息请求失败")?;
        let related = match self.feed.related(bvid).await {
            Ok(list) => list.into_iter().map(VideoItem::from).collect(),
            Err(e) => {
                log::warn!("相关推荐请求失败：{e}");
                Vec::new()
            }
        };
        Ok((meta, related))
    }

    pub async fn comments(
        &self,
        aid: u64,
        sort: ReplySort,
        cursor: Option<&ReplyCursor>,
    ) -> Result<ReplyPage> {
        self.reply
            .fetch_main(aid, sort, cursor)
            .await
            .context("评论请求失败")
    }

    // ── 播放解析 ─────────────────────────────────────────────

    /// 解析播放直链（DASH）。`max_qn` 为清晰度上限。
    pub async fn resolve_play(&self, req: &PlayRequest, max_qn: i64) -> Result<ResolvedMedia> {
        let codec_priority = ["avc1", "hev1", "av01"];
        self.player
            .resolve_full_with_cid(
                &req.bvid,
                req.aid,
                req.cid,
                &req.title,
                req.duration_secs,
                max_qn,
                &codec_priority,
            )
            .await
            .context("播放地址解析失败")
    }

    // ── 账号 ─────────────────────────────────────────────────

    /// 账号资料（nav 快照；未登录返回未登录形态而非错误）。
    pub async fn profile(&self) -> Result<UserProfile> {
        let snap = self.nav.snapshot().await.context("账号信息请求失败")?;
        Ok(snap.profile)
    }

    /// 发起一次扫码登录，返回可轮询会话。
    pub async fn start_login(&self) -> Result<Box<dyn LoginFlow>> {
        qaq_bx_core::auth::AuthPlugin::login(&*self.auth)
            .await
            .context("发起扫码登录失败")
    }

    /// 轮询一次登录状态。
    pub async fn poll_login(flow: &mut Box<dyn LoginFlow>) -> Result<LoginEvent> {
        flow.poll().await.context("轮询登录状态失败")
    }

    /// 登录成功后把凭据写穿到共享 provider（立即生效，无需重启）。
    pub async fn adopt_credentials(
        &self,
        creds: &qaq_bx_core::credentials::Credentials,
    ) -> Result<()> {
        self.creds.update(creds).await.context("保存凭据失败")
    }

    /// 登出：清本地凭据并让 nav 缓存失效。
    pub async fn logout(&self) -> Result<()> {
        qaq_bx_core::auth::AuthPlugin::logout(&*self.auth)
            .await
            .context("登出失败")?;
        self.nav.invalidate();
        Ok(())
    }
}

/// 统一 HTTP 客户端：连接池 / 超时 / UA。图片下载也复用它。
pub fn build_http() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(UA)
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(20))
        .pool_idle_timeout(Duration::from_secs(60))
        .pool_max_idle_per_host(8)
        .gzip(true)
        .build()
        .context("构建 HTTP 客户端失败")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn http_client_builds_with_browser_identity() {
        let http = build_http().expect("client");
        // 无法直接读默认头部，改用一次 clone 的 RequestBuilder 断言不 panic。
        let _ = http.get("https://api.bilibili.com/x/web-interface/nav");
        assert!(UA.contains("Chrome"));
    }

    /// 装配只依赖数据目录，不触碰网络：未登录也能构造。
    #[test]
    fn services_assemble_without_network() {
        let dir = tempfile::tempdir().unwrap();
        let services = Services::new(dir.path()).expect("services");
        assert!(dir.path().exists());
        // 同一份凭据文件被 provider 与登录插件共用。
        assert!(services.creds.cached().is_none());
    }
}
