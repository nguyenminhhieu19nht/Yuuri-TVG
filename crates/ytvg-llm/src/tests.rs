use super::*;
use serde_json::{Value, json};
use std::time::{Duration, SystemTime};
use tempfile::tempdir;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{header, method, path, query_param},
};

fn mock_router(dir: &Path, server: &MockServer) -> Router {
    let mut router = Router::new(dir);
    for id in [
        "google",
        "glm",
        "groq",
        "openrouter",
        "deepseek",
        "qwen",
        "openai",
        "ollama",
        "lmstudio",
        "gemini",
        "claude",
    ] {
        router
            .http
            .endpoints
            .insert(id, format!("{}/{id}", server.uri()));
    }
    router
}

fn chat(output: &[&str]) -> ResponseTemplate {
    ResponseTemplate::new(200)
        .set_body_json(json!({"choices":[{"message":{"content":json!(output).to_string()}}]}))
}

#[tokio::test]
async fn rate_limit_requires_explicit_fallback_and_cools_all_keys() {
    let server = MockServer::start().await;
    let dir = tempdir().unwrap();
    let mut router = mock_router(dir.path(), &server);
    let keys = Keys::from([
        ("groq".into(), vec!["fake-one".into(), "fake-two".into()]),
        ("openai".into(), vec!["fake-three".into()]),
    ]);
    let mut cfg = Config {
        provider: "groq".into(),
        model: "custom-model".into(),
        ..Config::default()
    };
    Mock::given(path("/groq"))
        .and(header("authorization", "Bearer fake-one"))
        .respond_with(
            ResponseTemplate::new(429)
                .insert_header("retry-after", "120")
                .set_body_string("fake-one private"),
        )
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(path("/openai"))
        .and(header("authorization", "Bearer fake-three"))
        .respond_with(chat(&["Tiếp tục"]))
        .expect(1)
        .mount(&server)
        .await;
    let input = ["private".into()];
    let error = router
        .translate(&cfg, &keys, &input)
        .await
        .unwrap_err()
        .to_string();
    assert_eq!(error, "groq: HTTP 429, retry in 120s");
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
    cfg.fallbacks = vec!["groq".into(), "openai".into()];
    for _ in 0..2 {
        assert_eq!(
            router.translate(&cfg, &keys, &input).await.unwrap(),
            ["Tiếp tục"]
        );
    }
    let sent = server.received_requests().await.unwrap();
    assert_eq!(sent.len(), 2);
    assert_eq!(
        sent[0].body_json::<Value>().unwrap()["model"],
        "custom-model"
    );
    assert_eq!(
        sent[1].body_json::<Value>().unwrap()["model"],
        "gpt-4.1-mini"
    );
    cfg.fallbacks.clear();
    assert!(
        router
            .translate(&cfg, &keys, &input)
            .await
            .unwrap_err()
            .to_string()
            .contains("cooling down")
    );
}

#[test]
fn retry_after_handles_http_date() {
    let date = httpdate::fmt_http_date(SystemTime::now() + Duration::from_secs(120));
    let delay = http::retry_after(&date).unwrap();
    assert!((118..=120).contains(&delay.as_secs()));
    assert!(http::retry_after("invalid").is_none());
}

#[tokio::test]
async fn auth_rotation_and_transient_retry() {
    let server = MockServer::start().await;
    let dir = tempdir().unwrap();
    let mut router = mock_router(dir.path(), &server);
    let cfg = Config {
        provider: "claude".into(),
        ..Config::default()
    };
    let keys = Keys::from([("claude".into(), vec!["rejected".into(), "accepted".into()])]);
    Mock::given(header("x-api-key", "rejected"))
        .respond_with(ResponseTemplate::new(401))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(header("x-api-key", "accepted"))
        .respond_with(ResponseTemplate::new(503))
        .up_to_n_times(1)
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(header("x-api-key", "accepted"))
        .and(header("anthropic-version", "2023-06-01"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"content":[{"type":"text","text":"[\"Thoát\"]"}]})),
        )
        .expect(1)
        .mount(&server)
        .await;
    let start = std::time::Instant::now();
    assert_eq!(
        router
            .translate(&cfg, &keys, &["Exit".into()])
            .await
            .unwrap(),
        ["Thoát"]
    );
    assert!(start.elapsed() >= Duration::from_millis(250));
}

