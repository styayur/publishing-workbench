use crate::{
    content::Content,
    core::{Config, Error, Result},
    publishing::{reliable::ReliablePublishing, Action, Manifest, Receipt},
    storage::{PublishJob, Store},
    transform::Prepared,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};
use tauri::Manager;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Workspace {
    pub content: Content,
    pub asset_directory: String,
    pub extensions: BTreeMap<String, Config>,
    pub history: Vec<History>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct History {
    pub target: String,
    pub action: Action,
    pub receipt: Option<Receipt>,
    pub error: Option<Error>,
    pub timestamp: u64,
}
struct State {
    reliable: ReliablePublishing,
    store: Arc<Store>,
    workspace: Mutex<Workspace>,
    preview_key: String,
}
impl State {
    fn persist(&self, workspace: &Workspace) -> Result<()> {
        self.store.save_article(&workspace.content)?;
        let raw = serde_json::to_string(workspace)
            .map_err(|_| Error::new("storage", "无法序列化本地状态"))?;
        self.store.set_setting("workspace", &raw)
    }
    fn config(&self, id: &str) -> Result<Config> {
        let manifest = self.reliable.registry.get(id)?.manifest();
        let mut cfg = self
            .workspace
            .lock()
            .map_err(|_| Error::new("storage", "本地状态不可用"))?
            .extensions
            .get(id)
            .cloned()
            .unwrap_or_default();
        for (name, schema) in properties(&manifest) {
            if schema["secret"] == true {
                let entry = credential(id, &name)?;
                match entry.get_password() {
                    Ok(secret) => {
                        cfg.insert(name, Value::String(secret));
                    }
                    Err(keyring::Error::NoEntry) => {}
                    Err(_) => return Err(Error::new("credentials", "无法读取系统凭据库")),
                }
            } else if !cfg.contains_key(&name) {
                if let Some(default) = schema.get("default") {
                    cfg.insert(name, default.clone());
                }
            }
        }
        Ok(cfg)
    }
}
fn properties(manifest: &Manifest) -> Config {
    manifest.schema["properties"]
        .as_object()
        .cloned()
        .unwrap_or_default()
}
fn credential(id: &str, name: &str) -> Result<keyring::Entry> {
    keyring::Entry::new("publishing-workbench", &format!("{id}:{name}"))
        .map_err(|_| Error::new("credentials", "系统凭据库不可用"))
}

#[tauri::command]
fn manifests(state: tauri::State<'_, State>) -> Vec<Manifest> {
    state.reliable.registry.manifests()
}
#[tauri::command]
fn load_workspace(state: tauri::State<'_, State>) -> Result<Workspace> {
    state
        .workspace
        .lock()
        .map(|v| v.clone())
        .map_err(|_| Error::new("storage", "本地状态不可用"))
}
#[tauri::command]
fn save_content(
    mut content: Content,
    asset_directory: String,
    state: tauri::State<'_, State>,
) -> Result<()> {
    let mut ws = state
        .workspace
        .lock()
        .map_err(|_| Error::new("storage", "本地状态不可用"))?;
    content.ensure_id();
    ws.content = content;
    ws.asset_directory = asset_directory;
    state.persist(&ws)
}
#[tauri::command]
fn import_file(
    path: String,
    mut content: Content,
    state: tauri::State<'_, State>,
) -> Result<Content> {
    let source = std::fs::canonicalize(path).map_err(|_| Error::new("import", "源文件不存在"))?;
    let raw = read_import_source(&source)?;
    // Frontmatter is parsed in the GUI; check its source before binding a stable identity.
    let source = source.to_string_lossy().into_owned();
    if let Some(id) = state.store.source_article_id(&source)? {
        content.article_id = id;
    }
    content.ensure_id();
    content.source_path = Some(source);
    content.metadata.insert(
        "_workbench_import_hash".into(),
        serde_json::json!(crate::storage::hash(raw.as_bytes())),
    );
    content.metadata.remove("_workbench_adopt_existing");
    state.store.save_article(&content)?;
    Ok(content)
}
#[tauri::command]
fn read_content_file(path: String) -> Result<String> {
    read_import_source(std::path::Path::new(&path))
}

fn read_import_source(path: &std::path::Path) -> Result<String> {
    use std::io::Read;

    const LIMIT: u64 = 2_000_000;
    let invalid = || Error::new("import", "只支持 2 MB 以内的文件");
    let metadata = std::fs::metadata(path).map_err(|_| Error::new("import", "源文件不存在"))?;
    if !metadata.is_file() || metadata.len() > LIMIT {
        return Err(invalid());
    }
    let file = std::fs::File::open(path).map_err(|_| Error::new("import", "无法读取源文件"))?;
    if !file.metadata().map_err(|_| invalid())?.is_file() {
        return Err(invalid());
    }
    // The file can grow between metadata and read. Bound the read itself.
    let mut bytes = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| invalid())?;
    if bytes.len() as u64 > LIMIT {
        return Err(invalid());
    }
    String::from_utf8(bytes).map_err(|_| Error::new("import", "无法读取 UTF-8 文件"))
}

