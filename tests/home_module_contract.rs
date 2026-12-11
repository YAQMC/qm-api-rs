//! 契约测试: 手机端首页推荐模块刷新 (`music.recommend.RecommendFeed`
//! `refresh_info`) 与 `minister` 推荐补全. 全部使用注入 transport, 不触网.

use async_trait::async_trait;
use qqmusic_api::{
    ApiTransport, Client, Credential, HttpBody, Platform, QmError, Result, TransportRequest,
    TransportResponse,
};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc, Mutex,
};

/// 按 module/method 分派响应的 mock transport, 并记录请求参数.
struct Dispatcher {
    feed: Value,
    /// 带 `refresh_info` 的请求改用这份响应 (模拟"整页 feed 里没有该楼层").
    refresh_feed: Option<Value>,
    feed_code: i64,
    tracks: Value,
    seen: Mutex<Vec<(String, String, Value)>>,
    android_bootstrap: AtomicUsize,
}

impl Dispatcher {
    fn new(feed: Value) -> Arc<Self> {
        Self::with_code(feed, 0)
    }

    fn with_code(feed: Value, feed_code: i64) -> Arc<Self> {
        Arc::new(Self {
            feed,
            refresh_feed: None,
            feed_code,
            tracks: json!({"tracks":[]}),
            seen: Mutex::new(Vec::new()),
            android_bootstrap: AtomicUsize::new(0),
        })
    }
}

#[async_trait]
impl ApiTransport for Dispatcher {
    async fn execute(&self, request: TransportRequest) -> Result<TransportResponse> {
        // Android 平台首次请求会先拉 qimei 设备标识, 这里就地满足, 不计入 CGI 记录.
        if request.url.contains("/tme/trpc/proxy") {
            self.android_bootstrap.fetch_add(1, Ordering::Relaxed);
            return Ok(TransportResponse {
                status: 200,
                final_url: request.url,
                headers: vec![],
                body: br#"{"data":"{\"data\":{\"q16\":\"q16\",\"q36\":\"q36\"}}"}"#.to_vec(),
            });
        }
        assert_eq!(request.url, "https://u.y.qq.com/cgi-bin/musicu.fcg");
        let HttpBody::Json(body) = request.body else {
            panic!("JSON CGI expected");
        };
        let module = body["req_0"]["module"].as_str().unwrap().to_owned();
        let method = body["req_0"]["method"].as_str().unwrap().to_owned();
        let param = body["req_0"]["param"].clone();
        // 设备会话握手与业务请求无关, 就地满足且不计入记录.
        if module == "music.getSession.session" {
            self.android_bootstrap.fetch_add(1, Ordering::Relaxed);
            return Ok(TransportResponse {
                status: 200,
                final_url: request.url,
                headers: vec![],
                body: serde_json::to_vec(
                    &json!({"code":0,"req_0":{"code":0,"data":{"session":{"uid":"u1","sid":"s1"}}}}),
                )
                .unwrap(),
            });
        }
        self.seen
            .lock()
            .unwrap()
            .push((module.clone(), method.clone(), param.clone()));
        let feed_body = if param.get("refresh_info").is_some() {
            self.refresh_feed.as_ref().unwrap_or(&self.feed)
        } else {
            &self.feed
        };
        let payload = if module == "music.recommend.RecommendFeed" {
            json!({"code":0,"req_0":{"code":self.feed_code,"data":feed_body}})
        } else if module == "music.trackInfo.UniformRuleCtrl" {
            json!({"code":0,"req_0":{"code":0,"data":self.tracks}})
        } else {
            panic!("unexpected module {module}");
        };
        Ok(TransportResponse {
            status: 200,
            final_url: request.url,
            headers: vec![],
            body: serde_json::to_vec(&payload).unwrap(),
        })
    }
}

fn client_with(musicid: i64, transport: Arc<Dispatcher>) -> Client {
    let cred = if musicid == 0 {
        None
    } else {
        Some(Credential {
            musicid,
            musickey: "synthetic-token".into(),
            ..Default::default()
        })
    };
    Client::new_with_transport(cred, Some(Platform::Android), transport)
}

