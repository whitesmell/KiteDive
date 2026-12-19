//! Exercise the actual music coordinator without sending desktop events.
use serde_json::{json, Value};
use std::cell::RefCell;

#[path = "../src/music.rs"]
mod music;
#[derive(Default)]
struct Fixture {
    state: &'static str,
    ops: Vec<String>,
    live: bool,
    last_step: String,
    stall: bool,
    presses: Vec<i64>,
}
thread_local! {static MOCK:RefCell<Fixture>=RefCell::new(Fixture::default());}
fn valid(_: u64) -> Result<(), String> {
    MOCK.with_borrow(|m| {
        if m.live {
            Ok(())
        } else {
            Err("任务已取消".into())
        }
    })
}
fn update(_: u64, _: &str, note: &str) {
    MOCK.with_borrow_mut(|m| m.last_step = note.to_owned());
}
mod launcher {
    pub async fn launch(id: u64, name: String) -> Result<String, String> {
        assert_eq!(name, "QQ音乐");
        super::valid(id)?;
        Ok(name)
    }
}
mod platform {
    use super::*;
    pub async fn run(body: Value) -> Result<Value, String> {
        assert_eq!(body["epoch"], 17);
        valid(17)?;
        let op = body["op"].as_str().unwrap();
        MOCK.with_borrow_mut(|m|{
        m.ops.push(op.to_owned());
        let target=json!({"bundle":"com.tencent.QQMusicMac","token":"fixture"});
        if m.ops.len()>1{assert_eq!(body["target"],target);}
        match op{
        "musicStatus"=>{
            if m.state=="denied"{return Err("需要辅助功能".into())}
            if m.state=="numeric"{return Ok(json!({"target":target,"match":true,"playing":0,"paused":1}))}
            if m.state=="loading" && m.ops.len()==1{return Ok(json!({"target":target,"ready":false}))}
            if m.state=="loading"{m.state="playing"}
            let same=matches!(m.state,"playing"|"paused"|"unclear");
            Ok(json!({"target":target,"match":same,"playing":m.state=="playing","paused":m.state=="paused","artist":"BEYOND"}))
        }
        "musicResume"=>{m.state="playing";Ok(json!({}))},
        "musicSearch"=>{if m.state=="interrupt"{m.live=false}Ok(json!({"menu":true}))},
        "musicQuery"=>{assert_eq!(body["title"],"光辉岁月");assert_eq!(body["menu"],true);if m.state=="after_select_all"{m.live=false}Ok(json!({}))},
        "musicType"=>{assert_eq!(body["title"],"光辉岁月");if m.state=="before_submit"{m.live=false}Ok(json!({}))},
        "musicSubmit"=>{if m.state=="after_submit"{m.live=false}Ok(json!({}))},
        "musicDismissSuggestions"=>Ok(json!({})),
        "musicClock"=>Ok(json!({"elapsed":if m.stall{0}else{m.ops.iter().filter(|op|op.as_str()=="musicClock").count()}})),
        "musicLocate"=>{
            if matches!(m.state,"ambiguous"|"model"|"offline"|"tie") {
                let x=if m.ops.iter().filter(|o|o.as_str()=="musicLocate").count()>1 {518}else{324};
                return Ok(json!({"featured":if m.state=="tie"{""}else{"BEYOND"},"candidates":[
                    {"found":true,"artist":"OTHER","original":true,"x":x,"y":410},
                    {"found":true,"artist":"BEYOND","original":true,"x":x+1,"y":520}]}))
            }
            let relocated=m.ops.iter().filter(|o|o.as_str()=="musicLocate").count()>1;
            if m.state=="stale_always" || (m.state=="stale_once" && !relocated) {
                return Ok(json!({"stale":true,"found":true,"x":324,"y":410}))
            }
            if m.state=="ocr_down" || (!relocated && matches!(m.state,"ocr_once"|"ocr_cancel")) {
                if m.state=="ocr_cancel" {m.live=false;}
                return Ok(json!({"ocrError":"Vision 1"}))
            }
            Ok(json!({"found":m.state!="missing" && !(relocated && m.state=="gone"),"x":if relocated{518}else{324},"y":410,"artist":"BEYOND"}))
        },
        "musicSelect"=>{
            let x=body["point"]["x"].as_i64().unwrap();
            if m.state=="covered" || (matches!(m.state,"overlay"|"gone") && x==324) {return Ok(json!({"wait":true}))}
            if m.state=="pre_click"{m.live=false;return Err("已接管".into())}
            m.presses.push(x);
            if m.state=="lost"{return Err("回执丢失".into())}
            if m.state=="half"{m.live=false}
            Ok(json!({}))
        },
        "musicConfirmClick"=>{
            m.presses.push(body["point"]["x"].as_i64().unwrap());
            if m.state!="wrong"{m.state="playing"}Ok(json!({}))
        },
        _=>panic!("unscoped operation: {op}")
        }
    })
    }
}
async fn original_artist(_: u64, _: &str, names: &[String]) -> Option<String> {
    assert_eq!(names, ["OTHER", "BEYOND"]);
    MOCK.with_borrow(|m| match m.state {
        "model" => Some(names[0].clone()),
        "offline" => None,
        _ => panic!("unexpected model call"),
    })
}
async fn scenario(kind: &'static str) -> (Result<String, String>, Vec<String>) {
    MOCK.set(Fixture {
        state: kind,
        stall: kind == "stall",
        live: true,
        ..Default::default()
    });
    let result = music::play(17, &music::parse("QQ音乐播放光辉岁月").unwrap(), matches!(kind,"model"|"offline")).await;
    let ops = MOCK.with_borrow(|m| m.ops.clone());
    (result, ops)
}
#[tokio::test]
async fn loading_rechecks_before_searching() {
    let (r, ops) = scenario("loading").await;
    assert!(r.is_ok());
    assert_eq!(
        ops,
        [
            "musicStatus",
            "musicStatus",
            "musicStatus",
            "musicClock",
            "musicClock",
            "musicStatus"
        ]
    );
}
#[tokio::test]
async fn unclear_state_never_toggles_or_searches() {
    for state in ["unclear", "numeric"] {
        let (r, ops) = scenario(state).await;
        assert!(r.is_err());
        assert_eq!(ops, ["musicStatus"]);
    }
}
#[tokio::test]
async fn already_playing_does_not_toggle() {
    let (r, ops) = scenario("playing").await;
    assert!(r.unwrap().contains("BEYOND"));
    assert_eq!(
        ops,
        [
            "musicStatus",
            "musicStatus",
            "musicClock",
            "musicClock",
            "musicStatus"
        ]
    );
}
#[tokio::test]
async fn resume_only_paused_match() {
    let (r, ops) = scenario("paused").await;
    assert!(r.is_ok());
    assert_eq!(
        ops,
        [
            "musicStatus",
            "musicResume",
            "musicStatus",
            "musicClock",
            "musicClock",
            "musicStatus"
        ]
    );
}
#[tokio::test]
async fn search_select_then_recheck() {
    let (r, ops) = scenario("new").await;
    assert!(r.is_ok());
    assert_eq!(
        ops,
        [
            "musicStatus",
            "musicSearch",
            "musicQuery",
            "musicType",
            "musicSubmit",
            "musicDismissSuggestions",
            "musicLocate",
            "musicSelect",
            "musicConfirmClick",
            "musicStatus",
            "musicClock",
            "musicClock",
            "musicStatus"
        ]
    );
}
#[tokio::test]
async fn permission_and_interruption() {
    let (r, ops) = scenario("denied").await;
    assert!(r.is_err());
    assert_eq!(ops, ["musicStatus"]);
    let (r, ops) = scenario("interrupt").await;
    assert!(r.is_err());
    assert_eq!(ops, ["musicStatus", "musicSearch"]);
    let (r, ops) = scenario("after_select_all").await;
    assert!(r.is_err());
    assert_eq!(ops, ["musicStatus", "musicSearch", "musicQuery"]);
    let (r, ops) = scenario("before_submit").await;
    assert!(r.is_err());
    assert_eq!(ops.last().unwrap(), "musicType");
    let (r, ops) = scenario("after_submit").await;
    assert!(r.is_err());
    assert_eq!(ops.last().unwrap(), "musicSubmit");
}
#[tokio::test]
async fn prefer_original_then_use_qq_order_and_refresh_after_model() {
    for (kind, reads, x) in [("ambiguous",1,325),("tie",1,324),("model",2,518),("offline",2,519)] {
        let (r, ops) = scenario(kind).await;
        assert!(r.is_ok(), "{kind}: {r:?}");
        assert_eq!(ops.iter().filter(|s| *s == "musicLocate").count(), reads);
        MOCK.with_borrow(|m| assert_eq!(m.presses, [x,x]));
    }
}
#[tokio::test]
async fn slow_initialization_never_clicks_an_expired_result() {
    assert!(scenario("stale_once").await.0.is_ok());
    MOCK.with_borrow(|m| assert_eq!(m.presses, [518, 518]));
    assert!(scenario("stale_always").await.0.is_err());
    MOCK.with_borrow(|m| assert!(m.presses.is_empty()));
}
#[tokio::test]
async fn recognition_retry_is_read_only_and_bounded() {
    let (r, ops) = scenario("ocr_once").await;
    assert!(r.is_ok());
    assert_eq!(ops.iter().filter(|s| *s=="musicLocate").count(), 2);
    assert_eq!(ops.iter().filter(|s| *s=="musicSubmit").count(), 1);
    MOCK.with_borrow(|m| assert_eq!(m.presses, [518, 518]));
    for (state, count) in [("ocr_down", 2), ("ocr_cancel", 1)] {
        let (r, ops) = scenario(state).await;
        assert!(r.is_err());
        assert_eq!(ops.iter().filter(|s| *s=="musicLocate").count(), count);
        MOCK.with_borrow(|m| assert!(m.presses.is_empty()));
    }
}
#[tokio::test]
async fn obstruction_rechecks_before_click() {
    let (r, ops) = scenario("overlay").await;
    assert!(r.is_ok());
    MOCK.with_borrow(|m| assert_eq!(m.presses, [518, 518]));
    assert!(ops.ends_with(&[
        "musicSelect".into(),
        "musicLocate".into(),
        "musicSelect".into(),
        "musicConfirmClick".into(),
        "musicStatus".into(),
        "musicClock".into(),
        "musicClock".into(),
        "musicStatus".into()
    ]));
}
#[tokio::test]
async fn stalled_progress_never_repeats_click() {
    let (r, ops) = scenario("stall").await;
    assert!(r.unwrap_err().contains("播放进度"));
    assert_eq!(
        ops.iter().filter(|x| x.as_str() == "musicSelect").count(),
        1
    );
}
#[tokio::test]
async fn missing_result_does_not_click() {
    let (r, ops) = scenario("missing").await;
    assert!(r.is_err());
    assert!(!ops.iter().any(|o| o == "musicSelect"));
}
#[tokio::test]
async fn mismatch_does_not_repeat_or_report_success() {
    let (r, ops) = scenario("wrong").await;
    assert!(r.is_err());
    assert_eq!(ops.iter().filter(|o| *o == "musicSelect").count(), 1);
}

