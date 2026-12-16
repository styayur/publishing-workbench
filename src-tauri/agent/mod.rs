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
    asset_id: String,
    source_id: String,
    path: String,
    version: String,
    kind: String,
    visibility: String,
    title: String,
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
        .and_then(|p| p.strip_suffix(".md"))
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
                    "title" | "date" | "slug" | "status" | "description" | "tags" | "maturity"
                )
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
fn index(db: &Connection, c: &Config) -> Result<Vec<Asset>> {
    let mut all = Vec::new();
    let links = regex::Regex::new(r"(!?)\[[^\]]*\]\(([^)\s]+)").check()?;
    for (source, root) in &c.sources {
        let mut files = BTreeMap::new();
        scan(root, root, &mut files)?;
        let mut prev = db
            .prepare("SELECT meta FROM assets WHERE source=?")
            .check()?
            .query_map([source], |r| r.get::<_, String>(0))
            .check()?
            .map(|row| serde_json::from_str::<Asset>(&row.check()?).check())
            .collect::<Result<Vec<_>>>()?;
        let mut missing = Vec::new();
        prev.retain(|a| {
            if files.contains_key(&a.path) {
                true
            } else {
                missing.push(a.clone());
                false
            }
        });
        for old in &missing {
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
            if let Some(a) = old.filter(|a| a.version == version) {
                all.push(a.clone());
                continue;
            }
            let mut matches = missing.iter().filter(|a| a.version == version);
            let moved = matches
                .next()
                .filter(|_| matches.next().is_none() && counts[&version] == 1);
            let id = old
                .or(moved)
                .map(|a| a.asset_id.clone())
                .unwrap_or_else(|| Uuid::new_v4().to_string());
            let v = metadata(&body).ok_or("invalid_schema")?;
            let mut a = Asset {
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
                visibility: v["status"].as_str().unwrap_or("local").into(),
                title: v["title"].as_str().unwrap_or("").into(),
                media: vec![],
                references: vec![],
            };
            for m in links.captures_iter(&body) {
                if &m[1] == "!" {
                    a.media.push(m[2].into())
                } else {
                    a.references.push(m[2].into())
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
fn dispatch(c: &Config, path: &Path, tool: &str, input: Value, operator: bool) -> Result<Value> {
    let fields = protocol::fields(tool, operator).ok_or("denied")?;
    let args = input.as_object().ok_or("invalid_arguments")?;
    if args.len() != fields.len() || fields.iter().any(|k| !input[k].is_string()) {
        return Err("invalid_arguments");
    }
    let mut conn = Connection::open(path).check()?;
    let db = conn
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .check()?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS assets(id TEXT PRIMARY KEY,source TEXT,meta TEXT,body TEXT);
 CREATE VIRTUAL TABLE IF NOT EXISTS search USING fts5(id UNINDEXED,body,tokenize='trigram');
 CREATE TABLE IF NOT EXISTS plans(id TEXT PRIMARY KEY,state TEXT,plan TEXT);",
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
    let result = match tool {
        "discover_sources" => json!(c.sources.keys().collect::<Vec<_>>()),
        "list_connections" => json!(c.connections.keys().collect::<Vec<_>>()),
        "get_schema" => {
            json!({"kind":"markdown","path":"drafts/posts/<slug>.md","status":"draft","required":["title","slug","date","status","description","tags"],"date":"YYYY-MM-DD","slug":"[a-z0-9-]{1,90}"})
        }
        "review_queue" => json!(db
            .prepare("SELECT id,state FROM plans ORDER BY rowid DESC LIMIT 100")
            .check()?
            .query_map([], |r| Ok(
                json!({"plan_id":r.get::<_,String>(0)?,"state":r.get::<_,String>(1)?})
            ))
            .check()?
            .collect::<rusqlite::Result<Vec<_>>>()
            .check()?),
        "inspect_plan" | "get_job_status" | "approve" | "cancel_job" | "execute_plan"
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
            match tool {
                "approve" if state == "pending" => state = "approved".into(),
                "cancel_job" if state == "pending" || state == "approved" => {
                    state = "cancelled".into()
                }
                "execute_plan" | "resume_job" if state == "approved" || state == "writing" => {
                    let dest = root.join(rel);
                    if !safe(root)
                        || !safe(&root.join("drafts"))
                        || !safe(&root.join("drafts/posts"))
                        || dest.symlink_metadata().is_ok() && !safe(&dest)
                    {
                        return Err("unsafe_path");
                    }
                    let actual = match fs::read(&dest) {
                        Ok(b) => hash(&b),
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => "new".into(),
                        _ => return Err("unsafe_path"),
                    };
                    if state == "writing" && actual == p["receipt"] {
                        state = "completed".into()
                    } else if actual != p["version"] {
                        return Err("conflict");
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
            json!({"local_draft":true,"target_gate":"required"})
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
            let diff = before
                .lines()
                .map(|l| format!("-{l}\n"))
                .chain(body.lines().map(|l| format!("+{l}\n")))
                .collect::<String>();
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
                        "SELECT id FROM search WHERE instr(lower(body),lower(?))>0"
                    } else {
                        "SELECT id FROM search WHERE search MATCH ?"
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
                    json!(assets
                        .iter()
                        .filter(|a| ids.contains(&a.asset_id))
                        .collect::<Vec<_>>())
                }
                _ => {
                    let a = assets
                        .iter()
                        .find(|a| a.asset_id == get("asset_id"))
                        .ok_or("not_found")?;
                    if tool == "read_asset" {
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
                                    && b.references.iter().any(|link| {
                                        Path::new(&b.path)
                                            .parent()
                                            .unwrap_or(Path::new(""))
                                            .join(link)
                                            == Path::new(&a.path)
                                    })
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