#[tauri::command]
fn save_config(
    id: String,
    config: Config,
    clear_secrets: Vec<String>,
    state: tauri::State<'_, State>,
) -> Result<()> {
    let manifest = state.reliable.registry.get(&id)?.manifest();
    let props = properties(&manifest);
    let mut merged = state.config(&id)?;
    for (name, value) in &config {
        let schema = props
            .get(name)
            .ok_or_else(|| Error::new("configuration", "未知配置项"))?;
        if !value.is_string() {
            return Err(Error::new("configuration", "配置值必须为字符串"));
        }
        if schema["secret"] == true && value.as_str() == Some("") {
            continue;
        }
        if schema["secret"] == true
            && value
                .as_str()
                .is_some_and(|s| s.encode_utf16().count() * 2 > 2400)
        {
            return Err(Error::new(
                "configuration",
                "密钥字段超过系统凭据库长度限制 (1200 UTF-16 units)",
            ));
        }
        merged.insert(name.clone(), value.clone());
    }
    for name in &clear_secrets {
        if props.get(name).is_none_or(|s| s["secret"] != true) {
            return Err(Error::new("configuration", "只能清除密钥字段"));
        }
        merged.remove(name);
    }
    for (name, schema) in props {
        if schema["secret"] == true {
            if clear_secrets.contains(&name) {
                match credential(&id, &name)?.delete_credential() {
                    Ok(()) | Err(keyring::Error::NoEntry) => {}
                    Err(_) => return Err(Error::new("credentials", "无法删除系统凭据")),
                }
            } else if let Some(secret) = config
                .get(&name)
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
            {
                credential(&id, &name)?
                    .set_password(secret)
                    .map_err(|_| Error::new("credentials", "无法保存系统凭据；配置未保存"))?;
            }
            merged.remove(&name);
        }
    }
    let mut ws = state
        .workspace
        .lock()
        .map_err(|_| Error::new("storage", "本地状态不可用"))?;
    let publisher = state.reliable.registry.get(&id)?;
    let target = ReliablePublishing::target_id(publisher.as_ref(), &merged);
    state
        .store
        .save_target(&target, &id, &serde_json::json!(merged))?;
    ws.extensions.insert(id, merged);
    state.persist(&ws)
}
#[tauri::command]
async fn test_connection(id: String, state: tauri::State<'_, State>) -> Result<()> {
    let cfg = state.config(&id)?;
    state.reliable.registry.get(&id)?.connect(&cfg).await
}
#[tauri::command]
async fn preview(
    content: Content,
    id: Option<String>,
    state: tauri::State<'_, State>,
) -> Result<Prepared> {
    let cfg = id
        .as_deref()
        .map(|id| state.config(id))
        .transpose()?
        .unwrap_or_default();
    let publisher = id
        .as_deref()
        .map(|id| state.reliable.registry.get(id))
        .transpose()?;
    let mut p = if let Some(publisher) = &publisher {
        publisher.preview(&content, &cfg).await?
    } else {
        crate::transform::markdown(&content)
    };
    let mut directory = state
        .workspace
        .lock()
        .map_err(|_| Error::new("storage", "本地状态不可用"))?
        .asset_directory
        .clone();
    if directory.is_empty() {
        directory = content
            .source_path
            .as_deref()
            .and_then(|p| std::path::Path::new(p).parent())
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
    }
    let preview_action = if let Some(publisher) = &publisher {
        let target = ReliablePublishing::target_id(publisher.as_ref(), &cfg);
        if let Some(m) = state
            .store
            .mapping(&content.article_id, &target)?
            .filter(|m| m.status != "deleted")
        {
            p.remote_id = Some(m.remote_id);
            Action::Update
        } else if matches!(
            content.metadata.get("status").and_then(Value::as_str),
            Some("published" | "private")
        ) {
            Action::Publish
        } else {
            Action::CreateDraft
        }
    } else {
        Action::CreateDraft
    };
    for source in crate::transform::image_sources(&content.body) {
        if source.starts_with("https://")
            || source.starts_with("http://")
            || source.starts_with("data:")
        {
            continue;
        }
        let resolved = if let Some(publisher) = &publisher {
            publisher.resolve_asset_source(&source, &p, preview_action, &cfg)?
        } else {
            source.clone()
        };
        match crate::transform::load_asset(
            &crate::core::client(),
            &resolved,
            if directory.is_empty() {
                None
            } else {
                Some(std::path::Path::new(&directory))
            },
        )
        .await
        {
            Ok(asset) => {
                use base64::Engine;
                let url = format!(
                    "data:{};base64,{}",
                    asset.mime,
                    base64::engine::general_purpose::STANDARD.encode(asset.bytes)
                );
                crate::transform::replace_image(&mut p, &source, &url);
            }
            Err(e) => p.warnings.push(e.message),
        }
    }
    Ok(p)
}
#[tauri::command]
async fn dispatch(
    id: String,
    action: Action,
    mut content: Content,
    state: tauri::State<'_, State>,
) -> Result<PublishJob> {
    content.ensure_id();
    content.metadata.remove("_garden_gate");
    let cfg = state.config(&id)?;
    let mut directory = state
        .workspace
        .lock()
        .map_err(|_| Error::new("storage", "本地状态不可用"))?
        .asset_directory
        .clone();
    if directory.is_empty() {
        directory = content
            .source_path
            .as_deref()
            .and_then(|p| std::path::Path::new(p).parent())
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
    }
    state
        .reliable
        .start(
            &id,
            action,
            content,
            &cfg,
            if directory.is_empty() {
                None
            } else {
                Some(std::path::Path::new(&directory))
            },
        )
        .await
}
#[tauri::command]
async fn retry_job(job_id: String, state: tauri::State<'_, State>) -> Result<PublishJob> {
    let job = state.store.job(&job_id)?;
    if job.extension_id == "git-content" {
        if let Some(revision) = job.content.metadata.get("workbench_revision") {
            let conflict = || Error::new("conflict", "请先核对稿件、权限与本地出版记录");
            let source = crate::agent::run(
                "publication_source",
                serde_json::json!({"plan_id":job_id}),
                true,
            )
            .map_err(|_| conflict())?;
            if source["revision"] != *revision || source["content"]["article_id"] != job.article_id
            {
                return Err(conflict());
            }
        }
    }
    let cfg = state.config(&job.extension_id)?;
    state.reliable.retry(&job_id, &cfg).await
}
#[tauri::command]
fn reconcile_job(
    job_id: String,
    remote_id: String,
    remote_status: String,
    state: tauri::State<'_, State>,
) -> Result<()> {
    state.reliable.reconcile(
        &job_id,
        Receipt {
            id: remote_id,
            url: None,
            status: remote_status,
            revision: None,
        },
    )
}
#[tauri::command]
fn cancel_job(job_id: String, state: tauri::State<'_, State>) -> Result<()> {
    state.reliable.cancel(&job_id)
}
#[tauri::command]
fn reconcile_asset(
    asset_hash: String,
    target_id: String,
    variant: String,
    remote_asset_id: String,
    remote_url: String,
    state: tauri::State<'_, State>,
) -> Result<()> {
    let current = state
        .store
        .asset(&asset_hash, &target_id, &variant)?
        .ok_or_else(|| Error::new("validation", "未知素材"))?;
    if !matches!(current.0.as_str(), "pending" | "uncertain") {
        return Err(Error::new("validation", "该素材不需要核对"));
    }
    if remote_asset_id.is_empty() && remote_url.is_empty() {
        return Err(Error::new("validation", "请填写核对后的素材 ID 或 URL"));
    }
    state.store.save_asset(
        &asset_hash,
        &target_id,
        &variant,
        "reconciled",
        "available",
        &crate::publishing::RemoteAsset {
            id: remote_asset_id,
            url: remote_url,
        },
    )
}
#[tauri::command]
fn publication_state(article_id: String, state: tauri::State<'_, State>) -> Result<Value> {
    let mappings = state.store.mappings(&article_id)?;
    let mut plans = vec![];
    for manifest in state.reliable.registry.manifests() {
        let cfg = state.config(&manifest.id)?;
        let p = state.reliable.registry.get(&manifest.id)?;
        let target_id = ReliablePublishing::target_id(p.as_ref(), &cfg);
        let m = mappings
            .iter()
            .find(|m| m.target_id == target_id && m.status != "deleted");
        plans.push(serde_json::json!({"extension_id":manifest.id,"target_id":target_id,"operation":if m.is_some(){"update"}else{"create"},"remote_id":m.map(|m|&m.remote_id)}));
    }
    Ok(
        serde_json::json!({"jobs":state.store.jobs()?,"mappings":mappings,"plans":plans,"orphans":state.store.orphans()?}),
    )
}
#[tauri::command]
fn detect_gardens() -> Vec<Value> {
    let mut roots = std::collections::BTreeSet::new();
    if let Ok(cwd) = std::env::current_dir() {
        roots.insert(cwd.clone());
        if let Some(p) = cwd.parent() {
            roots.insert(p.to_path_buf());
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        for parent in exe.ancestors().take(6) {
            roots.insert(parent.to_path_buf());
        }
    }
    let mut found = std::collections::BTreeMap::new();
    for root in roots {
        for candidate in crate::extensions::git_content::detect_gardens(&root) {
            found.insert(
                candidate["config"]["repository_path"].to_string(),
                candidate,
            );
        }
    }
    found.into_values().collect()
}
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let directory = match std::env::var_os("WORKBENCH_DATA_DIR") {
                Some(path) => std::path::PathBuf::from(path),
                None => app.path().app_data_dir()?,
            };
            std::fs::create_dir_all(&directory)?;
            let store = Arc::new(Store::open(directory.join("workbench.sqlite3"))?);
            let existing = store.setting("workspace")?;
            let initialize = existing.is_none();
            let raw = match existing {
                Some(raw) => Some(raw),
                None => {
                    let legacy = directory.join("workspace.json");
                    if legacy.exists() {
                        Some(std::fs::read_to_string(legacy)?)
                    } else {
                        None
                    }
                }
            };
            let mut workspace: Workspace = match raw {
                Some(raw) => serde_json::from_str(&raw)?,
                None => Workspace::default(),
            };
            workspace.content.ensure_id();
            let state = State {
                reliable: ReliablePublishing::for_desktop(store.clone()),
                store,
                preview_key: uuid::Uuid::new_v4().to_string(),
                workspace: Mutex::new(workspace.clone()),
            };
            if initialize {
                state.persist(&workspace)?;
            }
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            manifests,
            load_workspace,
            edition,
            save_content,
            save_config,
            import_file,
            read_content_file,
            test_connection,
            preview,
            dispatch,
            retry_job,
            reconcile_job,
            cancel_job,
            reconcile_asset,
            publication_state,
            agent_review,
            editorial,
            garden_publication,
            review_edition,
            link_article,
            detect_gardens
        ])
        .run(tauri::generate_context!())
        .expect("启动 Suseng 失败");
}

