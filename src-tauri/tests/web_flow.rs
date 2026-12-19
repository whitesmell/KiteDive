//! Exercise the production planner loop with an in-memory browser and gateway.
use serde_json::{json, Value};
use std::{cell::RefCell, collections::VecDeque};

#[allow(dead_code)]
#[path = "../src/model.rs"]
mod live;
#[path = "../src/web.rs"]
mod web;
#[derive(Default)]
struct Mock {
    actions: Vec<String>,
    requests: Vec<Value>,
    payloads: Vec<Value>,
    decisions: VecDeque<Value>,
    stop: bool,
    fault: String,
    reads: usize,
    model_calls: usize,
    open_attempts: usize,
}
thread_local! {static MOCK: RefCell<Mock> = RefCell::default();}
fn valid(_: u64) -> Result<(), String> {
    MOCK.with_borrow(|m| {
        if m.stop {
            Err("cancelled".into())
        } else {
            Ok(())
        }
    })
}
fn begin_draft(id:u64) -> Result<(),String> {valid(id)}
fn update(_: u64, _: &str, _: &str) {}
async fn web_gateways(_: &mut live::Models, backup: bool)
    -> Result<(model::Gateway, model::Gateway, Option<model::Gateway>), String> {
    Ok((model::Gateway("planner"), model::Gateway("audit"), backup.then_some(model::Gateway("reserve"))))
}
mod model {
    use super::*;
    pub use live::{redact_before_truncate, redact_json, redact_str, Models};
    pub struct Gateway(pub &'static str);
    impl Gateway {
        pub fn entry(&self,_:&str,_:&Models,_:bool,_:Option<Value>)->Option<Value>{None}
        pub async fn query(&self, model: &str, fallback: Option<(&Gateway, &str)>, system: &str, body: &Value) -> Result<Value, String> {
            if MOCK.with_borrow(|m|m.fault.starts_with("draft")) {
                assert_eq!(fallback.map(|(gw, id)| (gw.0, id)), Some(("reserve", "reserve")));
                assert_eq!(self.0, model);
                assert_eq!(model, if body.get("candidate").is_some(){"audit"}else{"planner"});
            }
            assert!(!body.to_string().contains("private-token"));
            if MOCK.with_borrow(|m| matches!(m.fault.as_str(), "gateway" | "detour" | "mixed"))
                && body.get("nodes").is_some()
            {
                let gw = live::Gateway::public_web()?;
                let reply = gw.query(model, fallback.map(|(_, id)| (&gw, id)), system, body).await?;
                println!("model={model} recovery={} decision={reply}", body["recovery"]);
                return Ok(reply);
            }
            MOCK.with_borrow_mut(|m| {
                m.model_calls += 1;
                m.payloads.push(body.clone());
                if body.get("task").is_some() && body.get("nodes").is_some() {
                    assert!(body.get("goal").is_none());
                    return Ok(match m.fault.as_str() {
                        "reject" => json!({"retry":"wrong author"}),
                        "fiction" => json!({"accept":"Not on this page"}),
                        _ => json!({"accept":"Release Zebra"}),
                    });
                }
                if m.fault == "route" && body.get("nodes").is_some() {
                    if m.requests.len() == 3 {
                        assert_eq!(body["first"], true);
                        assert_eq!(body["history"][0]["evidence"], "Release Zebra");
                        assert_eq!(body["history"][1]["failed"], "obsolete");
                        assert!(body["visited"]
                            .as_array()
                            .unwrap()
                            .contains(&json!("https://example.org/news/37")));
                    }
                    return Ok(m.decisions.pop_front().unwrap());
                }
                if m.fault == "takeover" && body.get("nodes").is_some() {
                    m.stop = true
                }
                if body["recovery"].is_string() {
                    assert_eq!(body["goal"], "latest release");
                    match m.fault.as_str() {
                        "insert" => {
                            assert_eq!(body["nodes"][0][2], "https://example.org/news/38");
                            return Ok(json!({"open":0}));
                        }
                        "link" | "wait" => return Ok(json!({"open":0})),
                        "evidence" => return Ok(json!({"done":"Release Zebra"})),
                        "limit" => return Ok(json!({"wait":true})),
                        _ => return Ok(json!({"stop":"no result"})),
                    }
                }
                Ok(m.decisions.pop_front().expect("unexpected model retry"))
            })
        }
    }
}
mod platform {
    use super::*;
    pub async fn run(r: Value) -> Result<Value, String> {
        valid(42)?;
        MOCK.with_borrow_mut(|m| {
            assert_eq!(r["epoch"], 42);
            if r["op"]=="desktopIdle" {return Ok(json!({"idle":true}))}
            if r["op"]=="webOpen" {
                m.open_attempts += 1;
                if m.fault=="persistent-missing-doc" {
                    return Ok(json!({"transient":true,"reason":"focus_drift"}));
                }
            }
            if r["op"]=="webOpen" && m.fault=="settle" {
                m.fault="settled".into();
                return Ok(json!({"transient":true}))
            }
            if r["op"]=="newDraft" && m.fault=="draft-cold" {
                m.fault="draft".into();
                return Ok(json!({"pending":true}))
            }
            if m.fault.starts_with("draft") {
                match r["op"].as_str().unwrap() {
                    "launch"|"launched"|"newDraft"|"fillDraft"=>{
                        m.actions.push(r["op"].as_str().unwrap().into());
                        if r["op"]=="newDraft" && m.fault=="draft-open-panel" {
                            return Ok(json!({"via":"openPanel"}));
                        }
                        if r["op"]=="fillDraft" {
                            assert_eq!(r["text"],"Release Zebra\nhttps://example.org/news/37");
                            if m.fault=="draft-fail" {return Err("write uncertain".into())}
                        }
                        return Ok(json!({"front":true,"verified":true,"bundle":"com.apple.TextEdit"}))
                    }
                    _=>{}
                }
            }
            if r["op"]=="resumePage" && m.fault=="resume-pending" {
                m.fault="resume".into();
                return Ok(json!({"transient":true,"reason":"focus_drift"}))
            }
            if r["op"]=="resumePage" && m.fault=="resume-restart" {
                assert_eq!(r["processRestart"],true);
                return Ok(json!({"same":true}));
            }
            if r["op"]=="resumePage" && m.fault=="resume-pending-nav" {
                assert_eq!(r["expected"],"https://example.org/news/37");
                assert_eq!(r["pendingNavigation"],true);
                return Ok(json!({"same":true}));
            }
            if r["op"]=="resumePage" && m.fault=="resume-url-changed" {
                assert_eq!(r["expected"],"https://example.org/news/37");
                assert_eq!(r["pendingNavigation"],true);
                return Ok(json!({"same":false,"reason":"url_changed"}));
            }
            if r["op"]=="resumePage" {return Ok(json!({"same":m.fault=="resume"}))}
            if r["op"] == "webOpen" {
                if !m.requests.is_empty() {
                    assert_eq!(r["before"],m.requests.last().unwrap()["url"])
                }
                m.requests.push(r);
                return Ok(json!({"browser":"browser"}));
            }
            assert_eq!(r["op"], "webRead");
            m.reads += 1;
            if m.fault=="ax-gap" && m.reads==2 {
                return Ok(json!({"pending":true,"transient":true,"reason":"focus_drift"}));
            }
            if m.fault=="read-editing" && m.reads==2 {
                return Ok(json!({"url":"https://example.org/other","reason":"editing"}));
            }
            if m.fault=="read-url-changed" && m.reads==2 {
                return Ok(json!({"url":"https://example.org/other","reason":"url_changed"}));
            }
            if m.fault=="read-focus-drift" && m.reads==2 {
                return Ok(json!({"pending":true,"reason":"focus_drift"}));
            }
            if m.fault=="browser-unavail-once" && m.reads==3 {
                return Ok(json!({"pending":true,"transient":true,"reason":"browser_unavailable"}));
            }
            if m.fault=="browser-unavail-persist" && m.reads>=3 {
                return Ok(json!({"pending":true,"transient":true,"reason":"browser_unavailable"}));
            }
            if (m.fault == "late_switch" && m.reads==7) || (m.fault == "switch" && m.reads == 2) || (m.fault == "switch_retry" && m.reads == 3)
            {
                return Ok(json!({"pending":true}));
            }
            let url = m.requests.last().unwrap()["url"].clone();
            if m.fault=="detour" {
                let mut nodes=match url.as_str().unwrap() {
                    "https://example.org/news"=>vec![
                        json!({"text":"Zebra 38 stable Latest 2026-12-01 官方详情","url":"https://example.org/primary"}),
                        json!({"text":"Zebra 38 stable 2026-12-01 备用镜像","url":"https://example.org/mirror"})],
                    "https://example.org/primary"=>vec![json!({"text":"404 Not Found. This page has been removed."})],
                    "https://example.org/mirror"=>vec![json!({"text":"Zebra 38 stable 2026-12-01 发布详情"})],
                    _=>panic!("unobserved target")
                };
                nodes.resize(6,json!({"text":"Zebra release notes"}));
                return Ok(json!({"url":url,"title":"Zebra releases","nodes":nodes}));
            }
            if m.fault == "gateway" || m.fault=="mixed" {
                let mut nodes = if m.requests.len() == 1 {
                    let mut list=vec![json!({"text":"Zebra 37 stable 2026-11-01","url":"https://example.org/news/37"})];
                    if m.reads >= 3 {
                        list.insert(0,json!({"text":"Zebra 38 stable Latest 2026-12-01","url":"https://example.org/news/38"}));
                        list.insert(0,json!({"text":"Pinned Zebra 1 stable 2020-01-01","url":"https://example.org/news/1"}));
                    }
                    list
                } else {
                    vec![json!({"text":"Zebra 38 stable Latest 2026-12-01"})]
                };
                nodes.resize(6,json!({"text":"Zebra release notes"}));
                return Ok(json!({"url":url,"title":"Zebra releases","nodes":nodes}));
            }
            if m.fault == "redact-boundary" {
                let boundary_title = format!(
                    "{} sk-proj-BOUNDARYSECRET123456",
                    "标".repeat(154)
                );
                let boundary_bearer = format!(
                    "{} Bearer BOUNDARY_BEARER_998877",
                    "a".repeat(152)
                );
                let boundary_ghp = format!(
                    "{} ghp_BOUNDARYGITHUB1234567890",
                    "文".repeat(155)
                );
                let mut nodes = vec![
                    json!({"text":"Release Zebra","url":"https://example.org/news/37?q=sk-live-URLSECRET99887766","kind":"link"}),
                    json!({"text":boundary_bearer,"kind":"text"}),
                    json!({"text":boundary_ghp,"kind":"text"}),
                ];
                nodes.resize(12, json!({"text":"public item"}));
                return Ok(json!({"url":url,"title":boundary_title,"nodes":nodes}));
            }
            let mut nodes = vec![
                json!({"text":"Release Zebra","url":"https://example.org/news/37","kind": if m.fault=="heading-direct" && m.requests.len()==2 {"heading"} else {"link"}}),
                json!({"text":"Pinned","url":"https://example.org/news/1"}),
                json!({"text":"login","url":"https://example.org/login?token=private-token"}),
            ];
            nodes.resize(22, json!({"text":"other"}));
            if m.fault == "insert" && m.reads >= 3 && m.requests.len() == 1 {
                nodes.insert(
                    0,
                    json!({"text":"New edition","url":"https://example.org/news/38"}),
                );
            }
            if m.fault == "pause-after-open" && m.requests.len() == 2 {
                m.stop = true;
                return Err("cancelled".into());
            }
            if m.fault == "persistent-spinner" && m.requests.len() == 1 {
                let mut sp = vec![
                    json!({"text":"Release Zebra","url":"https://example.org/news/37"}),
                    json!({"text":"Older A","url":"https://example.org/news/36"}),
                    json!({"text":"Older B","url":"https://example.org/news/35"}),
                ];
                sp.resize(12, json!({"text":"item"}));
                return Ok(json!({"url":url,"title":"Public news","nodes":sp,"loading":true}));
            }
            if (m.fault == "delayed" && m.reads <= 6) || m.fault == "loading" {
                nodes.fill(json!({"text":"header"}));
                return Ok(json!({"url":url,"title":"Public news","nodes":nodes,"loading":true}));
            }
            if (m.fault == "link" && m.reads == 3) || (m.fault == "evidence" && m.reads == 6) {
                nodes.clear();
            }
            Ok(json!({"url":url,"title":"Public news","nodes":nodes}))
        })
    }
}
#[tokio::test]
#[ignore = "Run in isolation because the production process owns one checkpoint"]
async fn resume_bound_detail_without_replaying_plan() {
    MOCK.set(Mock {
        decisions:VecDeque::from([
            json!({"url":"https://example.org/news","goal":"latest release","detail":true}),
            json!({"open":0}),json!({"stop":"interrupted"})
        ]),
        ..Default::default()
    });
    assert!(web::browse(42,"checkpoint").await.is_err());
    MOCK.set(Mock{
        fault:"resume-pending".into(),
        decisions:VecDeque::from([json!({"done":"Release Zebra"})]),
        ..Default::default()
    });
    assert!(web::execute(42,"checkpoint",live::Models::parse(&Value::Null).unwrap(),false,false,true).await.is_ok());
    MOCK.with_borrow(|m|{
        assert_eq!(m.requests.len(),1);
        assert_eq!(m.requests[0]["url"],"https://example.org/news/37");
        assert_eq!(m.requests[0]["resume"],true);
    });
}

#[tokio::test]
async fn missing_ax_snapshot_does_not_reopen_tab(){
    let (result,n)=case("ax-gap",json!({"open":0})).await;
    assert!(result.is_ok(),"{result:?}");
    assert_eq!(n,2);
}

#[tokio::test]
async fn focus_settles_before_dispatch(){
    let (result,n)=case("settle",json!({"open":0})).await;
    assert!(result.is_ok());
    assert_eq!(n,2);
    MOCK.with_borrow(|m|assert_eq!(m.fault,"settled"));
}

#[tokio::test]
async fn rescan_with_missing_doc_never_opens_duplicate_tab() {
    let (result, n) = case("persistent-missing-doc", json!({"open":0})).await;
    let err = result.unwrap_err();
    assert!(err.contains("焦点漂移"), "{err}");
    assert_eq!(n, 0, "must never open a tab when doc stays missing across rescans");
    MOCK.with_borrow(|m| assert_eq!(m.open_attempts, 4));
}

#[tokio::test]
async fn direct_heading_arrival_reduces_model_calls_while_preserving_verification() {
    // Baseline without heading match: PLAN + STEP(list) + STEP(detail) + VERIFY = 4 model calls, 2 navigations.
    let (base_res, base_navs) = case("", json!({"open":0})).await;
    assert!(base_res.is_ok(), "{base_res:?}");
    let base_calls = MOCK.with_borrow(|m| m.model_calls);
    assert_eq!(base_navs, 2);
    assert_eq!(base_calls, 4);

    // Optimized with detail heading match: PLAN + STEP(list) + VERIFY = 3 model calls, 2 navigations.
    let (opt_res, opt_navs) = case("heading-direct", json!({"open":0})).await;
    assert!(opt_res.is_ok(), "{opt_res:?}");
    let opt_calls = MOCK.with_borrow(|m| m.model_calls);
    assert_eq!(opt_navs, 2);
    assert_eq!(opt_calls, 3);
}

#[tokio::test]
async fn slow_cross_window_list_with_persistent_spinner_completes_within_bound() {
    let (res, navs) = case("persistent-spinner", json!({"open":0})).await;
    assert!(res.is_ok(), "{res:?}");
    assert_eq!(navs, 2);
}

#[tokio::test]
#[ignore = "Run in isolation because checkpoint tests share process checkpoint store"]
async fn pause_during_post_navigation_settle_resumes_at_destination_without_replay() {
    web::reset_store_fence_for_test();
    MOCK.set(Mock {
        fault: "pause-after-open".into(),
        decisions: VecDeque::from([
            json!({"url":"https://example.org/news","goal":"latest release","detail":true}),
            json!({"open":0}),
        ]),
        ..Default::default()
    });
    // Task pauses immediately after webOpen dispatches /news/37, before its first webRead completes.
    assert!(web::browse(42, "post-nav-pause").await.is_err());

    // 1. If the browser actually navigated elsewhere during pause, resume MUST stop (url_changed).
    MOCK.set(Mock {
        fault: "resume-url-changed".into(),
        decisions: VecDeque::from([json!({"done":"Release Zebra"})]),
        ..Default::default()
    });
    let err = web::execute(
        42,
        "post-nav-pause",
        live::Models::parse(&Value::Null).unwrap(),
        false,
        false,
        true,
    )
    .await
    .unwrap_err();
    assert!(err.contains("网址已改变"), "{err}");

    // 2. Re-run pause after webOpen, then resume when browser is genuinely on /news/37.
    web::reset_store_fence_for_test();
    MOCK.set(Mock {
        fault: "pause-after-open".into(),
        decisions: VecDeque::from([
            json!({"url":"https://example.org/news","goal":"latest release","detail":true}),
            json!({"open":0}),
        ]),
        ..Default::default()
    });
    assert!(web::browse(42, "post-nav-pause").await.is_err());
    MOCK.set(Mock {
        fault: "resume-pending-nav".into(),
        decisions: VecDeque::from([json!({"done":"Release Zebra"})]),
        ..Default::default()
    });
    let res = web::execute(
        42,
        "post-nav-pause",
        live::Models::parse(&Value::Null).unwrap(),
        false,
        false,
        true,
    )
    .await;
    assert!(res.is_ok(), "{res:?}");
    MOCK.with_borrow(|m| {
        assert_eq!(m.requests.len(), 1);
        assert_eq!(m.requests[0]["url"], "https://example.org/news/37");
        assert_eq!(m.requests[0]["resume"], true);
        assert_eq!(m.requests[0]["pendingNavigation"], true);
    });
}

#[test]
fn reject_invalid_models() {
    for id in ["","bad model","sk-secret","m\n"] {
        assert!(live::Models::parse(&json!({"primary":id,"fallback":"b","verifier":"c"})).is_err());
    }
}

#[tokio::test]
async fn verified_transfer_is_one_shot() {
    for fault in ["draft","draft-cold","draft-open-panel","draft-fail","fiction"] {
        MOCK.set(Mock {
            fault:fault.into(),
            decisions: VecDeque::from([
                json!({"url":"https://example.org/news","goal":"latest release","detail":true}),
                json!({"open":0}),json!({"done":"Release Zebra"}),json!({"stop":"unverified"})
            ]),
            ..Default::default()
        });
        let models=live::Models::parse(&json!({"primary":"planner","fallback":"reserve","verifier":"audit"})).unwrap();
        let result=web::execute(42,"draft test",models,true,true,false).await;
        assert_eq!(result.is_ok(),matches!(fault,"draft"|"draft-cold"|"draft-open-panel"),"{result:?}");
        if fault=="draft-open-panel" {
            assert!(result.as_ref().unwrap().contains("打开面板"),"{result:?}");
        }
        MOCK.with_borrow(|m| {
            if fault=="fiction" {assert!(m.actions.is_empty())}
            else {assert_eq!(m.actions,["launch","launched","newDraft","fillDraft"])}
        });
    }
}

#[tokio::test]
async fn distinguishes_focus_drift_real_input_and_url_change() {
    for (fault, expected) in [
        ("read-editing", "真实输入"),
        ("read-url-changed", "网址已改变"),
        ("read-focus-drift", "焦点"),
    ] {
        let (r, n) = case(fault, json!({"open":0})).await;
        let err = r.unwrap_err();
        assert!(err.contains(expected), "{fault}: got {err}");
        assert_eq!(n, 1);
    }
}

#[tokio::test]
#[ignore = "Run in isolation because process-restart checkpoint uses an env-configured file"]
async fn process_restart_resumes_from_disk_without_revisiting_entry() {
    let path = std::env::temp_dir().join(format!("kitedive-cp-restart-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&path);
    std::env::set_var("KITEDIVE_CHECKPOINT_PATH", &path);
    MOCK.set(Mock {
        decisions: VecDeque::from([
            json!({"url":"https://example.org/news","goal":"latest release","detail":true}),
            json!({"open":0}),
            json!({"stop":"interrupted"}),
        ]),
        ..Default::default()
    });
    assert!(web::browse(42, "disk-checkpoint").await.is_err());
    assert!(web::has_disk_checkpoint("disk-checkpoint"));
    // Simulate process restart by wiping the in-memory checkpoint.
    web::clear_memory_checkpoint_for_test();
    MOCK.set(Mock {
        fault: "resume-restart".into(),
        decisions: VecDeque::from([json!({"done":"Release Zebra"})]),
        ..Default::default()
    });
    let res = web::execute(
        42,
        "disk-checkpoint",
        live::Models::parse(&Value::Null).unwrap(),
        false,
        false,
        true,
    )
    .await;
    assert!(res.is_ok(), "{res:?}");
    assert!(!web::has_disk_checkpoint("disk-checkpoint"));
    MOCK.with_borrow(|m| {
        assert_eq!(m.requests.len(), 1);
        assert_eq!(m.requests[0]["url"], "https://example.org/news/37");
        assert_eq!(m.requests[0]["resume"], true);
        assert_eq!(m.requests[0]["processRestart"], true);
    });
    let _ = std::fs::remove_file(&path);
    std::env::remove_var("KITEDIVE_CHECKPOINT_PATH");
}

#[tokio::test]
#[ignore = "Run in isolation because process-restart checkpoint uses an env-configured file"]
async fn completed_write_guard_blocks_replay_after_restart() {
    let path = std::env::temp_dir().join(format!("kitedive-cp-write-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&path);
    std::env::set_var("KITEDIVE_CHECKPOINT_PATH", &path);
    MOCK.set(Mock {
        fault: "draft-fail".into(),
        decisions: VecDeque::from([
            json!({"url":"https://example.org/news","goal":"latest release","detail":true}),
            json!({"open":0}),
            json!({"done":"Release Zebra"}),
        ]),
        ..Default::default()
    });
    let models = live::Models::parse(&json!({"primary":"planner","fallback":"reserve","verifier":"audit"})).unwrap();
    assert!(web::execute(42, "disk-write-guard", models.clone(), true, true, false).await.is_err());
    // Simulate process restart after uncertain write failure.
    web::clear_memory_checkpoint_for_test();
    assert!(!web::has_disk_checkpoint("disk-write-guard"));
    MOCK.set(Mock::default());
    let err = web::execute(42, "disk-write-guard", models.clone(), true, true, true)
        .await
        .unwrap_err();
    assert!(err.contains("禁止恢复"), "unexpected error: {err}");
    MOCK.with_borrow(|m| {
        assert!(m.actions.is_empty());
        assert!(m.requests.is_empty());
    });

    // Also verify a SUCCESSFUL write keeps the anti-replay guard on disk so secondary recovery is blocked.
    web::reset_store_fence_for_test();
    let _ = std::fs::remove_file(&path);
    MOCK.set(Mock {
        fault: "draft".into(),
        decisions: VecDeque::from([
            json!({"url":"https://example.org/news","goal":"latest release","detail":true}),
            json!({"open":0}),
            json!({"done":"Release Zebra"}),
        ]),
        ..Default::default()
    });
    assert!(web::execute(42, "disk-write-ok", models.clone(), true, true, false).await.is_ok());
    web::clear_memory_checkpoint_for_test();
    assert!(web::peek_disk_checkpoint().is_none());
    MOCK.set(Mock::default());
    let err = web::execute(42, "disk-write-ok", models, true, true, true)
        .await
        .unwrap_err();
    assert!(err.contains("禁止恢复"), "unexpected error after successful write: {err}");
    MOCK.with_borrow(|m| {
        assert!(m.actions.is_empty());
        assert!(m.requests.is_empty());
    });
    let _ = std::fs::remove_file(&path);
    std::env::remove_var("KITEDIVE_CHECKPOINT_PATH");
}

#[tokio::test]
#[ignore = "Run in isolation because process-restart checkpoint uses an env-configured file"]
async fn side_effect_guard_failure_blocks_draft_dispatch() {
    // Point checkpoint path to a directory itself so atomic rename/write fails deterministically.
    let dir = std::env::temp_dir().join(format!("kitedive-cp-unwritable-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    std::env::set_var("KITEDIVE_CHECKPOINT_PATH", &dir);
    MOCK.set(Mock {
        fault: "draft".into(),
        decisions: VecDeque::from([
            json!({"url":"https://example.org/news","goal":"latest release","detail":true}),
            json!({"open":0}),
            json!({"done":"Release Zebra"}),
        ]),
        ..Default::default()
    });
    let models = live::Models::parse(&json!({"primary":"planner","fallback":"reserve","verifier":"audit"})).unwrap();
    let err = web::execute(42, "guard-fail-test", models, true, true, false)
        .await
        .unwrap_err();
    assert!(err.contains("防重标记"), "unexpected error: {err}");
    // Must NEVER dispatch launch / newDraft / fillDraft when guard persistence fails.
    MOCK.with_borrow(|m| {
        assert!(m.actions.is_empty(), "side effects dispatched despite guard failure: {:?}", m.actions);
    });
    let _ = std::fs::remove_dir_all(&dir);
    std::env::remove_var("KITEDIVE_CHECKPOINT_PATH");
}

#[tokio::test]
#[ignore = "Run in isolation because process-restart checkpoint uses an env-configured file"]
async fn invalid_checkpoints_refuse_resume_instead_of_replaying_from_scratch() {
    let path = std::env::temp_dir().join(format!("kitedive-cp-invalid-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&path);
    std::env::set_var("KITEDIVE_CHECKPOINT_PATH", &path);
    let models = live::Models::parse(&Value::Null).unwrap();
    web::clear_memory_checkpoint_for_test();

    // Missing checkpoint -> refuse, zero requests.
    MOCK.set(Mock::default());
    let err = web::execute(42, "missing-cp", models.clone(), false, false, true)
        .await
        .unwrap_err();
    assert!(err.contains("未找到"), "{err}");
    MOCK.with_borrow(|m| assert!(m.requests.is_empty()));

    // Corrupted checkpoint -> refuse, zero requests.
    std::fs::write(&path, b"corrupted-json").unwrap();
    MOCK.set(Mock::default());
    let err = web::execute(42, "missing-cp", models.clone(), false, false, true)
        .await
        .unwrap_err();
    assert!(err.contains("已损坏"), "{err}");
    MOCK.with_borrow(|m| assert!(m.requests.is_empty()));

    // Valid read-only checkpoint -> attempting to resume with draft=true must refuse escalation.
    MOCK.set(Mock {
        decisions: VecDeque::from([
            json!({"url":"https://example.org/news","goal":"latest release","detail":true}),
            json!({"open":0}),
            json!({"stop":"interrupted"}),
        ]),
        ..Default::default()
    });
    assert!(web::browse(42, "ro-cp").await.is_err());
    web::clear_memory_checkpoint_for_test();
    MOCK.set(Mock::default());
    let err = web::execute(42, "ro-cp", models.clone(), false, true, true)
        .await
        .unwrap_err();
    assert!(err.contains("禁止将只读任务升级为写入"), "{err}");
    MOCK.with_borrow(|m| assert!(m.requests.is_empty()));

    // Normal new task (continuing = false) must NOT implicitly resume the valid disk checkpoint.
    MOCK.set(Mock {
        decisions: VecDeque::from([
            json!({"url":"https://example.org/news","goal":"latest release","detail":true}),
            json!({"open":0}),
            json!({"done":"Release Zebra"}),
        ]),
        ..Default::default()
    });
    assert!(web::execute(42, "ro-cp", models, false, false, false).await.is_ok());
    MOCK.with_borrow(|m| {
        assert_eq!(m.requests.len(), 2);
        assert_eq!(m.requests[0]["url"], "https://example.org/news");
        assert_eq!(m.requests[0]["resume"], false);
    });

    let _ = std::fs::remove_file(&path);
    std::env::remove_var("KITEDIVE_CHECKPOINT_PATH");
}

async fn case(fault: &str, first: Value) -> (Result<String, String>, usize) {
    MOCK.set(Mock {
        fault: fault.into(),
        decisions: VecDeque::from([
            json!({"url":"https://example.org/news","goal":"latest release","detail":true}),
            first,
            json!({"done":"Release Zebra"}),
        ]),
        ..Default::default()
    });
    let result = web::browse(42, "open browser and find latest release").await;
    (result, MOCK.with_borrow(|m| m.requests.len()))
}
#[tokio::test]
#[ignore = "Configured gateway, synthetic public feed and independent verification model"]
async fn live_mixed_models() {
    MOCK.set(Mock {
        fault:"mixed".into(),
        decisions:VecDeque::from([json!({"url":"https://example.org/news","detail":true,
            "goal":"打开最新正式发布详情，排除置顶旧版"})]),
        ..Default::default()
    });
    let models=live::Models::parse(&json!({
        "primary":live::MAIN,"fallback":live::MAIN,"verifier":live::BACKUP
    })).unwrap();
    let result=web::execute(42,"查看最新正式发布详情，排除置顶旧版",models,false,false,false).await;
    assert!(result.is_ok(),"{result:?}");
    MOCK.with_borrow(|m|assert_eq!(m.requests.last().unwrap()["url"],"https://example.org/news/38"));
}

#[tokio::test]
#[ignore = "Configured gateway, synthetic 404 and mirror"]
async fn live_detour() {
    MOCK.set(Mock {
        fault: "detour".into(),
        decisions: VecDeque::from([json!({"url":"https://example.org/news","detail":true,
            "goal":"先打开最新正式版的官方详情，页面失效时改用同版备用镜像，核对版本和发布日期"})]),
        ..Default::default()
    });
    let result = web::browse(42, "check release").await;
    assert!(result.is_ok(), "{result:?}");
    MOCK.with_borrow(|m| {
        assert_eq!(
            m.requests
                .iter()
                .map(|r| r["url"].as_str().unwrap())
                .collect::<Vec<_>>(),
            [
                "https://example.org/news",
                "https://example.org/primary",
                "https://example.org/news",
                "https://example.org/mirror"
            ]
        )
    });
}
#[tokio::test]
#[ignore = "Configured gateway, synthetic pages only"]
async fn live_replan_after_insertion() {
    let (result, count) = case("gateway", json!(null)).await;
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(count, 2);
    MOCK.with_borrow(|m| {
        assert_eq!(m.requests[1]["url"], "https://example.org/news/38");
        assert_eq!(m.reads, 10);
    });
}
#[tokio::test]
async fn backtrack_with_evidence_and_choose_another_path() {
    MOCK.set(Mock {
        fault: "route".into(),
        decisions: VecDeque::from([
            json!({"url":"https://example.org/news","goal":"release","detail":true}),
            json!({"follow":{"index":0,"quote":"Release Zebra"}}),
            json!({"reroute":"obsolete"}),
            json!({"open":1}),
            json!({"done":"Release Zebra"}),
        ]),
        ..Default::default()
    });
    assert!(web::browse(42, "find release").await.is_ok());
    MOCK.with_borrow(|m| {
        assert_eq!(
            m.requests
                .iter()
                .map(|r| r["url"].as_str().unwrap())
                .collect::<Vec<_>>(),
            [
                "https://example.org/news",
                "https://example.org/news/37",
                "https://example.org/news",
                "https://example.org/news/1"
            ]
        )
    });
}
#[tokio::test]
async fn alternative_entry_after_dead_end() {
    MOCK.set(Mock{
        fault:"route".into(),
        decisions:VecDeque::from([
            json!({"url":"https://example.org/old","fallback":"https://example.org/news","goal":"release","detail":false}),
            json!({"reroute":"missing"}),
            json!({"done":"Release Zebra"}),
        ]),
        ..Default::default()
    });
    assert!(web::browse(42, "find release").await.is_ok());
    MOCK.with_borrow(|m| assert_eq!(m.requests[1]["url"], "https://example.org/news"));
}
#[tokio::test]
async fn verification_cannot_overrule_missing_or_changed_evidence() {
    for fault in ["reject", "fiction", "late_switch"] {
        let (result, n) = case(fault, json!({"open":0})).await;
        assert!(result.is_err(), "{fault}");
        assert_eq!(n, 2);
    }
}
#[tokio::test]
async fn new_result_before_choice_prevents_stale_navigation() {
    let (r, n) = case("insert", json!({"open":0})).await;
    assert!(r.is_ok());
    assert_eq!(n, 2);
    MOCK.with_borrow(|m| assert_eq!(m.requests[1]["url"], "https://example.org/news/38"));
}
#[tokio::test]
async fn loading_header_never_reaches_model() {
    let (r, n) = case("loading", json!({"open":0})).await;
    assert!(r.is_err());
    assert_eq!(n, 1);
    assert_eq!(MOCK.with_borrow(|m| m.decisions.len()), 2);
}
#[tokio::test]
async fn waits_for_dynamic_content() {
    let (r, n) = case("delayed", json!({"open":0})).await;
    assert!(r.is_ok(), "{r:?}");
    assert_eq!(n, 2);
}
#[tokio::test]
async fn opens_only_fresh_evidence() {
    let (r, n) = case("", json!({"open":0})).await;
    assert!(r.is_ok(), "{r:?}");
    assert_eq!(n, 2);
}
#[tokio::test]
async fn rejects_unobserved_or_premature_completion() {
    for action in [
        json!({"open":100}),
        json!({"done":"Release Zebra"}),
        json!({"open":2}),
        json!({"url":"https://example.org/write"}),
    ] {
        let (r, n) = case("", action).await;
        assert!(r.is_err());
        assert_eq!(n, 1);
    }
}
#[tokio::test]
async fn no_dispatch_after_takeover_or_switch() {
    for fault in ["takeover", "switch"] {
        let (r, n) = case(fault, json!({"open":0})).await;
        assert!(r.is_err());
        assert_eq!(n, 1);
    }
}
#[tokio::test]
async fn transient_changes_do_not_replay_navigation() {
    for fault in ["link", "evidence", "wait"] {
        let first = if fault == "wait" {
            json!({"wait":true})
        } else {
            json!({"open":0})
        };
        let (r, n) = case(fault, first).await;
        assert!(r.is_ok(), "{fault}: {r:?}");
        assert_eq!(n, 2);
    }
}
#[tokio::test]
async fn wait_is_bounded_and_switch_is_terminal() {
    for (fault, expected, reads) in [("limit", "上限", 6), ("switch_retry", "切换", 3)] {
        let (r, n) = case(fault, json!({"wait":true})).await;
        assert!(r.unwrap_err().contains(expected));
        assert_eq!(n, 1);
        assert_eq!(MOCK.with_borrow(|m| m.reads), reads);
    }
}
#[tokio::test]
async fn transient_browser_unavailable_retries_and_persistent_stops_cleanly() {
    let (ok, navs) = case("browser-unavail-once", json!({"open":0})).await;
    assert!(ok.unwrap().contains("Release Zebra"));
    assert_eq!(navs, 2);

    let (err, navs2) = case("browser-unavail-persist", json!({"open":0})).await;
    assert!(err.unwrap_err().contains("暂不可用"));
    assert_eq!(navs2, 1);
    assert_eq!(MOCK.with_borrow(|m| m.reads), 6);
}

#[tokio::test]
async fn boundary_crossing_web_secrets_are_redacted_before_truncation_in_gateway_payloads() {
    let (res, navs) = case("redact-boundary", json!({"open":0})).await;
    assert!(res.is_ok(), "{res:?}");
    assert_eq!(navs, 2);
    MOCK.with_borrow(|m| {
        assert!(m.payloads.len() >= 3, "expected PLAN, STEP, VERIFY payloads");
        for (idx, payload) in m.payloads.iter().enumerate() {
            let s = payload.to_string();
            for forbidden in [
                "sk-proj",
                "BOUNDARYSECRET",
                "BOUNDARY_BEARER",
                "ghp_",
                "BOUNDARYGITHUB",
                "sk-live",
                "URLSECRET",
            ] {
                assert!(
                    !s.contains(forbidden),
                    "payload #{idx} leaked {forbidden:?}: {s}"
                );
            }
        }
    });
}
