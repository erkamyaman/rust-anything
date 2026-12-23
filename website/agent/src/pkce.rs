//! Native loopback client for a new, isolated task space. No existing identity is linked.
use crate::{
    Agent, Event, Limits, Tools,
    auth::{random, unavailable},
    http::{Request, Response, digest, form},
    store::{Store, Stored, Token},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const CLIENT: &str = "local-task-client";
const CALLBACK: &str = "http://127.0.0.1:49177/callback";
const SCOPE: &str = "tasks:read tasks:write";

fn field<'a>(fields: &'a [(String, String)], key: &str) -> &'a str {
    fields.iter().find(|(k, _)| k == key).map_or("", |(_, v)| v)
}
fn safe(s: &str, min: usize) -> bool {
    (min..=128).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b))
}
fn client(fields: &[(String, String)]) -> bool {
    field(fields, "client_id") == CLIENT && field(fields, "redirect_uri") == CALLBACK
}
fn key(code: &str, challenge: &str) -> String {
    digest(format!(
        "authorization_code/{CLIENT}/{CALLBACK}/{code}/{challenge}"
    ))
}

impl<S: Store, T: Tools, L: Limits> Agent<'_, S, T, L> {
    pub(crate) async fn authorize(&self, req: &Request, event: &mut Event) -> Response {
        event.kind = "agent_consent";
        let invalid = || Response::json(400, json!({"error":"invalid_request"}));
        if !matches!(req.method.as_str(), "GET" | "POST") {
            return crate::http::not_allowed("GET, POST");
        }
        if req.body.len() > 4096 {
            return invalid();
        }
        let Some(fields) = form(&req.body) else {
            return invalid();
        };
        let get = |name| field(&fields, name);
        let state = get("state");
        let challenge = get("code_challenge");
        if !client(&fields)
            || get("response_type") != "code"
            || get("scope") != SCOPE
            || !safe(state, 16)
            || get("code_challenge_method") != "S256"
            || challenge.len() != 43
            || URL_SAFE_NO_PAD.decode(challenge).is_err()
            || fields.iter().any(|(k, _)| {
                !matches!(
                    k.as_str(),
                    "client_id"
                        | "redirect_uri"
                        | "state"
                        | "code_challenge"
                        | "code_challenge_method"
                        | "response_type"
                        | "scope"
                        | "decision"
                )
            })
        {
            return invalid();
        }
        if req.method == "GET" {
            // All interpolated values are constants or restricted to URL-safe characters.
            let body = format!(
                r#"<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Local task access</title>
<h1>Allow a local app to save tasks?</h1>
<p>Only continue if you started this request on your computer. Any program listening at {CALLBACK} can receive the code.</p>
<p>This creates a new anonymous workspace. The app can read and write tasks in that space only. It cannot access existing tasks, accounts or paid features.</p>
<form method="post" action="/oauth2/authorize">
<input type="hidden" name="client_id" value="{CLIENT}">
<input type="hidden" name="redirect_uri" value="{CALLBACK}">
<input type="hidden" name="scope" value="{SCOPE}">
<input type="hidden" name="state" value="{state}">
<input type="hidden" name="response_type" value="code">
<input type="hidden" name="code_challenge_method" value="S256">
<input type="hidden" name="code_challenge" value="{challenge}">
<button name="decision" value="deny">Cancel</button>
<button name="decision" value="allow">Allow task access</button></form></html>"#
            );
            return Response {
                status: 200,
                headers: vec![],
                body,
            }
            .with("content-type", "text/html; charset=utf-8")
            .with("cache-control", "no-store")
            .with(
                "content-security-policy",
                "default-src 'none'; frame-ancestors 'none'; base-uri 'none'",
            )
            .with("referrer-policy", "same-origin");
        }
        if req.header("origin") != Some(self.site.origin)
            || !req.is_type("application/x-www-form-urlencoded")
        {
            return invalid();
        }
        let redirect = |result: &str| {
            Response {
                status: 303,
                headers: vec![],
                body: String::new(),
            }
            .with("location", format!("{CALLBACK}?{result}&state={state}"))
            .with("cache-control", "no-store")
            .with("referrer-policy", "no-referrer")
        };
        match get("decision") {
            "deny" => return redirect("error=access_denied"),
            "allow" => {}
            _ => return invalid(),
        }
        let registration = self
            .register(
                &Request {
                    headers: vec![("content-type".into(), "application/json".into())],
                    body: br#"{"type":"anonymous"}"#.to_vec(),
                    ..req.clone()
                },
                event,
            )
            .await;
        if registration.status != 200 {
            return registration;
        }
        let Ok(data) = serde_json::from_str::<Value>(&registration.body) else {
            return unavailable();
        };
        let (Some(id), Some(code)) = (data["registration_id"].as_str(), random(32)) else {
            return unavailable();
        };
        let row = Token {
            owner: id.into(),
            scope: SCOPE.into(),
        };
        if self
            .store
            .add_token(&key(&code, challenge), &row, self.now() + 90)
            .await
            .is_err()
        {
            return unavailable();
        }
        redirect(&format!("code={code}"))
    }

    pub(crate) async fn redeem(&self, fields: &[(String, String)]) -> Stored<Option<String>> {
        let verifier = field(fields, "code_verifier");
        let code = field(fields, "code");
        if !client(fields)
            || !safe(verifier, 43)
            || code.len() != 64
            || !code.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Ok(None);
        }
        let hash = key(
            code,
            &URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes())),
        );
        let Some(row) = self.store.token(&hash, self.now()).await? else {
            return Ok(None);
        };
        // Atomic insert with a limit of one prevents concurrent exchanges.
        if !self
            .store
            .count(&format!("redeemed/{hash}"), 1, self.now() + 180)
            .await?
        {
            return Ok(None);
        }
        Ok(Some(row.owner))
    }
}