#[tauri::command]
async fn editorial(action: String, input: Value) -> std::result::Result<Value, String> {
    if !matches!(
        action.as_str(),
        "article_context" | "propose_changes" | "search_assets"
    ) {
        return Err("denied".into());
    }
    tokio::task::spawn_blocking(move || {
        crate::agent::run(&action, input, false).map_err(str::to_owned)
    })
    .await
    .map_err(|_| "internal".to_string())?
}

#[tauri::command]
fn agent_review(action: String, plan_id: Option<String>) -> std::result::Result<Value, String> {
    let args = match action.as_str() {
        "identity_choices" | "review_queue" | "list_assets" | "list_connections"
        | "discover_sources" => {
            serde_json::json!({})
        }
        "execute_plan" | "resume_job" | "approve" | "cancel_job" | "inspect_plan" => {
            serde_json::json!({"plan_id":plan_id})
        }
        _ => return Err("denied".into()),
    };
    crate::agent::run(&action, args, true).map_err(str::to_owned)
}

#[tauri::command]
async fn garden_publication(
    plan_id: String,
    confirmation: Option<String>,
    issued: Option<i64>,
    state: tauri::State<'_, State>,
) -> Result<Value> {
    use serde_json::json;
    let invalid = || Error::new("conflict", "草稿或目标已变化，请重新核对");
    let args = json!({"plan_id":plan_id});
    crate::agent::run("inspect_plan", args.clone(), true).map_err(|_| invalid())?;
    if state.store.has_job(&plan_id)? {
        let job = state.store.job(&plan_id)?;
        return Ok(
            json!({"status":job.status,"error":job.error,"receipt":job.receipt,"target":job.target_id}),
        );
    }
    let source = crate::agent::run("publication_source", args, true).map_err(|_| invalid())?;
    review_document(plan_id, source, confirmation, issued, state).await
}

