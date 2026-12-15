use async_trait::async_trait;
use qqmusic_api::{
    ApiTransport, Client, Credential, HttpBody, HttpMethod, Platform, Result, TransportRequest,
    TransportResponse,
};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct RecordingTransport(Mutex<Vec<Value>>);

#[async_trait]
impl ApiTransport for RecordingTransport {
    async fn execute(&self, request: TransportRequest) -> Result<TransportResponse> {
        assert_eq!(request.method, HttpMethod::Post);
        let HttpBody::Json(payload) = request.body else {
            panic!("expected JSON");
        };
        self.0.lock().unwrap().push(payload.clone());
        let method = payload["req_0"]["method"].as_str().unwrap();
        let data = match method {
            "GetListenReportHome" => json!({
                "reportDate": "20261215",
                "userInfo": {"nick": "tester", "uin": "enc**"},
                "listenTime": {"durationchart": null, "listenTimeMin": 30}
            }),
            "GetOverview" => json!({
                "bar": {"202612": 66},
                "card": {"cmd": 8, "title": "#月度艺人"},
                "modules": null,
                "modulesEnable": true
            }),
            "GetListenAge" => json!({"age": {"age": 21.6}, "period": 2}),
            "GetMoodReport" => json!({"concentration": {"concentration": 51}, "period": 3}),
            "GetMoodCurve" => json!({"curve": [{"date": "20261201", "moodIndex": 9}]}),
            "Home" => json!({"header": {"cur": 88}, "genr": {"tracks": null}}),
            "TgTrend" => json!({"trends": {"dim": 1, "recently": []}}),
            "GetStarAtlas" => json!({
                "totalSingerCnt": 740,
                "singersByPlayCnt": [{"singerId": 980851, "singerName": "HOYO-MiX"}]
            }),
            "GetStarAtlasSingerDetail" => json!({"singerName": "HOYO-MiX", "tracks": []}),
            "GetLyricKeyword" => json!({"cur": {"word": "Time"}, "songList": []}),
            "GetPageData" => json!({"selectType": 1, "topModule": {"currentListenTime": 30}}),
            "GetIncludedDevices" => json!({"devices": [{"deviceType": 1, "name": "手机端"}]}),
            "GetMusicMomentCardsByDate" => json!({"days": [], "hasMore": false}),
            "GetPlayCurve" => json!({"curve": [{"date": "20261215", "value": 0}]}),
            _ => panic!("unexpected method: {method}"),
        };
        Ok(TransportResponse {
            status: 200,
            final_url: request.url,
            headers: vec![],
            body: serde_json::to_vec(&json!({"code":0,"req_0":{"code":0,"data":data}})).unwrap(),
        })
    }
}

fn credential() -> Credential {
    Credential {
        musicid: 10001,
        str_musicid: "10001".into(),
        musickey: "synthetic-key".into(),
        ..Default::default()
    }
}