/// 构造 12 个 niche × 3 张卡的 shelf 207, 外加一个无关 shelf 302.
fn feed_fixture() -> Value {
    let mut niches = Vec::new();
    for niche in 0..12 {
        let mut cards = Vec::new();
        for slot in 0..3 {
            let id = 7_000_000 + niche * 10 + slot;
            cards.push(json!({
                "id": id.to_string(),
                "title": format!("Song {id}"),
                "subtitle": "Singer",
                "cover": "https://y.gtimg.cn/music/photo_new/T002R150x150M000x.jpg",
                "type": 200,
                "jumptype": 10046,
                "subtype": 201,
                "miscellany": {"tempVKey": "vk", "shelf_type": "5"}
            }));
        }
        niches.push(json!({"id": niche, "v_card": cards}));
    }
    json!({
        "retcode": 0,
        "v_shelf": [
            {"id": 207, "title_content": "大家都在听", "v_niche": niches},
            {"id": 302, "title_content": "", "v_niche": [{"v_card":[
                {"id":"https://y.qq.com/x","type":-1,"subtype":950}
            ]}]}
        ]
    })
}

#[tokio::test]
async fn refreshes_only_requested_shelf_and_forwards_seen_ids() {
    let transport = Dispatcher::new(feed_fixture());
    let client = client_with(0, transport.clone());

    let module = client
        .recommend
        .get_home_module("minister@5@liked_songs", "207", &[11, 22])
        .await
        .unwrap();

    assert_eq!(module.shelf_id, Some(207));
    assert_eq!(module.title, "大家都在听");
    assert_eq!(module.cards.len(), 36);
    assert_eq!(module.cards[0].song_id(), Some(7_000_000));
    assert_eq!(
        module.cards[0].cover_url,
        "https://y.gtimg.cn/music/photo_new/T002R150x150M000x.jpg"
    );
    assert_eq!(module.cards[0].temp_vkey, "vk");
    assert_eq!(module.cards[0].shelf_type, "5");

    let seen = transport.seen.lock().unwrap();
    assert_eq!(seen.len(), 1);
    let (module_name, method, param) = &seen[0];
    assert_eq!(module_name, "music.recommend.RecommendFeed");
    assert_eq!(method, "get_recommend_feed");
    assert_eq!(param["refresh_info"]["ModuleID"], "minister@5@liked_songs");
    assert_eq!(param["refresh_info"]["ShelfID"], "207");
    assert_eq!(
        param["v_uniq"],
        json!(["11", "22"]),
        "seen ids 需以字符串提交"
    );
    assert_eq!(param["v_cache"], json!([]));
    assert_eq!(param["ext"]["has_login"], "0");
    assert!(param["client_time"].as_i64().unwrap() > 0);
}

#[tokio::test]
async fn marks_has_login_when_credential_present() {
    let transport = Dispatcher::new(feed_fixture());
    let client = client_with(20002, transport.clone());

    client
        .recommend
        .get_home_module("minister@24@new_user_songs", "207", &[])
        .await
        .unwrap();

    let seen = transport.seen.lock().unwrap();
    assert_eq!(seen[0].2["ext"]["has_login"], "1");
}

#[tokio::test]
async fn pins_android_platform_even_for_web_clients() {
    // 该手机端协议在 Web comm 下不下发 shelf 207; 实现必须强制 Android 平台,
    // 即便调用方客户端默认是 Web.
    let transport = Dispatcher::new(feed_fixture());
    let client = Client::new_with_transport(None, Some(Platform::Web), transport.clone());

    let module = client
        .recommend
        .get_home_module("minister@5@liked_songs", "207", &[])
        .await
        .unwrap();

    assert_eq!(module.cards.len(), 36);
    assert!(
        transport.android_bootstrap.load(Ordering::Relaxed) > 0,
        "应触发 Android 端会话/qimei 引导"
    );
}

#[tokio::test]
async fn explicit_credential_overrides_global_has_login() {
    let transport = Dispatcher::new(feed_fixture());
    let client = client_with(20002, transport.clone());
    let anonymous = Credential::default();

    client
        .recommend
        .get_home_module_with_credential("minister@5@liked_songs", "207", &[], Some(&anonymous))
        .await
        .unwrap();

    let seen = transport.seen.lock().unwrap();
    assert_eq!(seen[0].2["ext"]["has_login"], "0");
}