#[tauri::command]
async fn review_edition(
    content: Content,
    version: i64,
    confirmation: Option<String>,
    issued: Option<i64>,
    state: tauri::State<'_, State>,
) -> Result<Value> {
    use serde_json::json;
    let invalid = || Error::new("conflict", "版本不匹配、私有内容或日期无效，请重新审校");
    let id = &content.article_id;
    let row = state.store.edition_query("get", id, "", Value::Null)?;
    let mut candidate: Content =
        serde_json::from_value(row["content"].clone()).map_err(|_| invalid())?;
    let h = &row["head"];
    let date = content
        .metadata
        .get("date")
        .and_then(Value::as_str)
        .ok_or_else(invalid)?;
    if version < 1
        || h["version"] != version
        || h["status"] == "private"
        || candidate
            .metadata
            .get("visibility")
            .is_some_and(|v| v == "private")
        || candidate
            .metadata
            .get("status")
            .is_some_and(|v| v == "private")
        || candidate.metadata.get("private").is_some_and(|v| v == true)
        || h["publishedDate"]
            .as_str()
            .is_some_and(|v| !v.is_empty() && v != date)
        || chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").map_err(|_| invalid())?
            > chrono::Local::now().date_naive()
        || candidate.format != "markdown"
        || candidate.cover.is_some()
        || candidate
            .metadata
            .get("content_kind")
            .is_some_and(|v| v != "Writing")
    {
        return Err(invalid());
    }
    candidate.validate()?;
    candidate.metadata.retain(|k, _| !k.starts_with('_'));
    for (from, to) in [
        ("number", "identifier"),
        ("language", "language"),
        ("collection", "collection"),
        ("order", "editorialOrder"),
        ("editorialDate", "editorialDate"),
    ] {
        if h[from] != "" && h[from] != 0 && !h[from].is_null() {
            candidate.metadata.insert(to.into(), h[from].clone());
        } else {
            candidate.metadata.remove(to);
        }
    }
    candidate.metadata.insert("date".into(), json!(date));
    candidate
        .metadata
        .insert("status".into(), json!("published"));
    candidate.metadata.remove("visibility");
    if candidate.body != content.body
        || candidate.title != content.title
        || candidate.slug != content.slug
        || candidate.summary != content.summary
    {
        return Err(invalid());
    }
    // A stable UUID binds retries to this exact saved edition revision.
    let key = crate::storage::hash(format!("suseng/1/{id}/{version}").as_bytes());
    let plan_id = uuid::Uuid::parse_str(&key[..32])
        .map_err(|_| invalid())?
        .to_string();
    if state.store.has_job(&plan_id)? {
        return Err(Error::new("replay", "该修订已有出版任务，请核对出版历史"));
    }
    let source = json!({"content":candidate,"revision":crate::storage::hash(row.to_string().as_bytes()),"edition":true});
    review_document(plan_id, source, confirmation, issued, state).await
}