#[test]
fn correction_never_becomes_a_search_term() {
    for s in [
        "打开 qq 音乐播放光辉岁月改成海阔天空",
        "打开qq 音乐播放光辉岁月改成海阔天空",
        "打开QQ音乐播放光辉岁月改成海阔天空",
        "QQ音乐播放光辉岁月换成",
        "QQ音乐播放光辉岁月不对",
        // Half-sentence
        "打开QQ音乐，播放光辉岁月，改成",
        "QQ音乐播放光辉岁月，改为播放",
        // Multiple revisions
        "打开QQ音乐，播放光辉岁月，改成海阔天空，再改成真的爱你",
        "打开QQ音乐，播放光辉岁月，改成海阔天空改成真的爱你",
        // Negations
        "打开QQ音乐，播放光辉岁月，不要改成海阔天空",
        "打开QQ音乐，播放光辉岁月，别换成海阔天空",
        "打开QQ音乐，播放光辉岁月，不用改",
        "打开QQ音乐，播放光辉岁月，算了",
        // Invalid characters / overly long
        "打开QQ音乐，播放光辉岁月，改成海阔天空@bad",
        "打开QQ音乐，播放光辉岁月，改成一二三四五六七八九十一二三四五六七八九十一二三四五六七八九十一二三四五六七八九十一二三四五六",
    ] {
        assert_eq!(music::song(s), None, "expected draft (None) for: {s}");
    }
    assert_eq!(
        music::song("QQ音乐播放《改成海阔天空》").as_deref(),
        Some("改成海阔天空")
    );
    assert_eq!(
        music::song("打开QQ音乐，播放《我的祖国》").as_deref(),
        Some("我的祖国")
    );
    assert_eq!(
        music::song("打开我 q q 音乐播放我的祖国").as_deref(),
        Some("我的祖国")
    );
}

