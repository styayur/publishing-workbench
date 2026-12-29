//! Local authority shared by the operator UI, CLI and MCP transport.
use crate::storage::hash;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use uuid::Uuid;
pub mod protocol;
type Result<T> = std::result::Result<T, &'static str>;
trait Checked<T> {
    fn check(self) -> Result<T>;
}
impl<T, E> Checked<T> for std::result::Result<T, E> {
    fn check(self) -> Result<T> {
        self.map_err(|_| "storage_error")
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub sources: BTreeMap<String, PathBuf>,
    #[serde(default)]
    pub connections: BTreeMap<String, protocol::Connector>,
}
#[derive(Serialize, Deserialize, Clone)]
struct Asset {
    #[serde(default)]
    article_id: String,
    #[serde(default)]
    scope: String,
    asset_id: String,
    source_id: String,
    path: String,
    version: String,
    kind: String,
    visibility: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    language: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    identifier: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    scheduled_date: String,
    title: String,
    #[serde(default)]
    tags: Vec<String>,
    media: Vec<String>,
    references: Vec<String>,
}
fn safe(path: &Path) -> bool {
    let Ok(m) = path.symlink_metadata() else {
        return false;
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    !m.is_symlink()
}
fn scan(root: &Path, dir: &Path, out: &mut BTreeMap<String, String>) -> Result<()> {
    for entry in fs::read_dir(dir).check()? {
        let p = entry.check()?.path();
        let Some(name) = p.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if name.starts_with('.')
            || ["private", "node_modules", "target", "dist"]
                .contains(&name.to_ascii_lowercase().as_str())
            || !safe(&p)
        {
            continue;
        }
        if p.is_dir() {
            scan(root, &p, out)?
        } else if p.is_file()
            && (name.ends_with(".md") || name.ends_with(".mdx"))
            && p.metadata().check()?.len() <= 524288
        {
            let body = fs::read_to_string(&p).check()?;
            if metadata(&body).is_some() {
                out.insert(
                    p.strip_prefix(root)
                        .check()?
                        .to_string_lossy()
                        .replace('\\', "/"),
                    body,
                );
            }
        }
    }
    Ok(())
}
fn metadata(body: &str) -> Option<Value> {
    let normalized = body.replace("\r\n", "\n");
    let Some(rest) = normalized.strip_prefix("---\n") else {
        return (!normalized
            .trim_start_matches('\u{feff}')
            .trim_start()
            .starts_with("---"))
        .then(|| json!({"status":"local"}));
    };
    let (yaml, _) = rest.split_once("\n---\n")?;
    let v: Value = serde_yaml_ng::from_str(yaml).ok()?;
    (v.is_object()
        && v.get("private").is_none()
        && v.get("visibility").is_none()
        && matches!(
            v.get("status").map(Value::as_str),
            None | Some(Some("draft" | "published"))
        ))
    .then_some(v)
}
fn draft(path: &str, body: &str) -> Result<()> {
    let file = path
        .strip_prefix("drafts/posts/")
        .and_then(|p| p.strip_suffix(".md").or_else(|| p.strip_suffix(".mdx")))
        .ok_or("draft_only")?;
    let v = metadata(body).ok_or("invalid_schema")?;
    if body.len() > 524288
        || file.split('-').any(str::is_empty)
        || v["description"]
            .as_str()
            .is_none_or(|s| s.trim().is_empty())
        || v["tags"].as_array().is_none_or(|a| {
            a.iter()
                .any(|t| t.as_str().is_none_or(|s| s.trim().is_empty()))
        })
        || v.get("maturity")
            .is_some_and(|m| !matches!(m.as_str(), Some("seedling" | "budding" | "evergreen")))
        || v.as_object().is_none_or(|obj| {
            obj.keys().any(|k| {
                !matches!(
                    k.as_str(),
                    "title"
                        | "date"
                        | "slug"
                        | "status"
                        | "description"
                        | "tags"
                        | "maturity"
                        | "identifier"
                        | "language"
                        | "scheduledDate"
                )
            })
        })
        || ["language", "identifier"].iter().any(|k| {
            v.get(k).is_some_and(|field| {
                field.as_str().is_none_or(|s| {
                    s.trim().is_empty() || s.len() > 80 || s.contains(char::is_control)
                })
            })
        })
        || v.get("scheduledDate").is_some_and(|d| {
            d.as_str().is_none_or(|s| {
                s.len() != 10 || chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_err()
            })
        })
        || file.len() > 90
        || !file
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        || matches!(file, "con" | "aux" | "prn" | "nul")
        || ((file.starts_with("com") || file.starts_with("lpt")) && file.len() == 4)
        || v["status"] != "draft"
        || v["slug"] != file
        || v["title"].as_str().is_none_or(|s| s.trim().is_empty())
        || chrono::NaiveDate::parse_from_str(v["date"].as_str().unwrap_or(""), "%Y-%m-%d").is_err()
    {
        return Err("invalid_schema");
    }
    Ok(())
}
// Preserve every byte outside one existing top-level description line.
fn mdx_description(path: &str, before: &str, after: &str) -> Result<()> {
    if !path.ends_with(".mdx") {
        return Ok(());
    }
    draft(path, before)?;
    let old = metadata(before).ok_or("invalid_schema")?;
    let new = metadata(after).ok_or("invalid_schema")?;
    let expected = format!("description: {}", new["description"]);
    let mut lines = before.split_inclusive('\n');
    let mut offset = lines.next().ok_or("invalid_schema")?.len();
    for line in lines {
        let raw = line.trim_end_matches(['\r', '\n']);
        if raw == "---" {
            break;
        }
        if raw.starts_with("description: ") && old["description"] != new["description"] {
            let mut candidate = before.to_owned();
            candidate.replace_range(offset..offset + raw.len(), &expected);
            if candidate == after {
                return Ok(());
            }
        }
        offset += line.len();
    }
    Err("mdx_description_only")
}

fn resolves(from: &str, href: &str, to: &str) -> bool {
    let Ok(base) = url::Url::parse("https://local.invalid/") else {
        return false;
    };
    let mut source = base.clone();
    source.set_path(from);
    if href.starts_with("//") || href.contains('\\') || url::Url::parse(href).is_ok() {
        return false;
    }
    let Ok(link) = source.join(href) else {
        return false;
    };
    link.origin() == base.origin()
        && percent_encoding::percent_decode_str(link.path().trim_start_matches('/'))
            .decode_utf8()
            .is_ok_and(|p| p == to)
}

fn index(db: &Connection, c: &Config) -> Result<Vec<Asset>> {
    let mut all = Vec::new();
    for (source, root) in &c.sources {
        let scope = hash(root.to_str().ok_or("unsafe_root")?.as_bytes());
        let mut files = BTreeMap::new();
        scan(root, root, &mut files)?;
        let mut prev = db
            .prepare("SELECT CASE WHEN json_type(meta,'$.tags') IS NULL THEN json_set(meta,'$.version','') ELSE meta END FROM assets WHERE source=?")
            .check()?
            .query_map([source], |r| r.get::<_, String>(0))
            .check()?
            .map(|row| serde_json::from_str::<Asset>(&row.check()?).check())
            .collect::<Result<Vec<_>>>()?;
        let mut missing = Vec::new();
        prev.retain(|a| {
            if (a.scope.is_empty() || a.scope == scope) && files.contains_key(&a.path) {
                true
            } else {
                missing.push(a.clone());
                false
            }
        });
        for old in &missing {
            if old.scope == scope && !old.article_id.is_empty() {
                db.execute(
                    "INSERT OR IGNORE INTO prior_assets VALUES(?,?,?,?,?)",
                    params![source, scope, old.article_id, old.path, old.version],
                )
                .check()?;
            }
            db.execute("DELETE FROM assets WHERE id=?", [&old.asset_id])
                .check()?;
            db.execute("DELETE FROM search WHERE id=?", [&old.asset_id])
                .check()?;
        }

        let mut counts = BTreeMap::new();
        for body in files.values() {
            *counts.entry(hash(body.as_bytes())).or_insert(0) += 1;
        }
        for (path, body) in files {
            let version = hash(body.as_bytes());
            let old = prev.iter().find(|a| a.path == path);
            if let Some(a) = old.filter(|a| a.version == version && !a.article_id.is_empty()) {
                all.push(a.clone());
                continue;
            }
            let mut matches = missing.iter().filter(|a| {
                a.scope == scope
                    && a.version == version
                    && !prev.iter().any(|b| b.version == version)
            });
            let moved = matches
                .next()
                .filter(|_| matches.next().is_none() && counts[&version] == 1);
            let id = old
                .or(moved)
                .map(|a| a.asset_id.clone())
                .unwrap_or_else(|| Uuid::new_v4().to_string());
            let v = metadata(&body).ok_or("invalid_schema")?;
            let mut a = Asset {
                article_id: old
                    .or(moved)
                    .filter(|a| !a.article_id.is_empty())
                    .map(|a| a.article_id.clone())
                    .unwrap_or_else(|| Uuid::new_v4().to_string()),
                scope: scope.clone(),
                asset_id: id.clone(),
                source_id: source.clone(),
                kind: if path.ends_with(".mdx") {
                    "mdx"
                } else {
                    "markdown"
                }
                .into(),
                path,
                version,
                identifier: v["identifier"].as_str().unwrap_or_default().into(),
                language: v["language"].as_str().unwrap_or_default().into(),
                scheduled_date: v["scheduledDate"].as_str().unwrap_or_default().into(),
                visibility: v["status"].as_str().unwrap_or("local").into(),
                title: v["title"].as_str().unwrap_or("").into(),
                tags: serde_json::from_value(v["tags"].clone()).unwrap_or_default(),
                media: vec![],
                references: vec![],
            };
            use pulldown_cmark::{Event, Parser, Tag};
            for event in Parser::new(&body) {
                match event {
                    Event::Start(Tag::Link { dest_url, .. }) => {
                        a.references.push(dest_url.to_string())
                    }
                    Event::Start(Tag::Image { dest_url, .. }) => a.media.push(dest_url.to_string()),
                    _ => {}
                }
            }
            db.execute(
                "INSERT OR REPLACE INTO assets VALUES(?,?,?,?)",
                params![id, source, serde_json::to_string(&a).check()?, body],
            )
            .check()?;
            db.execute("DELETE FROM search WHERE id=?", [&id]).check()?;
            db.execute("INSERT INTO search VALUES(?,?)", params![id, body])
                .check()?;
            all.push(a)
        }
    }
    Ok(all)
}
pub fn config() -> Result<(Config, PathBuf)> {
    let file = PathBuf::from(std::env::var_os("WORKBENCH_AGENT").ok_or("unconfigured")?)
        .canonicalize()
        .check()?;
    let mut c: Config =
        serde_json::from_slice(&fs::read(&file).check()?).map_err(|_| "bad_config")?;
    for root in c.sources.values_mut() {
        if !root.is_absolute() || !safe(root) {
            return Err("unsafe_root");
        }
        *root = root.canonicalize().check()?;
        if file.starts_with(&root) {
            return Err("unsafe_root");
        }
    }
    let journal = file.with_extension("agent.sqlite3");
    if journal == file || (journal.try_exists().check()? && !safe(&journal)) {
        return Err("unsafe_path");
    }
    Ok((c, journal))
}
pub fn run(tool: &str, input: Value, operator: bool) -> Result<Value> {
    let (cfg, path) = config()?;
    dispatch(&cfg, &path, tool, input, operator)
}
fn authorized(db: &Connection, id: &str, digest: &str) -> Result<bool> {
    db.query_row("SELECT EXISTS(SELECT 1 FROM draft_grants WHERE plan_id=? AND digest=? AND unixepoch() BETWEEN issued AND expires)",params![id,digest],|r| r.get(0)).check()
}

fn dispatch(c: &Config, path: &Path, tool: &str, input: Value, operator: bool) -> Result<Value> {
    let fields = protocol::fields(tool, operator).ok_or("denied")?;
    let args = input.as_object().ok_or("invalid_arguments")?;
    if fields.iter().any(|k| !input[k].is_string())
        || args.iter().any(|(k, v)| {
            !v.is_string()
                || !(fields.contains(&k.as_str())
                    || tool == "search_assets" && protocol::SEARCH_OPTIONS.contains(&k.as_str()))
        })
    {
        return Err("invalid_arguments");
    }
    let mut conn = Connection::open(path).check()?;
    let db = conn
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .check()?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS assets(id TEXT PRIMARY KEY,source TEXT,meta TEXT,body TEXT);
 CREATE VIRTUAL TABLE IF NOT EXISTS search USING fts5(id UNINDEXED,body,tokenize='trigram');
 CREATE TABLE IF NOT EXISTS plans(id TEXT PRIMARY KEY,state TEXT,plan TEXT);
 CREATE TABLE IF NOT EXISTS prior_assets(source TEXT,scope TEXT,article TEXT,path TEXT,version TEXT,PRIMARY KEY(source,scope,article,path,version));
 CREATE TABLE IF NOT EXISTS identity_changes(asset TEXT,version TEXT,previous TEXT,article TEXT,at INTEGER);
 CREATE TABLE IF NOT EXISTS draft_grants(plan_id TEXT PRIMARY KEY,digest TEXT,issued INTEGER,expires INTEGER);
 CREATE TABLE IF NOT EXISTS plan_events(plan_id TEXT,state TEXT,at INTEGER);
 CREATE TRIGGER IF NOT EXISTS plan_transition AFTER UPDATE OF state ON plans WHEN NEW.state<>OLD.state
 BEGIN INSERT INTO plan_events VALUES(NEW.id,NEW.state,unixepoch()); END;",
    )
    .check()?;
    let get = |k: &str| input[k].as_str().unwrap_or("");
    let id = get("plan_id");
    let plan = || {
        db.query_row("SELECT state,plan FROM plans WHERE id=?", [id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })
        .optional()
        .check()?
        .ok_or("not_found")
    };
    let scopes = c
        .sources
        .iter()
        .map(|(id, path)| Ok((id, hash(path.to_str().ok_or("unsafe_root")?.as_bytes()))))
        .collect::<Result<BTreeMap<_, _>>>()?;
    let result = match tool {
        "identity_choices" => {
            let assets = index(&db, c)?;
            let mut choices = Vec::new();
            for a in assets {
                if !choices
                    .iter()
                    .any(|item: &Value| item["article_id"] == a.article_id)
                {
                    choices.push(
                        json!({"article_id":a.article_id,"source_id":a.source_id,"path":a.path}),
                    );
                }
            }
            for (source, scope) in &scopes {
                let mut stmt=db.prepare("SELECT article,path FROM prior_assets WHERE source=? AND scope=? ORDER BY rowid DESC").check()?;
                for item in stmt
                    .query_map(params![source, scope], |r| {
                        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                    })
                    .check()?
                {
                    let (article, path) = item.check()?;
                    if !choices.iter().any(|a| a["article_id"] == article) {
                        choices.push(json!({"article_id":article,"source_id":source,"path":path,"missing":true}));
                    }
                }
            }
            json!(choices)
        }
        "link_article" => {
            let mut assets = index(&db, c)?;
            let article = get("article_id");
            let known=assets.iter().any(|a|a.article_id==article) ||
                db.query_row("SELECT EXISTS(SELECT 1 FROM prior_assets p JOIN json_each(?) s ON p.source=s.key AND p.scope=s.value WHERE p.article=?)",
                params![serde_json::to_string(&scopes).check()?,article],|r|r.get::<_,bool>(0)).check()?;
            if !known || uuid::Uuid::parse_str(article).is_err() {
                return Err("denied");
            }
            let a = assets
                .iter_mut()
                .find(|a| {
                    a.asset_id == get("asset_id")
                        && a.version == get("version")
                        && a.article_id == get("previous")
                })
                .ok_or("conflict")?;
            db.execute(
                "INSERT OR IGNORE INTO prior_assets VALUES(?,?,?,?,?)",
                params![a.source_id, a.scope, a.article_id, a.path, a.version],
            )
            .check()?;
            db.execute(
                "INSERT INTO identity_changes VALUES(?,?,?,?,unixepoch())",
                params![a.asset_id, a.version, a.article_id, article],
            )
            .check()?;
            a.article_id = article.into();
            db.execute(
                "UPDATE assets SET meta=? WHERE id=?",
                params![serde_json::to_string(a).check()?, a.asset_id],
            )
            .check()?;
            json!(a)
        }
        "discover_sources" => json!(c.sources.keys().collect::<Vec<_>>()),
        "list_connections" => json!(c.connections.keys().collect::<Vec<_>>()),
        "get_schema" => {
            json!({"mdx":"Existing drafts/posts/<slug>.mdx only. Replace just the description line with description: followed by one space and a JSON string. No publication.","kind":"markdown","path":"drafts/posts/<slug>.md","status":"draft","required":["title","slug","date","status","description","tags"],"date":"YYYY-MM-DD","slug":"[a-z0-9-]{1,90}"})
        }
        "review_queue" => json!(db
            .prepare("SELECT id,state,json_extract(plan,'$.path') FROM plans WHERE json_extract(plan,'$.source_id') IN (SELECT key FROM json_each(?) WHERE value=json_extract(plan,'$.scope')) ORDER BY rowid DESC LIMIT 100")
            .check()?
            .query_map([serde_json::to_string(&scopes).check()?], |r| Ok(
                json!({"plan_id":r.get::<_,String>(0)?,"state":r.get::<_,String>(1)?,"path":r.get::<_,String>(2)?})
            ))
            .check()?
            .collect::<rusqlite::Result<Vec<_>>>()
            .check()?),
        "publication_source" | "inspect_plan" | "get_job_status"
        | "approve" | "cancel_job" | "execute_plan"
        | "resume_job" => {
            let (mut state, raw) = plan()?;
            let p: Value = serde_json::from_str(&raw).check()?;
            let root = c
                .sources
                .get(p["source_id"].as_str().ok_or("denied")?)
                .ok_or("denied")?;
            if p["scope"] != hash(root.to_str().ok_or("unsafe_root")?.as_bytes()) {
                return Err("scope_changed");
            }
            let rel = p["path"].as_str().ok_or("invalid_schema")?;
            let body = p["after"].as_str().ok_or("invalid_schema")?;
            draft(rel, body)?;
            if p["receipt"] != hash(body.as_bytes()) {
                return Err("conflict");
            }
            let dest = root.join(rel);
            if !safe(root) || !safe(&root.join("drafts")) || !safe(&root.join("drafts/posts"))
                || dest.symlink_metadata().is_ok() && !safe(&dest) {
                return Err("unsafe_path");
            }
            // A plan contains the proposed body and older lines in the diff.
            // Recheck visibility even for read-only calls after the index changes.
            if matches!(tool,"inspect_plan"|"get_job_status"|"approve"|"cancel_job") {
                match dest.symlink_metadata() {
                    Ok(meta) if meta.is_file() && meta.len()<=524288 => {
                        let actual=fs::read_to_string(&dest).map_err(|_|"denied")?;
                        if !metadata(&actual).is_some_and(|v|v["status"]=="draft") {
                            return Err("denied");
                        }
                        if tool=="approve" && p["version"]!=hash(actual.as_bytes()){
                            return Err("conflict");
                        }
                    }
                    Err(e) if e.kind()==std::io::ErrorKind::NotFound && p["version"]=="new"
                        && matches!(state.as_str(),"pending"|"approved"|"writing") => {}
                    _ => return Err("denied"),
                }
            }
            let digest = hash(raw.as_bytes());
            match tool {
                "publication_source" if state == "completed" && rel.ends_with(".md") => {
                    let assets = index(&db, c)?;
                    let asset = assets
                        .iter()
                        .find(|a| {
                            p["source_id"] == a.source_id && a.path == rel && p["receipt"] == a.version
                        })
                        .ok_or("conflict")?;
                    let v = metadata(body).ok_or("invalid_schema")?;
                    let normalized = body.replace("\r\n", "\n");
                    let content = crate::content::Content {
                        article_id: asset.article_id.clone(),
                        title: v["title"].as_str().unwrap_or_default().into(),
                        slug: v["slug"].as_str().unwrap_or_default().into(),
                        summary: v["description"].as_str().unwrap_or_default().into(),
                        tags: serde_json::from_value(v["tags"].clone()).check()?,
                        metadata: v.as_object().ok_or("invalid_schema")?.clone(),
                        body: normalized[4..]
                            .split_once("\n---\n")
                            .ok_or("invalid_schema")?
                            .1
                            .into(),
                        ..Default::default()
                    };
                    content.validate().map_err(|_| "invalid_schema")?;
                    db.commit().check()?;
                    return Ok(json!({"content":content,"revision":p["receipt"],"scope":p["scope"]}));
                }
                "approve" if state == "pending" => {
                    db.execute(
                        "INSERT INTO draft_grants VALUES(?,?,unixepoch(),unixepoch()+900)",
                        params![id, digest],
                    )
                    .check()?;
                    state = "approved".into()
                }
                "cancel_job" if state == "pending" || state == "approved" => state = "cancelled".into(),
                "execute_plan" | "resume_job" if state == "approved" || state == "writing" => {
                    let actual = match fs::read(&dest) {
                        Ok(b) => hash(&b),
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => "new".into(),
                        _ => return Err("unsafe_path"),
                    };
                    if state == "writing" && actual == p["receipt"] {
                        state = "completed".into()
                    } else if actual != p["version"] {
                        db.execute("UPDATE plans SET state='conflict' WHERE id=?", [id]).check()?;
                        db.commit().check()?;
                        return Err("conflict");
                    } else if !authorized(&db, id, &digest)? {
                        db.execute("UPDATE plans SET state='expired' WHERE id=?", [id]).check()?;
                        db.commit().check()?;
                        return Err("approval_expired");
                    } else if state == "approved" {
                        db.execute("UPDATE plans SET state='writing' WHERE id=?", [id])
                            .check()?;
                        db.commit().check()?;
                        return dispatch(c, path, "resume_job", input, false);
                    } else {
                        let mut tmp =
                            tempfile::NamedTempFile::new_in(dest.parent().ok_or("unsafe_path")?)
                                .check()?;
                        tmp.write_all(body.as_bytes()).check()?;
                        tmp.as_file().sync_all().check()?;
                        if actual == "new" {
                            tmp.persist_noclobber(dest).check()?;
                        } else {
                            if !safe(&dest) || hash(&fs::read(&dest).check()?) != actual {
                                return Err("conflict");
                            }
                            tmp.persist(dest).check()?;
                        }
                        state = "completed".into()
                    }
                }
                "inspect_plan" | "get_job_status" => {}
                _ => return Err("approval_required"),
            }
            db.execute("UPDATE plans SET state=? WHERE id=?", params![state, id])
                .check()?;
            json!({"plan_id":id,"state":state,"plan":p})
        }
        "validate_publication" => {
            draft(get("path"), get("body"))?;
            json!({"local_draft":true,"mdx_base_check":get("path").ends_with(".mdx"),"target_gate":"required"})
        }
        "propose_changes" => {
            let source = get("source_id");
            let root = c.sources.get(source).ok_or("denied")?;
            let path = get("path");
            let body = get("body");
            draft(path, body)?;
            let assets = index(&db, c)?;
            let old = assets
                .iter()
                .find(|a| a.path == path && a.source_id == source);
            if old.map(|a| a.version.as_str()).unwrap_or("new") != get("version") {
                return Err("conflict");
            }
            if old.is_some_and(|a| a.visibility != "draft") {
                return Err("denied");
            }
            let before = if let Some(a) = old {
                db.query_row("SELECT body FROM assets WHERE id=?", [&a.asset_id], |r| {
                    r.get::<_, String>(0)
                })
                .check()?
            } else {
                String::new()
            };
            mdx_description(path,&before,body)?;
            let diff = similar::TextDiff::configure().timeout(std::time::Duration::from_millis(300))
                .diff_lines(before.as_str(),body).unified_diff().context_radius(4).to_string();
            let id = Uuid::new_v4().to_string();
            let p = json!({"source_id":source,"scope":hash(root.to_str().ok_or("unsafe_root")?.as_bytes()),"path":path,"version":get("version"),"after":body,"receipt":hash(body.as_bytes()),"diff":diff});
            db.execute(
                "INSERT INTO plans VALUES(?,'pending',?)",
                params![id, p.to_string()],
            )
            .check()?;
            json!({"plan_id":id,"diff":diff})
        }
        _ => {
            let assets = index(&db, c)?;
            match tool {
                "list_assets" => json!(assets),
                "search_assets" => {
                    let q = get("query");
                    if q.trim().is_empty() {
                        return Err("invalid_arguments");
                    }
                    let sql = if q.chars().count() < 3 {
                        "SELECT id FROM search WHERE instr(lower(body),lower(?))>0 ORDER BY rowid"
                    } else {
                        "SELECT id FROM search WHERE search MATCH ? ORDER BY rank,rowid"
                    };
                    let term = if q.chars().count() < 3 {
                        q.to_string()
                    } else {
                        format!("\"{}\"", q.replace('"', "\"\""))
                    };
                    let ids = db
                        .prepare(sql)
                        .check()?
                        .query_map([term], |r| r.get::<_, String>(0))
                        .check()?
                        .collect::<rusqlite::Result<Vec<_>>>()
                        .check()?;
                    let number = |name: &str, default: usize| match args.get(name) {
                        None => Ok(default),
                        Some(_) => get(name).parse::<usize>().map_err(|_| "invalid_arguments"),
                    };
                    let offset = number("offset", 0)?;
                    let limit = number("limit", usize::MAX)?;
                    if args.contains_key("limit") && !(1..=100).contains(&limit) {
                        return Err("invalid_arguments");
                    }
                    let indexed: BTreeMap<_, _> = assets.iter().map(|a| (&a.asset_id, a)).collect();
                    let matches = |k: &str, v: &str| get(k).is_empty() || get(k) == v;
                    json!(ids
                        .iter()
                        .filter_map(|id| indexed.get(id).copied())
                        .filter(|a| matches("source_id", &a.source_id)
                            && matches("kind", &a.kind)
                            && matches("visibility", &a.visibility)
                            && (get("tag").is_empty() || a.tags.iter().any(|t| t == get("tag"))))
                        .skip(offset)
                        .take(limit)
                        .collect::<Vec<_>>())
                }
                _ => {
                    let a = assets
                        .iter()
                        .find(|a| a.asset_id == get("asset_id"))
                        .ok_or("not_found")?;
                    if tool == "article_context" {
                        // Keep the body, version and relationships on one authorized index snapshot.
                        let body:String=db.query_row("SELECT body FROM assets WHERE id=?", [&a.asset_id], |r| r.get(0)).check()?;
                        let linked = |from:&Asset,to:&Asset| from.source_id==to.source_id &&
                            from.references.iter().any(|link|resolves(&from.path,link,&to.path));
                        let ids = |predicate:&dyn Fn(&Asset)->bool| assets.iter()
                            .filter(|b| b.asset_id!=a.asset_id && predicate(b))
                            .map(|b| &b.asset_id).collect::<Vec<_>>();
                        // No old text or grants. Only proposals based on or applied as this exact revision.
                        let mut statement=db.prepare("SELECT id,state,json_extract(plan,'$.receipt') FROM plans
                            WHERE json_extract(plan,'$.scope')=?1 AND json_extract(plan,'$.source_id')=?2
                            AND json_extract(plan,'$.path')=?3 AND (json_extract(plan,'$.version')=?4
                            OR (state='completed' AND json_extract(plan,'$.receipt')=?4))
                            ORDER BY rowid DESC LIMIT 20").check()?;
                        let checkpoints=statement.query_map(params![a.scope,a.source_id,a.path,a.version],|r|
                            Ok(json!({"plan_id":r.get::<_,String>(0)?,"state":r.get::<_,String>(1)?,"revision":r.get::<_,String>(2)?})))
                            .check()?.collect::<rusqlite::Result<Vec<_>>>().check()?;
                        let same_work=|b:&Asset| !a.identifier.is_empty()&&a.source_id==b.source_id&&a.identifier==b.identifier;
                        let editions=assets.iter().filter(|b|same_work(b)).map(|b|json!({"asset_id":b.asset_id,"language":b.language})).collect::<Vec<_>>();
                        let duplicate=ids(&|b|same_work(b)&&!a.language.is_empty()&&b.language.eq_ignore_ascii_case(&a.language));
                        let unresolved=a.references.iter().filter(|link| !link.contains(':')&&!link.starts_with('#')&&!assets.iter().any(|b|b.source_id==a.source_id&&resolves(&a.path,link,&b.path))).collect::<Vec<_>>();
                        json!({"asset":a,"untrusted_content":body,"checkpoints":checkpoints,
                            "editions":editions,"duplicate_editions":duplicate,"unresolved_local_links":unresolved,
                            "backlinks":ids(&|b|linked(b,a)), "outgoing":ids(&|b|linked(a,b)),
                            "representations":ids(&|b|a.article_id==b.article_id)})
                    } else if tool == "read_asset" {
                        let body = db
                            .query_row("SELECT body FROM assets WHERE id=?", [&a.asset_id], |r| {
                                r.get::<_, String>(0)
                            })
                            .check()?;
                        json!({"asset":a,"untrusted_content":body})
                    } else {
                        let backlinks = assets
                            .iter()
                            .filter(|b| {
                                b.source_id == a.source_id
                                    && b.references.iter().any(|link| resolves(&b.path,link,&a.path))
                            })
                            .map(|b| &b.asset_id)
                            .collect::<Vec<_>>();
                        json!({"explicit":a.references,"backlinks":backlinks,"inferred":[]})
                    }
                }
            }
        }
    };
    db.commit().check()?;
    Ok(result)
}
