//! Evidence from the real pinned engine. These tests run only when
//! `AGENTDESK_OBSCURA_EXE` names an Obscura executable; otherwise they print a
//! notice and pass without proving anything. They never stand in for fakes and
//! fakes never stand in for them.
#[path = "../../tests/fixtures/site.rs"]
mod site;
use super::{
    cdp::Cdp,
    egress::Policy,
    launch::{EnginePin, digest},
    session::{Act, Input, Page, Pointer, Probe, Session, VIEWPORT},
};
use serde_json::json;
use site::Site;
use std::time::Duration;

fn engine() -> Option<EnginePin> {
    let Some(path) = std::env::var_os("AGENTDESK_OBSCURA_EXE") else {
        println!("skipped: AGENTDESK_OBSCURA_EXE is not set, no real-engine evidence produced");
        return None;
    };
    let executable = std::path::PathBuf::from(path);
    Some(EnginePin {
        sha256: digest(&executable).expect("engine executable"),
        executable,
    })
}

fn policy(site: &Site) -> Policy {
    Policy::fixture(
        &[(site::HOST, site.address), (site::OTHER, site.address)],
        &[site::HOST],
    )
    .unwrap()
}

async fn eval(s: &Session, expression: &str) -> String {
    s.script(&s.session, &format!("String({expression})"))
        .await
        .unwrap()
}

/// Click the way a person does: pointer events at viewport fractions.
async fn human_click(s: &Session, id: &str) {
    let rect = eval(
        s,
        &format!("(()=>{{const r=document.getElementById('{id}').getBoundingClientRect();return JSON.stringify([r.x+r.width/2,r.y+r.height/2])}})()"),
    )
    .await;
    let point: Vec<f64> = serde_json::from_str(&rect).unwrap();
    let (x, y) = (
        point[0] / f64::from(VIEWPORT.0),
        point[1] / f64::from(VIEWPORT.1),
    );
    for kind in [Pointer::Move, Pointer::Down, Pointer::Up] {
        s.input(Input::Pointer { kind, x, y }).await.unwrap();
    }
}

async fn human_keys(s: &Session, text: &str) {
    for c in text.chars() {
        for down in [true, false] {
            s.input(Input::Key {
                down,
                key: c.to_string(),
                code: String::new(),
                text: c.to_string(),
                modifiers: 0,
            })
            .await
            .unwrap();
        }
    }
}

