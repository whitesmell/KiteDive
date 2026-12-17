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
    requests: Vec<Value>,
    decisions: VecDeque<Value>,
    stop: bool,
    fault: String,
    reads: usize,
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
fn update(_: u64, _: &str, _: &str) {}
async fn gateway() -> Result<model::Gateway, String> {
    unreachable!()
}
mod model {
    use super::*;
    pub struct Gateway;
    impl Gateway {
        pub fn public_web() -> Result<Self, String> {
            Ok(Self)
        }
        pub async fn web_json(&self, system: &str, body: &Value) -> Result<Value, String> {
            assert!(!body.to_string().contains("private-token"));
            if MOCK.with_borrow(|m| matches!(m.fault.as_str(), "gateway" | "detour"))
                && body.get("nodes").is_some()
            {
                let reply = live::Gateway::public_web()?.web_json(system, body).await?;
                println!("recovery={} decision={reply}", body["recovery"]);
                return Ok(reply);
            }
            MOCK.with_borrow_mut(|m| {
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
            if r["op"] == "webOpen" {
                if !m.requests.is_empty() {
                    assert_eq!(r["before"],m.requests.last().unwrap()["url"])
                }
                m.requests.push(r);
                return Ok(json!({"browser":"browser"}));
            }
            assert_eq!(r["op"], "webRead");
            m.reads += 1;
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
            if m.fault == "gateway" {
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
            let mut nodes = vec![
                json!({"text":"Release Zebra","url":"https://example.org/news/37"}),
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
