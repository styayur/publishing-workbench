use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};
const EXE: &str = env!("CARGO_BIN_EXE_workbench-agent");
fn invoke(config: &Path, tool: &str, args: Value) -> Value {
    let r = Command::new(EXE)
        .env("WORKBENCH_AGENT", config)
        .args([tool, &args.to_string()])
        .output()
        .unwrap();
    serde_json::from_slice(&r.stdout).unwrap()
}
#[test]
fn draft_lifecycle() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path();
    let a = base.join("a");
    let b = base.join("b");
    fs::create_dir_all(a.join("drafts/posts")).unwrap();
    fs::create_dir(&b).unwrap();
    fs::write(a.join("x.md"), "shared [ref](y.md)").unwrap();
    fs::write(a.join("y.md"), "hello").unwrap();
    fs::write(b.join("two.mdx"), "shared").unwrap();
    fs::write(b.join("private.md"), "---\nstatus: private\n---\nshared").unwrap();
    let cfg = base.join("agent.json");
    fs::write(&cfg, json!({"sources":{"a":a,"b":b}}).to_string()).unwrap();
    std::env::set_var("WORKBENCH_AGENT", &cfg);
    let call = |name, input| invoke(&cfg, name, input);
    let approve = |args| publishing_workbench::agent::run("approve", args, true).unwrap();
    let hits = call("search_assets", json!({"query":"shared"}));
    assert_eq!(hits.as_array().unwrap().len(), 2);
    let asset = hits
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["source_id"] == "a")
        .unwrap();
    assert_eq!(asset["source_id"], "a");
    fs::rename(a.join("x.md"), a.join("moved.md")).unwrap();
    let data = call("read_asset", json!({"asset_id":asset["asset_id"]}));
    assert_eq!(data["asset"]["path"], "moved.md");
    assert_eq!(data["asset"]["article_id"], asset["article_id"]);
    fs::write(
        a.join("moved.md"),
        "---\ntags: [test]\n---\n身体 perception",
    )
    .unwrap();
    let hits = call(
        "search_assets",
        json!({"query":"身体","limit":"1","tag":"test","kind":"markdown","source_id":"a"}),
    );
    assert_eq!(hits[0]["article_id"], asset["article_id"]);
    assert_eq!(
        call("search_assets", json!({"query":"perception","offset":"1"})),
        json!([])
    );
    fs::copy(a.join("moved.md"), a.join("copy.md")).unwrap();
    let copies = call("search_assets", json!({"query":"perception"}));
    assert_eq!(copies.as_array().unwrap().len(), 2);
    assert_ne!(copies[0]["article_id"], copies[1]["article_id"]);
    fs::rename(a.join("moved.md"), a.join("changed.md")).unwrap();
    fs::write(a.join("changed.md"), "Moved and edited").unwrap();
    let changed = call("search_assets", json!({"query":"Moved and edited"}));
    let item = &changed[0];
    assert_ne!(item["article_id"], asset["article_id"]);
    let selection = json!({"asset_id":item["asset_id"],"previous":item["article_id"],"version":item["version"],"article_id":asset["article_id"]});
    assert_eq!(
        call("link_article", selection.clone())["error"]["code"],
        "denied"
    );
    let choices = publishing_workbench::agent::run("identity_choices", json!({}), true).unwrap();
    assert!(choices
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["missing"] == true && c["article_id"] == asset["article_id"]));
    let linked = publishing_workbench::agent::run("link_article", selection.clone(), true).unwrap();
    assert_eq!(linked["article_id"], asset["article_id"]);
    assert_eq!(
        publishing_workbench::agent::run("link_article", selection, true),
        Err("conflict")
    );
    let path = "drafts/posts/demo.md";
    let body="---\nstatus: draft\ntitle: Demo\nslug: demo\ndate: 2026-01-01\ndescription: Example\ntags: []\n---\nCanary\n";
    let propose = |version: &str, text: &str| {
        call(
            "propose_changes",
            json!({"source_id":"a","path":path,"body":text,"version":version}),
        )
    };
    let new = propose("new", body);
    assert!(new["diff"].as_str().unwrap().contains("+Canary"));
    let id = json!({"plan_id":new["plan_id"]});
    assert_eq!(
        call("execute_plan", id.clone())["error"]["code"],
        "approval_required"
    );
    assert_eq!(call("approve", id.clone())["error"]["code"], "denied");
    assert_eq!(approve(id.clone())["state"], "approved");
    let db = rusqlite::Connection::open(cfg.with_extension("agent.sqlite3")).unwrap();
    db.execute("UPDATE plans SET state='writing'", []).unwrap();
    assert_eq!(call("resume_job", id.clone())["state"], "completed");
    assert_eq!(fs::read_to_string(a.join(path)).unwrap(), body);
    assert_eq!(
        call("resume_job", id.clone())["error"]["code"],
        "approval_required"
    );
    assert_eq!(
        call("publication_source", id.clone())["error"]["code"],
        "denied"
    );
    let reviewed =
        publishing_workbench::agent::run("publication_source", id.clone(), true).unwrap();
    assert_eq!(reviewed["content"]["body"], "Canary\n");
    db.execute(
        "UPDATE plans SET state='writing' WHERE id=?",
        [id["plan_id"].as_str().unwrap()],
    )
    .unwrap();
    assert_eq!(call("resume_job", id.clone())["state"], "completed");
    fs::write(&cfg, json!({"sources":{"b":b}}).to_string()).unwrap();
    assert_eq!(call("inspect_plan", id.clone())["error"]["code"], "denied");
    assert_eq!(
        call("read_asset", json!({"asset_id":asset["asset_id"]}))["error"]["code"],
        "not_found"
    );
    assert_eq!(
        publishing_workbench::agent::run("review_queue", json!({}), true).unwrap(),
        json!([])
    );
    fs::write(&cfg, json!({"sources":{"a":a,"b":b}}).to_string()).unwrap();
    assert_eq!(
        publishing_workbench::agent::run("review_queue", json!({}), true).unwrap()[0]["path"],
        path
    );
    let version = publishing_workbench::storage::hash(body.as_bytes());
    let hidden = json!({"plan_id":propose(&version,&format!("{body}hidden"))["plan_id"]});
    fs::write(
        a.join(path),
        body.replace("status: draft", "status: private"),
    )
    .unwrap();
    for tool in ["inspect_plan", "get_job_status"] {
        for args in [&hidden, &id] {
            assert_eq!(call(tool, args.clone()), json!({"error":{"code":"denied"}}));
        }
    }
    assert_eq!(
        publishing_workbench::agent::run("approve", hidden.clone(), true),
        Err("denied")
    );
    fs::remove_file(a.join(path)).unwrap();
    assert_eq!(call("inspect_plan", hidden)["error"]["code"], "denied");
    assert_eq!(call("inspect_plan", id)["error"]["code"], "denied");
    fs::write(a.join(path), body).unwrap();
    let stale = json!({"plan_id":propose(&version,&format!("{body}expired"))["plan_id"]});
    approve(stale.clone());
    db.execute("UPDATE draft_grants SET expires=0", []).unwrap();
    assert_eq!(
        call("execute_plan", stale)["error"]["code"],
        "approval_expired"
    );
    let mut plans = vec![];
    for suffix in ["first", "second"] {
        let p = propose(&version, &format!("{body}{suffix}"));
        let args = json!({"plan_id":p["plan_id"]});
        assert_eq!(approve(args.clone())["state"], "approved");
        plans.push(args);
    }
    assert_eq!(call("execute_plan", plans[0].clone())["state"], "completed");
    assert_eq!(
        call("execute_plan", plans[1].clone())["error"]["code"],
        "conflict"
    );
    let mdx = "drafts/posts/example.mdx";
    let original = body
        .replace("slug: demo", "slug: example")
        .replace("Canary", "<Card />\n\n~~~\n{code}\n~~~")
        .replace('\n', "\r\n");
    let edit = original.replace("description: Example", "description: \"Edited\"");
    let change = |text: &str, version: &str| {
        call(
            "propose_changes",
            json!({"source_id":"a","path":mdx,"body":text,"version":version}),
        )
    };
    assert!(change(&edit, "new").get("error").is_some());
    fs::write(a.join(mdx), &original).unwrap();
    let base_hash = publishing_workbench::storage::hash(original.as_bytes());
    assert_eq!(
        change(&edit.replace("Card", "Other"), &base_hash)["error"]["code"],
        "mdx_description_only"
    );
    let approved = json!({"plan_id":change(&edit,&base_hash)["plan_id"]});
    approve(approved.clone());
    assert_eq!(call("execute_plan", approved)["state"], "completed");
    assert_eq!(fs::read_to_string(a.join(mdx)).unwrap(), edit);
    for tool in ["delete", "publish"] {
        assert_eq!(call(tool, json!({}))["error"]["code"], "denied");
    }
    for path in [
        "../escape.md",
        "drafts/posts/../demo.md",
        "published/posts/demo.md",
    ] {
        assert!(
            call("validate_publication", json!({"path":path,"body":body}))
                .get("error")
                .is_some()
        );
    }
}
#[test]
fn filtered_connector() {
    let temp = tempfile::tempdir().unwrap();
    let cfg = temp.path().join("client.json");
    fs::write(&cfg,json!({"sources":{},"connections":{"mock":{"program":EXE,"args":["serve"],"allow":["list_assets"]},"broken":{"program":EXE,"args":["exit"],"allow":[]}}}).to_string()).unwrap();
    assert_eq!(
        invoke(&cfg, "external", json!({"namespace":"mock"})),
        json!(["mock.list_assets"])
    );
    assert_eq!(
        invoke(
            &cfg,
            "external",
            json!({"namespace":"mock","tool":"mock.execute_plan"})
        )["error"]["code"],
        "denied"
    );
    assert_eq!(
        invoke(&cfg, "external", json!({"namespace":"broken"}))["error"]["code"],
        "disconnected"
    );
}

#[test]
fn legacy_journal_is_preserved() {
    let temp = tempfile::tempdir().unwrap();
    let journal = temp.path().join("workbench.sqlite3");
    let cfg = temp.path().join("workbench.json");
    fs::write(&cfg, r#"{"sources":{}}"#).unwrap();
    let db = rusqlite::Connection::open(&journal).unwrap();
    db.execute_batch(include_str!("../storage/001.sql"))
        .unwrap();
    db.execute_batch("PRAGMA user_version=1; INSERT INTO remote_mappings VALUES('article','git','demo.md',NULL,'sha','draft');").unwrap();
    drop(db);
    let original = fs::read(&journal).unwrap();
    assert_eq!(invoke(&cfg, "list_assets", json!({})), json!([]));
    assert_eq!(fs::read(&journal).unwrap(), original);
    let store = publishing_workbench::storage::Store::open(journal).unwrap();
    assert_eq!(
        store.mapping("article", "git").unwrap().unwrap().remote_id,
        "demo.md"
    );
}
