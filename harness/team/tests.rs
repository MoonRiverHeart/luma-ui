use super::*;
use std::{collections::HashMap, sync::mpsc};

const PLAN: &str = r#"{"goal":"设计导入功能","tasks":[
    {"owner":"Gemini","role":"设计","assignment":"定义字段","acceptance":"字段完整","after":null},
    {"owner":"DeepSeek","role":"测试","assignment":"编写用例","acceptance":"覆盖异常","after":"Gemini"}
]}"#;
const PASS: &str = r#"{"approved":true,"feedback":"用例符合要求"}"#;
const REJECT: &str = r#"{"approved":false,"feedback":"字段需增加唯一约束"}"#;
const DEFAULT_TEAM: [(&str, &str); 3] = [("OpenAI", ""), ("Gemini", ""), ("DeepSeek", "")];

fn phase(system: &str) -> &str {
    system
        .strip_prefix('【')
        .unwrap()
        .split_once('】')
        .unwrap()
        .0
}

#[test]
fn passes_work_between_agents_and_only_revises_rejected_output() {
    let (tx, rx) = mpsc::channel();
    let answer = coordinate(
        &DEFAULT_TEAM,
        "需要用户批量导入",
        &AtomicBool::new(false),
        &mut |_, _| {},
        move |owner, system, input| {
            let stage = phase(system);
            tx.send(((owner, stage), input)).unwrap();
            let reply = match (owner, stage) {
                ("OpenAI", "规划") => PLAN,
                ("Gemini", "执行") => "字段草案甲",
                ("DeepSeek", "执行") => "测试用例乙",
                ("Gemini", "互审") => PASS,
                ("DeepSeek", "互审") => REJECT,
                ("Gemini", "修订") => "字段终稿丙",
                ("OpenAI", "交付") => "完整导入方案",
                _ => return Err(format!("意外调用 {owner} {stage}")),
            };
            Ok(reply.into())
        },
        None,
    );
    assert_eq!(answer.unwrap(), "完整导入方案");
    let calls: Vec<_> = rx.try_iter().collect();
    assert_eq!(calls.len(), 7);
    let inputs: HashMap<_, _> = calls.into_iter().collect();
    assert!(inputs[&("OpenAI", "规划")].contains("需要用户批量导入"));
    assert!(inputs[&("Gemini", "执行")].contains("定义字段"));
    assert!(inputs[&("DeepSeek", "执行")].contains("字段草案甲"));
    assert!(inputs[&("Gemini", "互审")].contains("测试用例乙"));
    assert!(inputs[&("DeepSeek", "互审")].contains("字段草案甲"));
    let revision = &inputs[&("Gemini", "修订")];
    assert!(revision.contains("字段草案甲") && revision.contains("字段需增加唯一约束"));
    let delivery = &inputs[&("OpenAI", "交付")];
    assert!(delivery.contains("测试用例乙") && delivery.contains("字段终稿丙"));
}

#[test]
fn chosen_lead_reviews_the_only_member_and_delivers() {
    let (tx, rx) = mpsc::channel();
    let answer = coordinate(
        &[("DeepSeek", ""), ("OpenAI", "")],
        "列出验收标准",
        &AtomicBool::new(false),
        &mut |_, _| {},
        move |name, system, input| {
            let stage = phase(system);
            tx.send((name, stage)).unwrap();
            let reply = match stage {
                "规划" => {
                    r#"{"goal":"项目验收","tasks":[{"owner":"OpenAI","role":"测试",
                    "assignment":"写标准","acceptance":"可度量","after":null}]}"#
                }
                "执行" => "延迟低于五秒",
                "互审" if input.contains("延迟低于五秒") => PASS,
                "交付" if input.contains("延迟低于五秒") => "通过验收",
                _ => return Err("未收到预期产物".into()),
            };
            Ok(reply.into())
        },
        None,
    );
    assert_eq!(answer.unwrap(), "通过验收");
    assert_eq!(
        rx.try_iter().collect::<Vec<_>>(),
        [
            ("DeepSeek", "规划"),
            ("OpenAI", "执行"),
            ("DeepSeek", "互审"),
            ("DeepSeek", "交付"),
        ]
    );
}