#[test]
fn punctuated_single_replacement_resolves_target_song() {
    for (speech, title) in [
        ("打开 QQ 音乐播放光辉岁月，改成海阔天空", "海阔天空"),
        ("QQ 音乐播放光辉岁月，换成海阔天空", "海阔天空"),
        ("打开QQ音乐，播放光辉岁月，改为播放海阔天空", "海阔天空"),
        ("打开QQ音乐播放光辉岁月;换为放一首海阔天空", "海阔天空"),
        ("QQ音乐播放光辉岁月，改播听海阔天空", "海阔天空"),
        ("打开QQ音乐，播放光辉岁月，改成《我的祖国》", "我的祖国"),
        ("打开QQ音乐，播放我的祖国，换成我的歌", "我的歌"),
    ] {
        let req = music::parse(speech).unwrap_or_else(|| panic!("expected Some for: {speech}"));
        assert_eq!(req.title, title, "for: {speech}");
        assert_eq!(req.artist, None, "for: {speech}");
    }
    let with_artist = music::parse("打开QQ音乐，播放光辉岁月，改成BEYOND的《海阔天空》").unwrap();
    assert_eq!(with_artist.title, "海阔天空");
    assert_eq!(with_artist.artist.as_deref(), Some("BEYOND"));
}

#[tokio::test]
async fn no_replay_after_interruption_or_uncertain_delivery() {
    for (kind, count) in [
        ("gone", 0),
        ("covered", 0),
        ("pre_click", 0),
        ("half", 1),
        ("lost", 1),
    ] {
        let (result, _) = scenario(kind).await;
        assert!(result.is_err(), "{kind}");
        MOCK.with_borrow(|m| assert_eq!(m.presses.len(), count, "{kind}"));
    }
}