async fn review_document(
    plan_id: String,
    source: Value,
    confirmation: Option<String>,
    issued: Option<i64>,
    state: tauri::State<'_, State>,
) -> Result<Value> {
    use crate::storage::{hash, now};
    use serde_json::json;
    let invalid = || Error::new("conflict", "草稿或目标已变化，请重新核对");
    let mut content: Content =
        serde_json::from_value(source["content"].clone()).map_err(|_| invalid())?;
    let cfg = state.config("git-content")?;
    for (key, expected) in [
        ("auto_push", "false"),
        ("auto_commit", "false"),
        ("content_kind", "Writing"),
        ("published_posts_path", "content/published/posts"),
    ] {
        if cfg.get(key).and_then(Value::as_str) != Some(expected) {
            return Err(Error::new(
                "configuration",
                "请选择数字花园 Writing 默认路径，并关闭自动提交和推送",
            ));
        }
    }
    let unified = match cfg.get("profile").and_then(Value::as_str) {
        Some("Unified Site") => true,
        Some("Digital Garden Engine") => false,
        _ => {
            return Err(Error::new(
                "configuration",
                "请选择 Unified Site 或 Digital Garden Engine。",
            ))
        }
    };
    if !crate::transform::image_sources(&content.body).is_empty() {
        return Err(Error::new(
            "asset",
            "请先独立审核媒体，当前仅支持纯文本稿件",
        ));
    }
    let publisher = state.reliable.registry.get("git-content")?;
    publisher.test_connection(&cfg).await?;
    let target = publisher.target_identity(&cfg);
    let document = crate::extensions::git_content::document(&content, &cfg, "published")?;
    // Garden parses .md through MDX. Refuse executable syntax in agent
    // proposals before any build, including before the operator sees a preview.
    if content.body.contains(['<', '{'])
        || content.body.lines().any(|line| {
            let s = line.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
            s.starts_with("import") || s.starts_with("export")
        })
    {
        return Err(Error::new(
            "garden_unsafe",
            "请使用不含 JSX、表达式和模块语句的 Markdown。",
        ));
    }
    let target_id = ReliablePublishing::target_id(publisher.as_ref(), &cfg);
    let old = state
        .store
        .mapping(&content.article_id, &target_id)?
        .filter(|m| m.status != "deleted");
    let previous = old.as_ref().map(|m| m.remote_id.clone());
    let root = std::path::PathBuf::from(target["repository_path"].as_str().ok_or_else(invalid)?);
    let slug = content.slug.clone();
    let path = format!("content/published/posts/{slug}.md");
    let diff = if source["edition"] == true {
        if !unified {
            return Err(Error::new("configuration", "请选择 Unified Site 站点"));
        }
        let existing = crate::extensions::git_content::checked_path(&root, &path)?;
        if existing.exists() && previous.as_deref() != Some(path.as_str()) {
            return Err(invalid());
        }
        let original = if let Some(rel) = &previous {
            let old_path = crate::extensions::git_content::checked_path(&root, rel)?;
            if std::fs::metadata(&old_path).map_err(|_| invalid())?.len() > 2_100_000 {
                return Err(invalid());
            }
            let raw = std::fs::read_to_string(old_path).map_err(|_| invalid())?;
            if let Some(fm) = raw
                .replace("\r\n", "\n")
                .strip_prefix("---\n")
                .and_then(|t| t.split_once("\n---"))
            {
                let meta: Value = serde_yaml_ng::from_str(fm.0).map_err(|_| invalid())?;
                if meta["status"] == "published"
                    && content.metadata.get("date") != Some(&meta["date"])
                {
                    return Err(invalid());
                }
            }
            raw
        } else {
            String::new()
        };
        similar::TextDiff::configure()
            .timeout(std::time::Duration::from_millis(300))
            .diff_lines(&original, &document)
            .unified_diff()
            .context_radius(4)
            .to_string()
    } else {
        String::new()
    };
    let candidate = document.clone();
    let build = confirmation.is_none();
    if !build && issued.is_none_or(|t| !(0..300).contains(&now().saturating_sub(t))) {
        return Err(invalid());
    }
    let (input, output, engine) = tokio::task::spawn_blocking(move || {
        crate::extensions::git_content::gate::preview(
            &root,
            &slug,
            &candidate,
            previous.as_deref(),
            build,
            unified,
        )
    })
    .await
    .map_err(|_| Error::new("garden_build", "构建已中断"))??;
    let rendered = output.as_ref().map(|page| &page.html);
    let (at, artifact) = match (&confirmation, &output) {
        (None, Some(page)) => (now(), page.digest.clone()),
        (Some(token), None) => (
            issued.ok_or_else(invalid)?,
            token.split_once('.').ok_or_else(invalid)?.0.to_owned(),
        ),
        _ => return Err(invalid()),
    };
    let digest = hash(
        json!([
            state.preview_key,
            plan_id,
            source,
            target,
            cfg,
            document,
            "publish",
            old,
            input,
            artifact,
            at
        ])
        .to_string()
        .as_bytes(),
    );
    let confirmation_key = format!("{artifact}.{digest}");
    let Some(token) = confirmation else {
        return Ok(
            json!({"target":if source["edition"]==true {json!(format!("{}/{}",target["repository_path"].as_str().unwrap_or_default(),path))}else{target["repository_path"].clone()},"diff":diff,"document":document,"rendered":rendered,"confirmation":confirmation_key,"issued":at,"artifact":artifact}),
        );
    };
    if token != confirmation_key || !(0..300).contains(&now().saturating_sub(at)) {
        return Err(invalid());
    }
    content
        .metadata
        .insert("workbench_revision".into(), source["revision"].clone());
    content.metadata.insert(
        "_garden_gate".into(),
        json!({"plan":plan_id,"input":input,"artifact":artifact,"issued":at,"engine":engine}),
    );
    if source["edition"] == true {
        let row = state
            .store
            .edition_query("get", &content.article_id, "", "".into())?;
        if source["revision"] != hash(row.to_string().as_bytes()) {
            return Err(invalid());
        }
    }
    let job = state.reliable.publish_plan(&plan_id, content, &cfg).await?;
    Ok(json!({"status":job.status,"error":job.error,"receipt":job.receipt,"target":job.target_id}))
}

