//! Stands in for npm, crates.io, PyPI and GitHub, so that tests never publish anything.

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    thread,
};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tiny_http::{Method, Request, Response};

/// How the next upload goes wrong.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Failure {
    /// The server doesn't accept it.
    Refused,
    /// The server accepts it, but the answer gets lost.
    AnswerLost,
}

#[derive(Default)]
struct State {
    /// By registry and file, like `cargo itoa 1.1.0`.
    packages: BTreeMap<String, Vec<u8>>,
    /// Everything that was accepted, in order.
    uploads: Vec<String>,
    /// What goes wrong for the next upload that starts with this text.
    failures: Vec<(String, Failure)>,
    /// What GitHub was asked to change.
    changes: Vec<(String, Value)>,
}

#[derive(Clone)]
pub struct Server {
    pub url: String,
    state: Arc<Mutex<State>>,
}

type Answer = (u16, Vec<u8>);

fn json_answer(status: u16, value: &Value) -> Answer {
    (status, value.to_string().into_bytes())
}

impl Server {
    pub fn start() -> Self {
        let http = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let url = format!("http://{}", http.server_addr());
        let server = Self { url, state: Arc::default() };
        let own = server.clone();
        thread::spawn(move || {
            for mut request in http.incoming_requests() {
                let (status, body) = own.answer(&mut request);
                let is_page = request.url().starts_with("/pypi/simple");
                let kind = if is_page {
                    "application/vnd.pypi.simple.v1+json"
                } else {
                    "application/json"
                };
                let header = format!("content-type: {kind}").parse::<tiny_http::Header>().unwrap();
                let response =
                    Response::from_data(body).with_status_code(status).with_header(header);
                let _ = request.respond(response);
            }
        });
        server
    }

    pub fn fail_next(&self, upload: &str, failure: Failure) {
        self.state.lock().unwrap().failures.push((upload.into(), failure));
    }

    /// Everything that was accepted, in order.
    pub fn uploads(&self) -> Vec<String> {
        self.state.lock().unwrap().uploads.clone()
    }

    pub fn changes(&self) -> Vec<(String, Value)> {
        self.state.lock().unwrap().changes.clone()
    }

    fn answer(&self, request: &mut Request) -> Answer {
        let mut body = vec![];
        request.as_reader().read_to_end(&mut body).unwrap();
        let path = request.url().split('?').next().unwrap().replace("%2f", "/").replace("%2F", "/");
        let parts: Vec<_> = path.trim_matches('/').split('/').collect();
        let is_read = *request.method() == Method::Get;
        match (parts[0], is_read) {
            ("npm", true) => self.read_npm(&parts[1..].join("/")),
            ("npm", false) => self.upload_npm(&body),
            ("cargo", true) => self.read_cargo(&parts[1..]),
            ("cargo", false) => self.upload_cargo(&body),
            ("pypi", true) => self.read_pypi(&parts[1..]),
            ("pypi", false) => self.upload_pypi(&body),
            ("repos", true) => self.read_github(&parts[1..3].join("/"), &parts[3..].join("/")),
            ("repos", false) => {
                let change = format!("{} {}", request.method(), parts[3..].join("/"));
                self.change_github(change, &body)
            }
            _ => (404, vec![]),
        }
    }

    /// Saves a package, or fails like a registry does.
    fn upload(&self, key: String, content: Vec<u8>) -> Answer {
        let mut state = self.state.lock().unwrap();
        let failure =
            state.failures.iter().position(|(upload, _)| key.starts_with(upload.as_str()));
        let failure = failure.map(|index| state.failures.remove(index).1);
        if failure == Some(Failure::Refused) {
            return json_answer(400, &json!({ "errors": [{ "detail": "Out of order" }] }));
        }
        if state.packages.contains_key(&key) {
            return json_answer(403, &json!({ "error": "This version already exists" }));
        }
        state.uploads.push(key.clone());
        state.packages.insert(key, content);
        if failure == Some(Failure::AnswerLost) {
            return json_answer(400, &json!({ "errors": [{ "detail": "The answer got lost" }] }));
        }
        json_answer(200, &json!({ "ok": true }))
    }

    /// The packages with a name in a registry, by what comes after the name.
    fn find(&self, registry: &str, name: &str) -> BTreeMap<String, Vec<u8>> {
        let prefix = format!("{registry} {name} ");
        let state = self.state.lock().unwrap();
        let packages = state.packages.iter();
        packages
            .filter_map(|(key, content)| Some((key.strip_prefix(&prefix)?.into(), content.clone())))
            .collect()
    }

    fn read_npm(&self, name: &str) -> Answer {
        let found = self.find("npm", name);
        let versions: BTreeMap<_, Value> = found
            .iter()
            .map(|(version, content)| (version, serde_json::from_slice(content).unwrap()))
            .collect();
        match found.keys().next_back() {
            None => json_answer(404, &json!({ "error": "Not found" })),
            Some(latest) => json_answer(
                200,
                &json!({ "name": name, "versions": versions, "dist-tags": { "latest": latest } }),
            ),
        }
    }

    fn upload_npm(&self, body: &[u8]) -> Answer {
        let package: Value = serde_json::from_slice(body).unwrap();
        let (version, manifest) = package["versions"].as_object().unwrap().iter().next().unwrap();
        let name = package["name"].as_str().unwrap();
        self.upload(format!("npm {name} {version}"), manifest.to_string().into_bytes())
    }