#[tokio::test]
async fn all_listen_report_endpoints_use_expected_modules_and_parameters() {
    let transport = Arc::new(RecordingTransport::default());
    let client =
        Client::new_with_transport(Some(credential()), Some(Platform::Web), transport.clone());

    let home = client
        .listen_report
        .get_home(Some("2026-12-15"), None)
        .await
        .unwrap();
    assert_eq!(home.report_date, "20261215");
    assert_eq!(home.user_info.nick, "tester");
    assert!(home.listen_time.duration_chart.is_empty());

    let overview = client.listen_report.get_overview(None).await.unwrap();
    assert_eq!(overview.bar.get("202612"), Some(&66));
    assert!(overview.modules.is_empty());

    let age = client.listen_report.get_listen_age(None).await.unwrap();
    assert_eq!(age.age.age, 21.6);
    let mood = client.listen_report.get_mood_report(None).await.unwrap();
    assert_eq!(mood.concentration.concentration, 51);
    let curve = client
        .listen_report
        .get_mood_curve(Some("2026-12"), None)
        .await
        .unwrap();
    assert_eq!(curve.curve[0].mood_index, 9);
    let taste = client
        .listen_report
        .get_taste_diversity(None)
        .await
        .unwrap();
    assert_eq!(taste.header.cur, 88);
    assert!(taste.genr.tracks.is_empty());
    let trends = client
        .listen_report
        .get_taste_diversity_trends(None)
        .await
        .unwrap();
    assert_eq!(trends.trends.dim, 1);
    let atlas = client.listen_report.get_star_atlas(None).await.unwrap();
    assert_eq!(atlas.singers_by_play_cnt[0].singer_id, 980851);
    let singer = client
        .listen_report
        .get_star_atlas_singer_detail(980851, None)
        .await
        .unwrap();
    assert_eq!(singer.singer_name, "HOYO-MiX");
    let lyric = client.listen_report.get_lyric_keyword(None).await.unwrap();
    assert_eq!(lyric.cur.word, "Time");
    let listen_time = client
        .listen_report
        .get_listen_time(Some(2), None)
        .await
        .unwrap();
    assert_eq!(listen_time.top_module.current_listen_time, 30);
    let devices = client
        .listen_report
        .get_included_devices(None)
        .await
        .unwrap();
    assert_eq!(devices.devices[0].name, "手机端");
    let moments = client
        .listen_report
        .get_moment_cards_by_date(Some("20261215"), None)
        .await
        .unwrap();
    assert!(moments.days.is_empty());
    let play_curve = client
        .listen_report
        .get_play_curve(Some("20261201"), Some("20261215"), None)
        .await
        .unwrap();
    assert_eq!(play_curve.curve.len(), 1);

    let requests = transport.0.lock().unwrap();
    let expected = [
        (
            "music.individuation.ListenReportSvr",
            "GetListenReportHome",
            json!({"date": "20261215"}),
        ),
        (
            "music.individuation.ListenReportSvr",
            "GetOverview",
            json!({}),
        ),
        (
            "music.individuation.ListenReportAgeMoodSvr",
            "GetListenAge",
            json!({}),
        ),
        (
            "music.individuation.ListenReportAgeMoodSvr",
            "GetMoodReport",
            json!({}),
        ),
        (
            "music.individuation.ListenReportAgeMoodSvr",
            "GetMoodCurve",
            json!({"month": "202612"}),
        ),
        ("music.individuation.TasteDiversity", "Home", json!({})),
        ("music.individuation.TasteDiversity", "TgTrend", json!({})),
        (
            "music.individuation.StarAtlasSvr",
            "GetStarAtlas",
            json!({}),
        ),
        (
            "music.individuation.StarAtlasSvr",
            "GetStarAtlasSingerDetail",
            json!({"singerId": 980851}),
        ),
        (
            "music.individuation.LyricKeywordSvr",
            "GetLyricKeyword",
            json!({}),
        ),
        (
            "music.individuation.ListenReportTimeSrv",
            "GetPageData",
            json!({"selectType": 2}),
        ),
        (
            "music.individuation.ListenReportTimeSrv",
            "GetIncludedDevices",
            json!({}),
        ),
        (
            "music.individuation.ListenReportMusicMomentSvr",
            "GetMusicMomentCardsByDate",
            json!({"date": "20261215"}),
        ),
        (
            "music.individuation.ListenReportMusicMomentSvr",
            "GetPlayCurve",
            json!({"startDate": "20261201", "endDate": "20261215"}),
        ),
    ];
    assert_eq!(requests.len(), expected.len());
    for (request, (module, method, param)) in requests.iter().zip(expected) {
        assert_eq!(request["req_0"]["module"], module);
        assert_eq!(request["req_0"]["method"], method);
        assert_eq!(request["req_0"]["param"], param);
    }
}

#[tokio::test]
async fn listen_report_requires_login_without_network() {
    let transport = Arc::new(RecordingTransport::default());
    let client = Client::new_with_transport(None, Some(Platform::Web), transport.clone());
    let error = client.listen_report.get_overview(None).await.unwrap_err();
    assert!(matches!(error, qqmusic_api::QmError::CredentialInvalid(_)));
    assert!(transport.0.lock().unwrap().is_empty());
}
