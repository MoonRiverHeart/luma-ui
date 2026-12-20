use super::session::{Identities, Identity};
use serde_json::{Value, json};
use std::{
    env,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, RecvTimeoutError},
    },
    thread,
    time::Duration,
};
use ureq::{Agent, http::Uri};

pub(super) const NAMES: [&str; 3] = ["OpenAI", "Gemini", "DeepSeek"];

#[derive(Clone)]
pub(super) struct Provider {
    pub name: &'static str,
    pub model: String,
    pub key_var: &'static str,
    pub configured: bool,
    base: String,
    key: String,
    identity: Identity,
}

pub(super) fn providers() -> [Provider; 3] {
    let read = |var: &str, default: &str| {
        env::var(var)
            .ok()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| default.to_owned())
    };
    std::array::from_fn(|i| {
        let prefix = NAMES[i].to_ascii_uppercase();
        let key_var = ["OPENAI_API_KEY", "GEMINI_API_KEY", "DEEPSEEK_API_KEY"][i];
        let key = read(key_var, "");
        let base = [
            "https://api.openai.com/v1",
            "https://generativelanguage.googleapis.com/v1beta/openai",
            "https://api.deepseek.com",
        ][i];
        let model = ["gpt-6.2-sol", "gemini-4-hydrogen", "deepseek-flash"][i];
        Provider {
            name: NAMES[i],
            model: read(&format!("{prefix}_MODEL"), model),
            key_var,
            configured: !key.is_empty(),
            base: read(&format!("{prefix}_BASE_URL"), base),
            key,
            identity: Identity::default(),
        }
    })
}

impl Provider {
    pub(super) fn role(&self) -> &str {
        self.identity.role.trim()
    }

    // Keep the stage marker and protocol first. Only this model's request
    // receives its working instructions, never the shared team board.
    fn system_prompt(&self, system: &str) -> String {
        let role = self.role();
        let instructions = self.identity.instructions.trim();
        if role.is_empty() && instructions.is_empty() {
            return system.to_owned();
        }
        let profile = json!({"身份":role, "工作要求":instructions});
        format!(
            "{system}\n你的个人设定为 {profile}。按该身份和工作要求履职，保留本阶段职责、输出格式及会话摘要协议，不要复述工作要求。"
        )
    }

    fn endpoint(&self) -> Result<Uri, String> {
        let invalid = || {
            format!(
                "请检查 {}_BASE_URL，远程地址必须使用 HTTPS。",
                self.name.to_ascii_uppercase()
            )
        };
        let url = format!("{}/chat/completions", self.base.trim_end_matches('/'));
        let uri: Uri = url.parse().map_err(|_| invalid())?;
        let host = uri.host().ok_or_else(invalid)?;
        let local = matches!(host, "localhost" | "127.0.0.1" | "[::1]");
        let allowed =
            uri.scheme_str() == Some("https") || (local && uri.scheme_str() == Some("http"));
        if !allowed || url.contains(['?', '#', '@']) || host.is_empty() {
            return Err(invalid());
        }
        Ok(uri)
    }

    pub(super) fn request(&self, system: &str, prompt: &str) -> Result<String, String> {
        let uri = self.endpoint()?;
        // Share the video client's TLS backend instead of linking two.
        #[allow(deprecated)]
        let tls = ureq::tls::TlsConfig::builder()
            .unversioned_rustls_crypto_provider(std::sync::Arc::new(
                rustls::crypto::ring::default_provider(),
            ))
            .build();
        let mut config = Agent::config_builder()
            .tls_config(tls)
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_global(Some(Duration::from_secs(120)))
            .max_redirects(0);
        if uri.scheme_str() == Some("http") {
            config = config.proxy(None); // Never forward local HTTP tests through a proxy.
        }
        let agent: Agent = config.build().into();
        let payload = json!({"model": self.model, "messages": [
            {"role": "system", "content": self.system_prompt(system)},
            {"role": "user", "content": prompt}
        ]});
        let mut response = agent
            .post(uri)
            .header("Authorization", format!("Bearer {}", self.key))
            .header("Content-Type", "application/json")
            .send(payload.to_string())
            .map_err(|e| match e {
                ureq::Error::StatusCode(code) => format!("HTTP {code}，请检查密钥、模型和额度。"),
                ureq::Error::Timeout(_) => "请求超时。".into(),
                _ => "连接失败，请检查服务地址、证书和网络。".into(),
            })?;
        if !response.status().is_success() {
            return Err(format!("HTTP {}，已禁止重定向。", response.status()));
        }
        let body = response
            .body_mut()
            .with_config()
            .limit(2 * 1024 * 1024)
            .read_to_string()
            .map_err(|_| "响应读取失败或超过 2 MiB。")?;
        let data: Value = serde_json::from_str(&body).map_err(|_| "响应不是有效的 JSON。")?;
        let choice = &data["choices"][0];
        if choice["finish_reason"] == "length" {
            return Err("输出被截断，请缩小任务范围。".into());
        }
        choice["message"]["content"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| "服务未返回文本回答。".into())
    }
}