#[tokio::test]
async fn google_batches_reassembles_and_caches_only_after_opt_in() {
    let server = MockServer::start().await;
    let dir = tempdir().unwrap();
    let mut router = mock_router(dir.path(), &server);
    let keys = Keys::new();
    let mut cfg = Config::default();
    Mock::given(method("GET"))
        .and(path("/google"))
        .and(query_param("tl", "vi"))
        .and(query_param("q", "Start\nExit"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([[["Bắt đầu\n"], ["Thoát"]]])))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(query_param("q", "Save"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([[["Lưu"]]])))
        .expect(2)
        .mount(&server)
        .await;
    let input = ["Start".into(), " ".into(), "Exit".into(), "Start".into()];
    for _ in 0..2 {
        assert_eq!(
            router.translate(&cfg, &keys, &input).await.unwrap(),
            ["Bắt đầu", " ", "Thoát", "Bắt đầu"]
        );
    }
    assert_eq!(dir.path().read_dir().unwrap().count(), 0);
    cfg.persistent_cache = true;
    let save = ["Save".into()];
    assert_eq!(router.translate(&cfg, &keys, &save).await.unwrap(), ["Lưu"]);
    let data = std::fs::read_to_string(dir.path().join("translations.json")).unwrap();
    assert!(data.contains("Lưu") && !data.contains("Save") && !data.contains("Thoát"));
    let mut restarted = mock_router(dir.path(), &server);
    assert_eq!(
        restarted.translate(&cfg, &keys, &save).await.unwrap(),
        ["Lưu"]
    );
    cfg.target = "fr".into();
    restarted.translate(&cfg, &keys, &save).await.unwrap();
    assert!(
        server
            .received_requests()
            .await
            .unwrap()
            .iter()
            .all(|req| !req.headers.contains_key("authorization"))
    );
}

#[tokio::test]
async fn local_context_glossary_and_batch_alignment() {
    let server = MockServer::start().await;
    let dir = tempdir().unwrap();
    let mut router = mock_router(dir.path(), &server);
    let cfg = Config {
        provider: "ollama".into(),
        context: "Puzzle".into(),
        glossary: [("Knight".into(), "Hiệp sĩ".into())].into(),
        ..Config::default()
    };
    Mock::given(path("/ollama"))
        .respond_with(chat(&["1", "2", "3", "4", "5"]))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(path("/ollama"))
        .respond_with(chat(&["6"]))
        .mount(&server)
        .await;
    let input = ["first", "second", "third", "fourth", "fifth", "Knight"].map(String::from);
    assert_eq!(
        router.translate(&cfg, &Keys::new(), &input).await.unwrap(),
        ["1", "2", "3", "4", "5", "Hiệp sĩ"]
    );
    let next = ["sixth".into(), "seventh".into()];
    assert!(router.translate(&cfg, &Keys::new(), &next).await.is_err());
    assert_eq!(
        router
            .translate(&cfg, &Keys::new(), &next[..1])
            .await
            .unwrap(),
        ["6"]
    );
    let sent = server.received_requests().await.unwrap();
    assert_eq!(sent.len(), 3);
    let body: Value = sent[1].body_json().unwrap();
    let prompt = body["messages"][0]["content"].as_str().unwrap();
    assert!(prompt.contains("Puzzle") && prompt.contains("Hiệp sĩ"));
    assert!(prompt.contains(r#"["second","third","fourth","fifth"]"#) && !prompt.contains("first"));
}

#[tokio::test]
async fn gemini_text_and_vision_use_native_api() {
    let server = MockServer::start().await;
    let dir = tempdir().unwrap();
    let mut router = mock_router(dir.path(), &server);
    let cfg = Config {
        provider: "gemini".into(),
        model: "test-model".into(),
        ..Config::default()
    };
    let keys = Keys::from([("gemini".into(), vec!["fixture".into()])]);
    for text in ["[\"Xin chào\"]", "Lưu\nThoát"] {
        Mock::given(path("/gemini/test-model:generateContent")).and(header("x-goog-api-key", "fixture"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"candidates":[{"content":{"parts":[{"thought":true,"text":"ignored"},{"text":text}]}}]})))
            .up_to_n_times(1).expect(1).mount(&server).await;
    }
    assert_eq!(
        router
            .translate(&cfg, &keys, &["Hello".into()])
            .await
            .unwrap(),
        ["Xin chào"]
    );
    assert_eq!(
        router.vision(&cfg, &keys, "cG5n").await.unwrap(),
        "Lưu\nThoát"
    );
    assert_eq!(
        router.vision(&cfg, &keys, "cG5n").await.unwrap(),
        "Lưu\nThoát"
    );
    let sent = server.received_requests().await.unwrap();
    let body: Value = sent[1].body_json().unwrap();
    assert_eq!(
        body["contents"][0]["parts"][1]["inlineData"],
        json!({"mimeType":"image/png", "data":"cG5n"})
    );
    assert!(body.get("generationConfig").is_none());
}

