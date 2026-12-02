//! 封面 / 头像图片缓存（内存 LRU + 限量并发）。
//!
//! 设计要点：
//! - **按 URL 去重**：同一封面上百次 `render` 只发一次请求；
//! - **并发上限**：同时最多 6 个下载，避免刷屏时打满连接池；
//! - **LRU 驱逐**：内存里最多留 400 张缩略图（一张 ~40KB 解码前字节）；
//! - **失败态缓存**：坏链只重试一次，不无限打转。

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use gpui::{Context, Image};

use crate::async_rt::dispatch;
use crate::data::Services;

/// 同时下载数上限。
const MAX_INFLIGHT: usize = 6;
/// 内存条目上限。
const MAX_ENTRIES: usize = 400;
/// 图片请求的 Referer（B 站图床对空 Referer 会 403）。
const REFERER: &str = "https://www.bilibili.com";

/// 一张图的可用状态。
#[derive(Clone, Debug)]
pub enum Cover {
    Loading,
    Ready(Arc<Image>),
    Failed,
}

impl Cover {
    pub fn ready(&self) -> Option<&Arc<Image>> {
        match self {
            Cover::Ready(image) => Some(image),
            _ => None,
        }
    }
}

/// 图片缓存实体。
pub struct Covers {
    http: reqwest::Client,
    entries: HashMap<String, Cover>,
    order: VecDeque<String>,
    inflight: HashSet<String>,
}

impl Covers {
    pub fn new(services: &Services) -> Self {
        Self {
            http: services.http.clone(),
            entries: HashMap::new(),
            order: VecDeque::new(),
            inflight: HashSet::new(),
        }
    }

    /// 取一张图；未命中时自动排队下载（本次返回 [`Cover::Loading`]）。
    pub fn get(&mut self, url: &str, cx: &mut Context<Self>) -> Cover {
        if url.is_empty() {
            return Cover::Failed;
        }
        if let Some(state) = self.entries.get(url) {
            return state.clone();
        }
        if self.inflight.len() < MAX_INFLIGHT && !self.inflight.contains(url) {
            self.inflight.insert(url.to_string());
            let request_url = url.to_string();
            let http = self.http.clone();
            let job = dispatch(async move { download(&http, &request_url).await });
            cx.spawn(async move |this, cx| {
                let (key, result) = match job.await {
                    Ok(pair) => pair,
                    Err(_) => return,
                };
                let _ = this.update(cx, |this, cx| {
                    this.settle(key, result);
                    cx.notify();
                });
            })
            .detach();
        }
        Cover::Loading
    }

    /// 命中 / 失败后落库，并做容量裁剪。
    fn settle(&mut self, key: String, result: Option<Arc<Image>>) {
        self.inflight.remove(&key);
        let state = match result {
            Some(image) => Cover::Ready(image),
            None => Cover::Failed,
        };
        if !self.order.contains(&key) {
            self.order.push_back(key.clone());
        }
        self.entries.insert(key, state);
        self.trim();
    }

    fn trim(&mut self) {
        while self.entries.len() > MAX_ENTRIES {
            match self.order.pop_front() {
                Some(oldest) => {
                    self.entries.remove(&oldest);
                }
                None => break,
            }
        }
    }

    /// 当前缓存条目数（诊断 / 测试用）。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 在飞请求数（诊断 / 测试用）。
    pub fn inflight(&self) -> usize {
        self.inflight.len()
    }
}

/// 下载并解码成 gpui 可渲染的 `Image`；失败返回 `None`。
async fn download(http: &reqwest::Client, url: &str) -> (String, Option<Arc<Image>>) {
    let key = url.to_string();
    let bytes = match http
        .get(url)
        .header(reqwest::header::REFERER, REFERER)
        .send()
        .await
    {
        Ok(resp) => match resp.error_for_status() {
            Ok(resp) => match resp.bytes().await {
                Ok(bytes) => bytes,
                Err(e) => {
                    log::warn!("图片读取失败 {url}: {e}");
                    return (key, None);
                }
            },
            Err(e) => {
                log::warn!("图片 HTTP 错误 {url}: {e}");
                return (key, None);
            }
        },
        Err(e) => {
            log::warn!("图片请求失败 {url}: {e}");
            return (key, None);
        }
    };

    let Some(format) = crate::imaging::sniff_format(&bytes) else {
        log::warn!("图片格式无法识别 {url}");
        return (key, None);
    };
    (
        key,
        Some(Arc::new(Image::from_bytes(format, bytes.to_vec()))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 缓存容量裁剪：超出上限后最旧的条目被驱逐。
    #[test]
    fn trim_evicts_oldest_first() {
        // 用不触网的 path 直接验证 LRU 骨架：Covers 需要一个 http Client。
        let http = reqwest::Client::new();
        let mut covers = Covers {
            http,
            entries: HashMap::new(),
            order: VecDeque::new(),
            inflight: HashSet::new(),
        };
        for i in 0..(MAX_ENTRIES + 10) {
            covers.settle(format!("k{i}"), None);
        }
        assert_eq!(covers.len(), MAX_ENTRIES);
        assert!(!covers.entries.contains_key("k0"));
        assert!(
            covers
                .entries
                .contains_key(&format!("k{}", MAX_ENTRIES + 9))
        );
    }

    /// 只有 `Ready` 才能取到图片；加载中/失败都返回 `None`（渲染走占位）。
    #[test]
    fn cover_ready_only_for_ready_state() {
        assert!(Cover::Loading.ready().is_none());
        assert!(Cover::Failed.ready().is_none());
    }
}