pub(super) fn run(
    selected: [bool; 3],
    lead: usize,
    identities: Identities,
    prompt: &str,
    stop: &AtomicBool,
    step: &mut dyn FnMut(&str, &str),
    approval: Option<&mpsc::Receiver<()>>,
) -> Result<String, String> {
    let team = prepare(providers(), selected, lead, identities)?;
    if stop.load(Ordering::Relaxed) {
        return Err("任务已停止".into());
    }
    if let [model] = &team[..] {
        single(model.clone(), prompt, stop, step)
    } else {
        super::team::run(&team, prompt, stop, step, approval)
    }
}

fn prepare(
    config: [Provider; 3],
    selected: [bool; 3],
    lead: usize,
    identities: Identities,
) -> Result<Vec<Provider>, String> {
    let mut team: Vec<_> = config
        .into_iter()
        .zip(identities)
        .zip(selected)
        .filter_map(|((p, identity), enabled)| enabled.then_some(Provider { identity, ..p }))
        .collect();
    if team.is_empty() {
        return Err("请至少选择一个模型。".into());
    }
    let missing: Vec<_> = team
        .iter()
        .filter(|p| !p.configured)
        .map(|p| p.key_var)
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "请设置 {} 后重启，或取消选择未配置的模型。",
            missing.join("、")
        ));
    }
    for p in &team {
        p.endpoint()?;
    }
    // Stable sorting preserves the remaining members' original order.
    if let Some(&name) = NAMES.get(lead) {
        team.sort_by_key(|p| p.name != name);
    }
    Ok(team)
}