#[tokio::test]
async fn google_replays_hello_world_response() {
    let server = MockServer::start().await;
    let dir = tempdir().unwrap();
    let mut router = mock_router(dir.path(), &server);
    let response = json!([
        [[
            "Xin chào thế giới",
            "Hello world",
            null,
            null,
            3,
            null,
            null,
            [[]],
            [[["824257d7a249c58caeea06a2e64a25bd", "en_vi_2023q1.md"]]]
        ]],
        null,
        "en",
        null,
        null,
        null,
        0.76348495,
        [],
        [["en"], null, [0.76348495], ["en"]]
    ]);
    Mock::given(path("/google"))
        .and(query_param("client", "gtx"))
        .and(query_param("sl", "auto"))
        .and(query_param("tl", "vi"))
        .and(query_param("dt", "t"))
        .and(query_param("q", "Hello world"))
        .respond_with(ResponseTemplate::new(200).set_body_json(response))
        .expect(1)
        .mount(&server)
        .await;
    assert_eq!(
        router
            .translate(&Config::default(), &Keys::new(), &["Hello world".into()])
            .await
            .unwrap(),
        ["Xin chào thế giới"]
    );
}

#[tokio::test]
async fn compatible_providers_use_their_own_default_model_and_credentials() {
    let server = MockServer::start().await;
    let dir = tempdir().unwrap();
    let mut router = mock_router(dir.path(), &server);
    let catalog = providers();
    let mut keys = Keys::new();
    let mut requests = 0;
    for provider in catalog.as_array().unwrap() {
        let id = provider["id"].as_str().unwrap();
        if matches!(id, "google" | "gemini" | "claude" | "opus") {
            continue;
        }
        let cfg = Config {
            provider: id.into(),
            ..Config::default()
        };
        let mut mock = Mock::given(method("POST")).and(path(format!("/{id}")));
        if !matches!(id, "ollama" | "lmstudio") {
            keys.insert(id.into(), vec![format!("fixture-{id}")]);
            mock = mock.and(header("authorization", format!("Bearer fixture-{id}")));
        }
        mock.respond_with(chat(&["Lưu"]))
            .expect(1)
            .mount(&server)
            .await;
        assert_eq!(
            router
                .translate(&cfg, &keys, &["Save".into()])
                .await
                .unwrap(),
            ["Lưu"]
        );
        let sent = server.received_requests().await.unwrap();
        let body: Value = sent[requests].body_json().unwrap();
        assert_eq!(body["model"], provider["models"][0]);
        requests += 1;
    }
    assert_eq!(requests, 8);
}

#[tokio::test]
async fn multiline_templates_share_one_query_and_keep_layout() {
    let server = MockServer::start().await;
    let dir = tempdir().unwrap();
    let mut router = mock_router(dir.path(), &server);
    Mock::given(query_param("q", "Hi ⟦1⟧\nExit"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([[["Chào ⟦1⟧\nThoát"]]])))
        .expect(1)
        .mount(&server)
        .await;
    let inputs = [
        "  Hi {player} \r\n\tExit\n",
        "Hi $name",
        "Hi ⟦1⟧",
        "Hi \\N[1]",
        "Hi %1$s",
        "Hi <b>",
        "1234 / 90%",
        "…",
        "\n\t ",
    ]
    .map(String::from);
    let output = router
        .translate(&Config::default(), &Keys::new(), &inputs)
        .await
        .unwrap();
    assert_eq!(
        output,
        [
            "  Chào {player} \r\n\tThoát\n",
            "Chào $name",
            "Chào ⟦1⟧",
            "Chào \\N[1]",
            "Chào %1$s",
            "Chào <b>",
            "1234 / 90%",
            "…",
            "\n\t "
        ]
    );
    assert_eq!(
        router
            .translate(&Config::default(), &Keys::new(), &["Hi ${hero}".into()])
            .await
            .unwrap(),
        ["Chào ${hero}"]
    );
}

#[tokio::test]
async fn invalid_rows_alone_reach_fallback_and_good_rows_survive_restart() {
    let server = MockServer::start().await;
    let dir = tempdir().unwrap();
    let mut router = mock_router(dir.path(), &server);
    let mut cfg = Config {
        provider: "ollama".into(),
        persistent_cache: true,
        ..Config::default()
    };
    Mock::given(path("/ollama"))
        .respond_with(chat(&["Lưu", "Chào ⟦2⟧ ⟦1⟧", " "]))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(path("/lmstudio"))
        .respond_with(chat(&["Chào ⟦1⟧ ⟦2⟧", "Thoát"]))
        .expect(1)
        .mount(&server)
        .await;
    let input = ["Save", "Hello {player} %s", "Exit"].map(String::from);
    cfg.fallbacks = vec!["lmstudio".into()];
    assert_eq!(
        router.translate(&cfg, &Keys::new(), &input).await.unwrap(),
        ["Lưu", "Chào {player} %s", "Thoát"]
    );
    let sent = server.received_requests().await.unwrap();
    let body = sent[1].body_json::<Value>().unwrap();
    assert_eq!(
        body["messages"][1]["content"],
        r#"["Hello ⟦1⟧ ⟦2⟧","Exit"]"#
    );
    assert!(!String::from_utf8_lossy(&sent[0].body).contains("player"));
    cfg.fallbacks.clear();
    let mut restarted = mock_router(dir.path(), &server);
    assert_eq!(
        restarted
            .translate(&cfg, &Keys::new(), &input[..1])
            .await
            .unwrap(),
        ["Lưu"]
    );
}