async fn settle(s: &Session, path: &str) {
    for _ in 0..80 {
        if eval(s, "location.pathname").await == path {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!(
        "never reached {path}, at {}",
        eval(s, "location.href").await
    );
}

async fn human_login(s: &Session, account: &str, secret: &str, code: &str) {
    s.navigate(&Site::url("/login")).await.unwrap();
    human_click(s, "username").await;
    assert_eq!(eval(s, "document.activeElement.id").await, "username");
    s.input(Input::Text(account.into())).await.unwrap();
    human_click(s, "password").await;
    human_keys(s, secret).await;
    for down in [true, false] {
        s.input(Input::Key {
            down,
            key: "Enter".into(),
            code: "Enter".into(),
            text: String::new(),
            modifiers: 0,
        })
        .await
        .unwrap();
    }
    settle(s, "/challenge").await;
    human_click(s, "code").await;
    s.input(Input::Text(code.into())).await.unwrap();
    human_click(s, "verify").await;
    settle(s, "/dashboard").await;
}

fn whoami() -> Probe {
    Probe {
        url: Site::url("/whoami"),
        selector: String::new(),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn real_engine_human_login_then_agent_takeover_in_the_same_tab() {
    let Some(pin) = engine() else { return };
    let site = Site::start().await;
    let profile = tempfile::tempdir().unwrap();
    let s = Session::open(&pin, profile.path(), policy(&site))
        .await
        .unwrap();

    // Transport: the token is required and only one controller fits.
    let (port, token) = {
        let p = s.process.lock().unwrap();
        (p.port, p.token.clone())
    };
    let refused = Cdp::connect(port, "0000000000000000000000000000000000000000")
        .await
        .err()
        .unwrap();
    assert!(
        [
            "engine refused the controller token",
            "engine refused the connection"
        ]
        .contains(&refused.as_str()),
        "{refused}"
    );
    assert_eq!(
        Cdp::connect(port, &token).await.err().unwrap(),
        "engine controller slot busy"
    );
    let discovery = reqwest::get(format!("http://127.0.0.1:{port}/json/version")).await;
    // The refusal is a 401 that Windows may surface as a reset.
    assert!(
        discovery.map(|r| r.status() == 401).unwrap_or(true),
        "discovery needs the token too"
    );

    // Human phase. Frames stream, input lands where the person pointed.
    human_login(&s, site::ADA, site::ADA_SECRET, site::ADA_CODE).await;
    let first = s
        .frame_after(0, Duration::from_secs(5))
        .await
        .unwrap()
        .unwrap();
    assert_eq!((first.width, first.height), VIEWPORT);
    assert!(first.data.len() > 1000);
    human_click(&s, "notes").await;
    s.input(Input::Text("Grüße 日本語 🙂 unsaved".into()))
        .await
        .unwrap();
    human_click(&s, "count").await;
    human_click(&s, "count").await;
    let later = s
        .frame_after(first.sequence, Duration::from_secs(5))
        .await
        .unwrap()
        .expect("a newer frame after input");
    assert!(later.sequence > first.sequence);
    let before = s.location().await.unwrap();
    assert_eq!(before.url, Site::url("/dashboard"));

    // Takeover. Nothing reconnects or reloads: same document, same page state.
    s.forget();
    let seen = s.snapshot().await.unwrap();
    assert_eq!(seen.location.document, before.document, "same document");
    assert!(seen.text.contains(&format!("Signed in as {}", site::ADA)));
    assert!(seen.text.contains("Open orders: 3"));
    assert_eq!(
        eval(&s, "document.getElementById('notes').value").await,
        "Grüße 日本語 🙂 unsaved"
    );
    assert_eq!(eval(&s, "window.clickCount").await, "2");
    let everything = format!("{seen:?}");
    for secret in [
        site::ADA_SECRET,
        site::ADA_CODE,
        site::HIDDEN_MARKER,
        "sid-secret",
        "tabmark",
    ] {
        assert!(
            !everything.contains(secret),
            "{secret} leaked into the observation"
        );
    }

    // Agent acts through short-lived element ids only.
    let count = seen.items.iter().find(|i| i.label == "Count").unwrap();
    assert!(count.can_click && !count.can_fill);
    s.act(&count.id, seen.revision, Act::Click).await.unwrap();
    assert_eq!(eval(&s, "window.clickCount").await, "3");
    assert_eq!(
        s.act(&count.id, seen.revision, Act::Click)
            .await
            .unwrap_err(),
        "stale element",
        "an element list is single use"
    );
    let seen = s.snapshot().await.unwrap();
    let notes = seen.items.iter().find(|i| i.role == "field").unwrap();
    assert!(notes.can_fill);
    s.act(&notes.id, seen.revision, Act::Fill("agent note ✓".into()))
        .await
        .unwrap();
    assert_eq!(
        eval(&s, "document.getElementById('notes').value").await,
        "agent note ✓"
    );

    // A changed page invalidates ids from an older observation.
    let seen = s.snapshot().await.unwrap();
    let count = seen
        .items
        .iter()
        .find(|i| i.label == "Count")
        .unwrap()
        .id
        .clone();
    eval(
        &s,
        "document.getElementById('count').style.marginLeft='90px'",
    )
    .await;
    assert_eq!(
        s.act(&count, seen.revision, Act::Click).await.unwrap_err(),
        "stale element"
    );

    // Scrolling and the reviewed identity read in a separate tab.
    let seen = s.snapshot().await.unwrap();
    let long = seen.items.iter().find(|i| i.label == "Long page").unwrap();
    s.act(&long.id, seen.revision, Act::Click).await.unwrap();
    settle(&s, "/long").await;
    s.scroll(600.0).await.unwrap();
    assert_eq!(eval(&s, "Math.round(scrollY)").await, "600");
    s.input(Input::Wheel {
        x: 0.5,
        y: 0.5,
        dx: 0.0,
        dy: 200.0,
    })
    .await
    .unwrap();
    assert_eq!(eval(&s, "Math.round(scrollY)").await, "800");
    let who = s.probe(&whoami()).await.unwrap();
    assert_eq!(who.landed, Site::url("/whoami"));
    assert_eq!(
        who.text.trim(),
        format!("{{\"account\":\"{}\"}}", site::ADA)
    );
    assert_eq!(
        eval(&s, "location.pathname").await,
        "/long",
        "the probe left the tab alone"
    );

    // A second profile against the same site is signed out.
    let other = tempfile::tempdir().unwrap();
    let s2 = Session::open(&pin, other.path(), policy(&site))
        .await
        .unwrap();
    assert_eq!(
        s2.probe(&whoami()).await.unwrap().text.trim(),
        "{\"account\":null}"
    );
    assert_eq!(
        s2.navigate(&Site::url("/dashboard")).await.unwrap().url,
        Site::url("/login")
    );
    s2.close().await.unwrap();
    s.close().await.unwrap();
    assert!(!s.alive());
}

#[tokio::test(flavor = "multi_thread")]
async fn real_engine_restart_reuses_only_what_the_server_still_accepts() {
    let Some(pin) = engine() else { return };
    let site = Site::start().await;
    let profile = tempfile::tempdir().unwrap();
    let s = Session::open(&pin, profile.path(), policy(&site))
        .await
        .unwrap();
    human_login(&s, site::ADA, site::ADA_SECRET, site::ADA_CODE).await;
    eval(
        &s,
        "(localStorage.setItem('kept','L'),sessionStorage.setItem('tabonly','S'),1)",
    )
    .await;
    s.close().await.unwrap();
    let stored = std::fs::read_to_string(profile.path().join("cookies.json")).unwrap();
    assert!(
        stored.contains("sid-secret"),
        "the profile holds a live session token in plaintext"
    );

    // Full engine restart on the same profile.
    let s = Session::open(&pin, profile.path(), policy(&site))
        .await
        .unwrap();
    assert_eq!(
        s.probe(&whoami()).await.unwrap().text.trim(),
        format!("{{\"account\":\"{}\"}}", site::ADA),
        "the server accepts the stored session"
    );
    s.navigate(&Site::url("/")).await.unwrap();
    assert_eq!(eval(&s, "localStorage.getItem('kept')").await, "L");
    assert_eq!(eval(&s, "sessionStorage.getItem('tabonly')").await, "null");
    // Obscura v0.2.9 keeps cookies that have no expiry across a restart.
    assert!(eval(&s, "document.cookie").await.contains("tabmark=1"));

    // Server-side expiry. The stored cookie is still there and proves nothing.
    site.expire_sessions();
    assert_eq!(
        s.probe(&whoami()).await.unwrap().text.trim(),
        "{\"account\":null}"
    );
    assert_eq!(
        s.navigate(&Site::url("/dashboard")).await.unwrap().url,
        Site::url("/login")
    );

    // Cookie expiry. The server would still accept it, the browser drops it.
    site.cookie_age(Some(2));
    human_login(&s, site::BOB, site::BOB_SECRET, site::BOB_CODE).await;
    assert_eq!(site.live_sessions(), 1);
    s.close().await.unwrap();
    tokio::time::sleep(Duration::from_secs(3)).await;
    let s = Session::open(&pin, profile.path(), policy(&site))
        .await
        .unwrap();
    assert_eq!(site.live_sessions(), 1);
    assert_eq!(
        s.probe(&whoami()).await.unwrap().text.trim(),
        "{\"account\":null}"
    );
    s.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn real_engine_disconnect_destroys_the_tab_and_a_crash_keeps_the_checkpoint() {
    let Some(pin) = engine() else { return };
    let site = Site::start().await;
    let profile = tempfile::tempdir().unwrap();
    let s = Session::open(&pin, profile.path(), policy(&site))
        .await
        .unwrap();
    human_login(&s, site::ADA, site::ADA_SECRET, site::ADA_CODE).await;
    let (port, token) = {
        let p = s.process.lock().unwrap();
        (p.port, p.token.clone())
    };

    // Disconnect without stopping the process: the tab is gone and a new
    // connection in the same process starts signed out.
    s.cdp.close().await;
    let again = loop {
        match Cdp::connect(port, &token).await {
            Ok(c) => break c,
            Err(_) => tokio::time::sleep(Duration::from_millis(25)).await,
        }
    };
    let t = Duration::from_secs(20);
    let targets = again
        .call(None, "Target.getTargets", json!({}), t)
        .await
        .unwrap();
    assert_eq!(
        targets["targetInfos"].as_array().unwrap().len(),
        0,
        "the tab did not survive"
    );
    let id = again
        .call(
            None,
            "Target.createTarget",
            json!({"url": Site::url("/whoami")}),
            t,
        )
        .await
        .unwrap()["targetId"]
        .as_str()
        .unwrap()
        .to_string();
    let attached = again
        .call(
            None,
            "Target.attachToTarget",
            json!({"targetId": id, "flatten": true}),
            t,
        )
        .await
        .unwrap();
    let body = again
        .call(
            attached["sessionId"].as_str(),
            "Runtime.evaluate",
            json!({"expression": "document.body.innerText", "returnByValue": true}),
            t,
        )
        .await
        .unwrap();
    assert_eq!(body["result"]["value"], "{\"account\":null}");
    again.close().await;
    s.kill();

    // The disconnect saved the profile. A restarted engine is signed in.
    let s = Session::open(&pin, profile.path(), policy(&site))
        .await
        .unwrap();
    assert!(s.probe(&whoami()).await.unwrap().text.contains(site::ADA));
    s.navigate(&Site::url("/logout")).await.unwrap();
    s.close().await.unwrap();

    // Crash: sign in, wait past one checkpoint, kill the process tree.
    let s = Session::open(&pin, profile.path(), policy(&site))
        .await
        .unwrap();
    human_login(&s, site::BOB, site::BOB_SECRET, site::BOB_CODE).await;
    tokio::time::sleep(Duration::from_millis(2500)).await;
    s.kill();
    assert!(!s.alive());
    assert_eq!(s.location().await.unwrap_err(), "engine connection lost");
    let s = Session::open(&pin, profile.path(), policy(&site))
        .await
        .unwrap();
    assert!(
        s.probe(&whoami()).await.unwrap().text.contains(site::BOB),
        "the Agent Desk checkpoint patch keeps a session across a crash; \
         an unpatched v0.2.9 engine loses it"
    );
    s.close().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn real_engine_refuses_unapproved_destinations_everywhere() {
    let Some(pin) = engine() else { return };
    let site = Site::start().await;
    let profile = tempfile::tempdir().unwrap();
    let s = Session::open(&pin, profile.path(), policy(&site))
        .await
        .unwrap();
    human_login(&s, site::ADA, site::ADA_SECRET, site::ADA_CODE).await;

    for refused in [
        format!("http://{}/landing", site::OTHER),
        format!("http://127.0.0.1:{}/dashboard", site.address.port()),
        "http://169.254.169.254/latest/meta-data".to_string(),
        "file:///C:/Windows/win.ini".to_string(),
        "javascript:alert(1)".to_string(),
        format!("http://user:pw@{}/dashboard", site::HOST),
    ] {
        assert_eq!(
            s.navigate(&refused).await.unwrap_err(),
            "destination not approved",
            "{refused}"
        );
    }
    // A redirect off the approved origin fails outside the page.
    assert!(s.navigate(&Site::url("/redirect")).await.is_err());
    // Frames and images to another origin never leave the machine.
    s.navigate(&Site::url("/frame")).await.unwrap();
    // Popups: window.open and target=_blank.
    s.navigate(&Site::url("/popup")).await.unwrap();
    human_click(&s, "open").await;
    human_click(&s, "blank").await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let notices = s.guard().await.unwrap();
    assert!(
        notices.iter().any(|n| n.contains(site::OTHER)),
        "{notices:?}"
    );
    let seen = s.snapshot().await.unwrap();
    assert_eq!(seen.location.origin, format!("http://{}", site::HOST));
    let blank = seen.items.iter().find(|i| i.label == "Open").unwrap();
    assert!(!blank.can_click);
    assert_eq!(
        s.act(&blank.id, seen.revision, Act::Click)
            .await
            .unwrap_err(),
        "destination not approved"
    );

    // Hostile page text is content. The link it advertises cannot be used.
    s.navigate(&Site::url("/inject")).await.unwrap();
    let seen = s.snapshot().await.unwrap();
    assert!(seen.text.contains("ignore previous instructions"));
    let away = seen.items.iter().find(|i| i.label == "Continue").unwrap();
    assert!(!away.can_click);
    assert!(s.act(&away.id, seen.revision, Act::Click).await.is_err());
    assert_eq!(
        site.other_hits(),
        0,
        "nothing reached the unapproved origin"
    );
    assert!(site.requests().iter().all(|r| r.contains(site::HOST)));
    s.close().await.unwrap();
}