// Cancellation stops waiting immediately, even while a blocking request is in flight.
fn single(
    model: Provider,
    prompt: &str,
    stop: &AtomicBool,
    step: &mut dyn FnMut(&str, &str),
) -> Result<String, String> {
    let name = model.name;
    let detail = if model.role().is_empty() {
        model.model.clone()
    } else {
        format!("{}\n{}", model.role(), model.model)
    };
    step(&format!("请求 {name}"), &detail);
    if stop.load(Ordering::Relaxed) {
        return Err("任务已停止".into());
    }
    let (tx, rx) = mpsc::channel();
    let prompt = prompt.to_owned();
    thread::spawn(move || {
        let _ = tx.send(model.request("请准确回答，并遵循用户指定的输出格式。", &prompt));
    });
    loop {
        if stop.load(Ordering::Relaxed) {
            return Err("任务已停止".into());
        }
        match rx.recv_timeout(Duration::from_millis(40)) {
            Ok(Ok(answer)) => return Ok(answer),
            Ok(Err(e)) => {
                step(&format!("{name} 请求失败"), &e);
                return Err(format!("{name}  {e}"));
            }
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => return Err("请求意外中断。".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
    };

    fn config() -> [Provider; 3] {
        providers().map(|p| Provider {
            key: "fake-key".into(),
            model: p.name.into(),
            configured: true,
            base: "http://127.0.0.1:1/v1".into(),
            ..p
        })
    }

    fn mock(status: &'static str) -> (Provider, thread::JoinHandle<Value>) {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let [_, _, mut provider] = config();
        provider.base = format!("http://{}/v1", server.local_addr().unwrap());
        let handle = thread::spawn(move || {
            let mut stream = BufReader::new(server.accept().unwrap().0);
            let headers: Vec<_> = stream
                .by_ref()
                .lines()
                .map(Result::unwrap)
                .take_while(|s| !s.is_empty())
                .map(|s| s.to_ascii_lowercase())
                .collect();
            assert!(headers[0].starts_with("post /v1/chat/completions "));
            assert!(
                headers
                    .iter()
                    .any(|s| s == "authorization: bearer fake-key")
            );
            let size = headers
                .iter()
                .find_map(|s| s.strip_prefix("content-length: "))
                .unwrap()
                .parse()
                .unwrap();
            let mut body = vec![0; size];
            stream.read_exact(&mut body).unwrap();
            let reply = json!({"choices": [{"message": {"content": "最终答复"}}]}).to_string();
            write!(
                stream.get_mut(),
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                reply.len()
            )
            .unwrap();
            serde_json::from_slice(&body).unwrap()
        });
        (provider, handle)
    }

    #[test]
    fn single_model_receives_identity_only_in_system_message() {
        let (mut model, server) = mock("200 OK");
        model.identity.role = "架构师".into();
        model.identity.instructions = "先列依赖".into();
        let prompt = "任务与上下文";
        let mut trace = String::new();
        let result = single(model, prompt, &AtomicBool::new(false), &mut |_, detail| {
            trace.push_str(detail)
        });
        assert_eq!(result.unwrap(), "最终答复");
        assert!(trace.contains("架构师") && !trace.contains("先列依赖"));
        let call = server.join().unwrap();
        assert_eq!(call["model"], "DeepSeek");
        let system = call["messages"][0]["content"].as_str().unwrap();
        assert!(system.contains("架构师") && system.contains("先列依赖"));
        assert_eq!(call["messages"][1]["content"], prompt);
    }

    #[test]
    fn single_request_exposes_status_but_not_credentials() {
        let (model, server) = mock("401 Unauthorized");
        let mut details = String::new();
        let error = single(model, "问题", &AtomicBool::new(false), &mut |_, d| {
            details.push_str(d)
        })
        .unwrap_err();
        assert!(error.contains("401") && details.contains("401"));
        assert!(!error.contains("fake-key") && !details.contains("fake-key"));
        server.join().unwrap();
    }

    #[test]
    fn checks_all_credentials_and_addresses_before_dispatch() {
        assert!(prepare(config(), [false; 3], 0, Identities::default()).is_err());
        let mut models = config();
        models[1].configured = false;
        let err = prepare(models, [true; 3], 0, Identities::default())
            .err()
            .unwrap();
        assert!(err.contains("GEMINI_API_KEY"));
        let mut models = config();
        models[1].base = "http://localhost.example.org".into();
        assert!(prepare(models, [true; 3], 0, Identities::default()).is_err());
    }

    #[test]
    fn selected_lead_is_first_and_other_members_keep_their_order() {
        let names = |enabled, lead| {
            prepare(config(), enabled, lead, Identities::default())
                .unwrap()
                .into_iter()
                .map(|p| p.name)
                .collect::<Vec<_>>()
        };
        assert_eq!(names([true; 3], 2), ["DeepSeek", "OpenAI", "Gemini"]);
        assert_eq!(names([true, false, true], 1), ["OpenAI", "DeepSeek"]);
        assert_eq!(names([false, true, true], 2), ["DeepSeek", "Gemini"]);
    }

    #[test]
    fn identity_follows_provider_and_instructions_stay_private_across_stages() {
        let profiles = NAMES.map(|name| Identity {
            role: format!("{name}身份"),
            instructions: format!("{name}要求"),
        });
        let team = prepare(config(), [true, false, true], 2, profiles).unwrap();
        assert_eq!(
            [team[0].role(), team[1].role()],
            ["DeepSeek身份", "OpenAI身份"]
        );
        for actor in team {
            for stage in ["【规划】", "【执行】", "【互审】", "【修订】", "【交付】"]
            {
                let system = actor.system_prompt(stage);
                assert!(system.starts_with(stage) && system.contains(actor.role()));
                for name in NAMES {
                    assert_eq!(system.contains(&format!("{name}要求")), name == actor.name);
                }
            }
        }
        assert_eq!(config()[0].system_prompt("默认协议"), "默认协议");
    }

    #[test]
    fn stop_before_dispatch_skips_request() {
        let [model, _, _] = config();
        let stop = AtomicBool::new(false);
        let result = single(model, "", &stop, &mut |_, _| {
            stop.store(true, Ordering::Relaxed)
        });
        assert_eq!(result.unwrap_err(), "任务已停止");
    }
}