#[test]
fn long_mixed_script_chunks_round_trip_without_splitting_names() {
    let cfg = Config::default();
    let input = format!(
        "{} $hero.name。\u{2028}{}{{player}} {}",
        "界".repeat(598),
        "旅".repeat(599),
        "A b ".repeat(2200)
    );
    let parts = Part::split(&input, &cfg, protocol::GOOGLE_BYTES);
    let mut results = HashMap::new();
    for part in &parts {
        if let Part::Template { source, .. } = part {
            assert!(source.len() <= protocol::GOOGLE_BYTES);
            assert!(!source.contains("hero") && !source.contains("player"));
            results.insert(source.as_str(), source.clone());
        }
    }
    assert_eq!(Part::render(&parts, &results).unwrap(), input);
}

#[test]
fn incomplete_responses_never_become_translations() {
    for (id, body) in [
        (
            "gemini",
            json!({"candidates":[{"finishReason":"MAX_TOKENS","content":{"parts":[{"text":"partial"}]}}]}),
        ),
        (
            "claude",
            json!({"stop_reason":"max_tokens","content":[{"text":"partial"}]}),
        ),
        (
            "openai",
            json!({"choices":[{"finish_reason":"length","message":{"content":"partial"}}]}),
        ),
        (
            "groq",
            json!({"choices":[{"message":{"refusal":"blocked","content":"partial"}}]}),
        ),
    ] {
        assert!(protocol::content(Provider::get(id).unwrap(), &body).is_err());
    }
    for line in [
        "⟦1⟧",
        "Hi ⟦2⟧",
        "Hi ⟦1⟧⟦1⟧",
        "Hi {foo} ⟦1⟧",
        "Hi\n⟦1⟧",
        "Hi � ⟦1⟧",
    ] {
        assert!(!text::valid("Hello ⟦1⟧", line));
    }
}

#[tokio::test]
async fn google_collapsed_separator_splits_into_smaller_batches() {
    let server = MockServer::start().await;
    let dir = tempdir().unwrap();
    let mut router = mock_router(dir.path(), &server);
    for (query, answer) in [
        ("One\nTwo\nThree\nFour", "merged"),
        ("One\nTwo", "Một\nHai"),
        ("Three\nFour", "Ba\nBốn"),
    ] {
        Mock::given(query_param("q", query))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!([[[answer]]])))
            .expect(1)
            .mount(&server)
            .await;
    }
    assert_eq!(
        router
            .translate(
                &Config::default(),
                &Keys::new(),
                &["One\nTwo\nThree\nFour".into()]
            )
            .await
            .unwrap(),
        ["Một\nHai\nBa\nBốn"]
    );
}

#[tokio::test]
async fn damaged_cache_row_does_not_poison_neighbors() {
    let server = MockServer::start().await;
    let dir = tempdir().unwrap();
    let cfg = Config {
        persistent_cache: true,
        ..Config::default()
    };
    let input = ["Save", "Hi {player}"].map(String::from);
    let mut router = mock_router(dir.path(), &server);
    for (q, a) in [("Save\nHi ⟦1⟧", "Lưu\nChào ⟦1⟧"), ("Hi ⟦1⟧", "Chào ⟦1⟧")] {
        Mock::given(query_param("q", q))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!([[[a]]])))
            .expect(1)
            .mount(&server)
            .await;
    }
    router.translate(&cfg, &Keys::new(), &input).await.unwrap();
    let file = dir.path().join("translations.json");
    let mut rows: Vec<Value> = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    rows[1][1] = json!("Chào ⟦3⟧");
    rows.push(json!(false));
    std::fs::write(file, serde_json::to_vec(&rows).unwrap()).unwrap();
    let mut restarted = mock_router(dir.path(), &server);
    assert_eq!(
        restarted
            .translate(&cfg, &Keys::new(), &input)
            .await
            .unwrap(),
        ["Lưu", "Chào {player}"]
    );
}