#[tokio::test]
async fn minister_recommendations_dedupe_and_fetch_tracks() {
    let mut feed = feed_fixture();
    // 注入一个重复歌曲卡, 验证去重后只请求一次.
    feed["v_shelf"][0]["v_niche"][0]["v_card"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"7000000","type":200}));
    let mut transport = Dispatcher::new(feed);
    Arc::get_mut(&mut transport).unwrap().tracks = json!({"tracks":[
        {"id": 7_000_000, "mid": "m0", "name": "Song 7000000"},
        {"id": 7_000_001, "mid": "m1", "name": "Song 7000001"}
    ]});
    let client = client_with(0, transport.clone());

    let songs = client
        .recommend
        .get_minister_recommendations(&[])
        .await
        .unwrap();
    assert_eq!(songs.len(), 2);
    assert_eq!(songs[0].id, 7_000_000);
    assert_eq!(songs[1].mid, "m1");

    let seen = transport.seen.lock().unwrap();
    assert_eq!(seen.len(), 2);
    let (module, method, param) = &seen[1];
    assert_eq!(module, "music.trackInfo.UniformRuleCtrl");
    assert_eq!(method, "CgiGetTrackInfo");
    let ids = param["ids"].as_array().unwrap();
    assert_eq!(ids.len(), 36, "重复卡去重后应为 36 首");
    let unique: std::collections::HashSet<i64> = ids.iter().map(|v| v.as_i64().unwrap()).collect();
    assert_eq!(unique.len(), ids.len(), "ids 不应重复");
    assert_eq!(unique.len(), 36);
}

#[tokio::test]
async fn missing_shelf_is_protocol_error() {
    let mut feed = feed_fixture();
    feed["v_shelf"] = json!([{"id": 302, "v_niche": []}]);
    let transport = Dispatcher::new(feed);
    let client = client_with(0, transport.clone());

    let err = client
        .recommend
        .get_home_module("minister@5@liked_songs", "207", &[])
        .await
        .unwrap_err();
    assert!(matches!(err, QmError::Protocol { .. }), "got {err:?}");
}

#[tokio::test]
async fn invalid_inputs_rejected_before_transport() {
    let transport = Dispatcher::new(feed_fixture());
    let client = client_with(0, transport.clone());

    for (module, shelf, seen) in [
        ("", "207", vec![]),
        ("minister@5@liked_songs", "abc", vec![]),
        ("minister@5@liked_songs", "0", vec![]),
        ("minister\nid", "207", vec![]),
        ("minister@5@liked_songs", "207", vec![0]),
    ] {
        let err = client
            .recommend
            .get_home_module(module, shelf, &seen)
            .await
            .unwrap_err();
        assert!(
            matches!(err, QmError::ValueError(_)),
            "{module:?} {shelf} -> {err:?}"
        );
    }
    assert_eq!(transport.seen.lock().unwrap().len(), 0);
}

#[tokio::test]
async fn nonzero_retcode_maps_to_error() {
    let transport = Dispatcher::with_code(feed_fixture(), 11915);
    let client = client_with(0, transport);

    let err = client
        .recommend
        .get_home_module("minister@5@liked_songs", "207", &[])
        .await
        .unwrap_err();
    // 非 0 业务码不应被视为成功.
    assert!(
        !matches!(
            err,
            QmError::Protocol {
                stage: "recommend.home.module.shelf",
                ..
            }
        ),
        "got {err:?}"
    );
}

#[tokio::test]
async fn minister_detailed_reports_server_title() {
    let mut transport = Dispatcher::new(feed_fixture());
    Arc::get_mut(&mut transport).unwrap().tracks = json!({"tracks":[
        {"id": 7_000_000, "mid": "m0", "name": "Song 7000000"}
    ]});
    let client = client_with(0, transport.clone());

    let result = client
        .recommend
        .get_minister_recommendations_detailed(&[])
        .await
        .unwrap();
    assert_eq!(result.title, "大家都在听");
    assert_eq!(result.songs.len(), 1);
    assert_eq!(result.songs[0].id, 7_000_000);
}

#[tokio::test]
async fn minister_detailed_tolerates_missing_title() {
    let mut feed = feed_fixture();
    feed["v_shelf"][0]
        .as_object_mut()
        .unwrap()
        .remove("title_content");
    let mut transport = Dispatcher::new(feed);
    Arc::get_mut(&mut transport).unwrap().tracks = json!({"tracks":[
        {"id": 7_000_000, "mid": "m0", "name": "Song 7000000"}
    ]});
    let client = client_with(0, transport.clone());

    let result = client
        .recommend
        .get_minister_recommendations_detailed(&[])
        .await
        .unwrap();
    assert_eq!(result.title, "");
    assert_eq!(result.songs.len(), 1);
}