#[tauri::command]
fn link_article(selection: Value) -> std::result::Result<Value, String> {
    crate::agent::run("link_article", selection, true).map_err(str::to_owned)
}

#[cfg(test)]
mod import_tests {
    use super::read_import_source;

    #[test]
    fn import_enforces_byte_limit_and_utf8() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("草稿.md");
        assert!(read_import_source(dir.path()).is_err());
        assert!(read_import_source(&path).is_err());
        let text = "é".repeat(1_000_000);
        std::fs::write(&path, &text).unwrap();
        assert_eq!(read_import_source(&path).unwrap(), text);
        std::fs::write(&path, format!("{text}x")).unwrap();
        assert!(read_import_source(&path).is_err());
        std::fs::write(&path, [0xff]).unwrap();
        assert!(read_import_source(&path).is_err());
    }
}

#[tauri::command]
fn edition(
    op: String,
    id: String,
    session: String,
    row: Value,
    state: tauri::State<'_, State>,
) -> Result<Value> {
    if op == "save" {
        if let (Some(path), Some(expected)) = (
            row["content"]["source_path"].as_str(),
            row["content"]["metadata"]["_workbench_import_hash"].as_str(),
        ) {
            let source = read_import_source(std::path::Path::new(path))?;
            if crate::storage::hash(source.as_bytes()) != expected {
                return Err(Error::new(
                    "conflict",
                    "外部文件已修改，已中止保存。请另存副本，原文件保留。",
                ));
            }
        }
    }
    state.store.edition_query(&op, &id, &session, row)
}