    fn read_cargo(&self, parts: &[&str]) -> Answer {
        match parts {
            ["config.json"] => {
                let url = format!("{}/cargo", self.url);
                json_answer(200, &json!({ "dl": format!("{url}/download"), "api": url }))
            }
            ["download", name, version, "download"] => {
                (200, self.find("cargo", name).remove(*version).unwrap())
            }
            [.., name] => {
                let lines = self.find("cargo", name).into_iter().map(|(version, content)| {
                    let hash = to_hash(&content);
                    let line = json!({ "name": name, "vers": version, "deps": [], "cksum": hash, "features": {}, "yanked": false });
                    format!("{line}\n")
                });
                let lines: String = lines.collect();
                (if lines.is_empty() { 404 } else { 200 }, lines.into_bytes())
            }
            [] => (404, vec![]),
        }
    }

    /// <https://doc.rust-lang.org/cargo/reference/registry-web-api.html#publish>
    fn upload_cargo(&self, body: &[u8]) -> Answer {
        let read_part = |body: &[u8]| {
            let length = u32::from_le_bytes(body[..4].try_into().unwrap()) as usize;
            (body[4..4 + length].to_vec(), body[4 + length..].to_vec())
        };
        let (manifest, rest) = read_part(body);
        let manifest: Value = serde_json::from_slice(&manifest).unwrap();
        let (name, version) =
            (manifest["name"].as_str().unwrap(), manifest["vers"].as_str().unwrap());
        self.upload(format!("cargo {name} {version}"), read_part(&rest).0)
    }

    fn read_pypi(&self, parts: &[&str]) -> Answer {
        let ["simple", name] = parts else { return (404, vec![]) };
        let files: Vec<_> = self
            .find("pypi", name)
            .into_iter()
            .map(|(file, content)| {
                let url = format!("{}/pypi/files/{file}", self.url);
                json!({ "filename": file, "url": url, "hashes": { "sha256": to_hash(&content) } })
            })
            .collect();
        if files.is_empty() {
            return (404, vec![]);
        }
        json_answer(200, &json!({ "meta": { "api-version": "1.1" }, "name": name, "files": files }))
    }

    fn upload_pypi(&self, body: &[u8]) -> Answer {
        let text = String::from_utf8_lossy(body);
        let (_, rest) = text.split_once("filename=\"").unwrap();
        let file = rest.split('"').next().unwrap().to_string();
        let name = file.split('-').next().unwrap().to_string();
        // The file is the last part, between an empty line and the boundary from the first line
        let boundary = body.split(|byte| *byte == b'\r').next().unwrap();
        let find = |needle: &[u8], from: usize| {
            from + body[from..].windows(needle.len()).position(|part| part == needle).unwrap()
        };
        let start = find(b"\r\n\r\n", find(b"filename=\"", 0)) + 4;
        let end = find(&[b"\r\n", boundary].concat(), start);
        self.upload(format!("pypi {name} {file}"), body[start..end].to_vec())
    }

    fn read_github(&self, repo: &str, path: &str) -> Answer {
        let missing = json_answer(404, &json!({ "message": "Not Found" }));
        if repo != "example/demo" {
            return missing;
        }
        let state = self.state.lock().unwrap();
        let created = |change: &str| {
            let found = state.changes.iter().filter(|(name, _)| name == change);
            found.map(|(name, body)| to_github_answer(name, body)).collect::<Vec<_>>()
        };
        match path {
            "" => json_answer(200, &json!({ "id": 1, "name": "demo", "url": GITHUB })),
            "pulls" => json_answer(200, &json!(created("POST pulls"))),
            "issues/7/comments" => json_answer(200, &json!(created("POST issues/7/comments"))),
            path => {
                let tag = path.strip_prefix("releases/tags/").unwrap().replace("%40", "@");
                let releases = created("POST releases");
                let found = releases.iter().find(|release| release["tag_name"] == *tag);
                found.map_or(missing, |release| json_answer(200, release))
            }
        }
    }

    fn change_github(&self, change: String, body: &[u8]) -> Answer {
        let body = serde_json::from_slice(body).unwrap();
        let answer = json_answer(200, &to_github_answer(&change, &body));
        self.state.lock().unwrap().changes.push((change, body));
        answer
    }
}

const GITHUB: &str = "https://github.example/demo";

/// What GitHub says about something it created or changed. Only has the fields that GitHub always
/// gives.
fn to_github_answer(change: &str, body: &Value) -> Value {
    if change.contains("comments") {
        let mut user = json!({
            "login": "polymo", "id": 1, "node_id": "U_1", "gravatar_id": "", "type": "Bot", "site_admin": false,
        });
        for url in [
            "avatar",
            "html",
            "followers",
            "following",
            "gists",
            "starred",
            "subscriptions",
            "organizations",
            "repos",
            "events",
            "received_events",
        ] {
            user[format!("{url}_url")] = json!(GITHUB);
        }
        user["url"] = json!(GITHUB);
        json!({
            "id": 3, "node_id": "IC_3", "url": GITHUB, "html_url": GITHUB, "user": user,
            "created_at": "2026-01-01T00:00:00Z", "body": body["body"],
        })
    } else if change.contains("releases") {
        json!({
            "id": 3, "node_id": "RE_3", "url": GITHUB, "html_url": GITHUB, "assets_url": GITHUB,
            "upload_url": GITHUB, "target_commitish": "main", "draft": false, "prerelease": false,
            "assets": [], "tag_name": body["tag_name"], "body": body["body"],
        })
    } else {
        json!({
            "id": 3, "number": 7, "url": GITHUB, "html_url": "https://github.example/pull/7",
            "head": { "ref": "polymo/release", "sha": "1" }, "base": { "ref": "main", "sha": "2" },
        })
    }
}

fn to_hash(content: &[u8]) -> String {
    use std::fmt::Write;
    Sha256::digest(content).iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").unwrap();
        text
    })
}