#[test]
fn members_wait_for_approval_and_never_start_after_cancel_or_disconnect() {
    let deadline = Duration::from_secs(3);
    for action in ["确认", "取消", "断开"] {
        let (approve, approval) = mpsc::channel();
        let (tx, events) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let worker = thread::spawn(move || {
            let status = tx.clone();
            let mut assigned = 0;
            coordinate(
                &DEFAULT_TEAM,
                "导入用户",
                &flag,
                &mut |title, _| match title {
                    "等待确认" => {
                        assert_eq!(assigned, 2);
                        status.send("等待确认").unwrap();
                    }
                    "分工已确认" => status.send("分工已确认").unwrap(),
                    s if s.ends_with(" · 分派") => assigned += 1,
                    _ => {}
                },
                move |_, system, _| {
                    let stage = phase(system);
                    tx.send(stage).unwrap();
                    Ok(match stage {
                        "规划" => PLAN,
                        "执行" => "草稿",
                        "互审" => PASS,
                        "交付" => "完成",
                        _ => unreachable!(),
                    }
                    .into())
                },
                Some(&approval),
            )
        });
        assert_eq!(events.recv_timeout(deadline), Ok("规划"));
        assert_eq!(events.recv_timeout(deadline), Ok("等待确认"));
        assert_eq!(
            events.recv_timeout(Duration::from_millis(65)),
            Err(mpsc::RecvTimeoutError::Timeout)
        );
        if action == "确认" {
            approve.send(()).unwrap();
            assert_eq!(events.recv_timeout(deadline), Ok("分工已确认"));
            assert_eq!(events.recv_timeout(deadline), Ok("执行"));
            assert_eq!(worker.join().unwrap().unwrap(), "完成");
        } else {
            if action == "取消" {
                stop.store(true, Ordering::Relaxed);
            } else {
                drop(approve);
            }
            assert_eq!(
                events.recv_timeout(deadline),
                Err(mpsc::RecvTimeoutError::Disconnected)
            );
            assert_eq!(worker.join().unwrap().unwrap_err(), "任务已停止");
        }
    }
}

#[test]
fn bad_or_circular_assignments_cannot_dispatch_to_an_unselected_model() {
    let mut plan = parse::<Plan>(PLAN).unwrap();
    assert!(plan.valid(&["DeepSeek", "Gemini"]));
    plan.tasks[0].after = Some("DeepSeek".to_string());
    assert!(!plan.valid(&["DeepSeek", "Gemini"]));
    plan.tasks[0].after = None;
    plan.tasks[1].owner = "Extra".to_string();
    assert!(!plan.valid(&["DeepSeek", "Gemini"]));
}

#[test]
fn cancellation_during_review_blocks_revision_and_delivery() {
    let stop = AtomicBool::new(false);
    let (tx, rx) = mpsc::channel();
    let answer = coordinate(
        &DEFAULT_TEAM,
        "请求",
        &stop,
        &mut |title, _| {
            if title.ends_with("退回") {
                stop.store(true, Ordering::Relaxed);
            }
        },
        move |_, system, _| {
            tx.send(phase(system)).unwrap();
            Ok(match phase(system) {
                "规划" => PLAN,
                "执行" => "草稿",
                "互审" => REJECT,
                _ => "不应调用",
            }
            .to_string())
        },
        None,
    );
    assert_eq!(answer.unwrap_err(), "任务已停止");
    assert_eq!(
        rx.try_iter().collect::<Vec<_>>(),
        ["规划", "执行", "执行", "互审", "互审"]
    );
}

#[test]
fn failed_prerequisite_prevents_the_dependent_job() {
    let (tx, rx) = mpsc::channel();
    let answer = coordinate(
        &DEFAULT_TEAM,
        "请求",
        &AtomicBool::new(false),
        &mut |_, _| {},
        move |actor, system, _| {
            tx.send(actor).unwrap();
            if phase(system) == "规划" {
                Ok(PLAN.into())
            } else {
                Err("服务不可用".into())
            }
        },
        None,
    );
    assert!(answer.is_err());
    assert_eq!(rx.try_iter().collect::<Vec<_>>(), ["OpenAI", "Gemini"]);
}

#[test]
fn explicit_roles_survive_conflicts_and_fallback_without_extra_members() {
    let conflict = r#"{"goal":"发布","tasks":[{"owner":"Gemini","role":"销售","assignment":"列举风险","acceptance":"可验证"}]}"#;
    // PLAN includes an unselected owner and must trigger the built-in fallback.
    for proposal in [conflict, PLAN] {
        let mut steps = Vec::new();
        let outcome = coordinate(
            &[("OpenAI", "负责人"), ("Gemini", "质检员")],
            "制定发布计划",
            &AtomicBool::new(false),
            &mut |title, detail| steps.push((title.to_owned(), detail.to_owned())),
            move |actor, system, input| {
                assert!(!input.contains("DeepSeek"));
                let data: Value = serde_json::from_str(&input).unwrap();
                if phase(system) == "规划" {
                    assert_eq!(data["members"], json!(["Gemini"]));
                    assert_eq!(data["roles"], json!({"OpenAI":"负责人","Gemini":"质检员"}));
                    return Ok(proposal.into());
                }
                assert_eq!(data["plan"]["tasks"][0]["role"], "质检员");
                Ok(match (actor, phase(system)) {
                    ("Gemini", "执行") => "风险清单",
                    ("OpenAI", "互审") => PASS,
                    ("OpenAI", "交付") => "完成",
                    _ => panic!("意外调用 {actor}"),
                }
                .into())
            },
            None,
        );
        assert_eq!(outcome.unwrap(), "完成");
        assert_eq!(member_status(&steps, "OpenAI", true).0, "负责人");
        assert_eq!(member_status(&steps, "Gemini", false).0, "质检员");
        assert_eq!(
            steps.iter().any(|s| s.0 == "计划解析失败"),
            proposal == PLAN
        );
    }
}