#[tokio::test]
async fn minister_detailed_composes_template_and_content_like_the_mobile_client() {
    // 手机端: template.replaceFirst("{String}", content), 内容可以是昵称/歌手/歌曲名.
    let mut feed = feed_fixture();
    feed["v_shelf"][0]["title_template"] = json!("「{String}」，这是你的惊喜好歌✨");
    feed["v_shelf"][0]["title_content"] = json!("Alma");
    let mut transport = Dispatcher::new(feed);
    Arc::get_mut(&mut transport).unwrap().tracks = json!({"tracks":[
        {"id": 7_000_000, "mid": "m0", "name": "Song 7000000"}
    ]});
    let client = client_with(0, transport.clone());

    let result = client
        .recommend
        .get_minister_recommendations_detailed(&[])
        .await
        .unwrap();
    assert_eq!(result.title, "「Alma」，这是你的惊喜好歌✨");

    // 模板无占位符时直接使用模板文案.
    let mut feed = feed_fixture();
    feed["v_shelf"][0]["title_template"] = json!("从你的红心歌曲开始探索");
    feed["v_shelf"][0]["title_content"] = json!("Alma");
    let mut transport = Dispatcher::new(feed);
    Arc::get_mut(&mut transport).unwrap().tracks = json!({"tracks":[
        {"id": 7_000_000, "mid": "m0", "name": "Song 7000000"}
    ]});
    let client = client_with(0, transport.clone());
    let result = client
        .recommend
        .get_minister_recommendations_detailed(&[])
        .await
        .unwrap();
    assert_eq!(result.title, "从你的红心歌曲开始探索");
}

#[tokio::test]
async fn minister_detailed_drives_from_the_mobile_feed_shelf() {
    // 手机端不硬编码推荐模块: 用 feed 里 shelf 207 的 moduleID + 标题.
    let mut feed = feed_fixture();
    feed["v_shelf"][0]["extra_info"] = json!({"moduleID": "minister@1@331458579"});
    feed["v_shelf"][0]["title_template"] = json!("听「{String}」也会喜欢💗");
    feed["v_shelf"][0]["title_content"] = json!("风摇盛夏");
    let mut transport = Dispatcher::new(feed);
    Arc::get_mut(&mut transport).unwrap().tracks = json!({"tracks":[
        {"id": 7_000_000, "mid": "m0", "name": "Song 7000000"}
    ]});
    let client = client_with(20002, transport.clone());

    let result = client
        .recommend
        .get_minister_recommendations_detailed_with_credential(
            &[],
            Some(&Credential {
                musicid: 20002,
                musickey: "synthetic-token".into(),
                ..Default::default()
            }),
        )
        .await
        .unwrap();
    assert_eq!(result.title, "听「风摇盛夏」也会喜欢💗");
    assert_eq!(result.songs.len(), 1);

    let seen = transport.seen.lock().unwrap();
    let (_, _, param) = &seen[0];
    // 整页 feed 请求: 无 refresh_info, 带手机端参数.
    assert!(param.get("refresh_info").is_none());
    assert_eq!(param["direction"], 0);
    assert_eq!(param["page"], 1);
    assert_eq!(param["v_cache"], json!([]));
    assert_eq!(param["ext"]["has_login"], "1");
    assert!(param["client_time"].as_i64().unwrap() > 0);
    assert_eq!(seen.len(), 2, "feed + 批量取歌, 不应再额外刷新楼层");
}

#[tokio::test]
async fn minister_detailed_falls_back_to_refresh_when_feed_lacks_the_shelf() {
    // 整页 feed 里没有 207(例如 AB 实验), 应退回 refresh_info 刷新 minister 模块.
    let mut feed = feed_fixture();
    feed["v_shelf"] = json!([{"id": 272, "v_niche": [{"v_card":[{"id":"x"}]}]}]);
    let mut transport = Dispatcher::new(feed);
    {
        let guard = Arc::get_mut(&mut transport).unwrap();
        guard.refresh_feed = Some(feed_fixture());
        guard.tracks = json!({"tracks":[{"id": 7_000_000, "mid": "m0", "name": "Song"}]});
    }
    let client = client_with(0, transport.clone());

    let result = client
        .recommend
        .get_minister_recommendations_detailed(&[])
        .await
        .unwrap();
    assert_eq!(result.title, "大家都在听");
    assert_eq!(result.songs.len(), 1);

    let seen = transport.seen.lock().unwrap();
    assert_eq!(seen[0].2.get("refresh_info"), None, "第一次应是整页 feed");
    assert_eq!(
        seen[1].2["refresh_info"]["ModuleID"],
        "minister@5@liked_songs"
    );
    assert_eq!(seen[1].2["refresh_info"]["ShelfID"], "207");
}
