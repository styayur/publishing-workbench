//! Build a disposable projection. Engine and runtime are operator configuration only.
use super::{checked_path, git, Change};
use crate::{
    core::{Error, Result},
    storage::hash,
};
use serde_json::json;
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

const ENGINE: &str = "5eca6bd38eca83bba30a3ebeb957695da92278f9";

fn invalid() -> Error {
    Error::new(
        "garden_gate",
        "无法验证数字花园。请检查独立引擎、Node 路径、文件权限和内容目录。",
    )
}
fn failed() -> Error {
    Error::new(
        "garden_build",
        "完整构建未通过。请检查内容格式、内部链接和产物审计结果，修复后重新核对。",
    )
}
fn io<T>(r: std::io::Result<T>) -> Result<T> {
    r.map_err(|_| invalid())
}

fn safe(path: &Path) -> Result<fs::Metadata> {
    let meta = io(path.symlink_metadata())?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err(invalid());
        }
    }
    if meta.is_symlink() || !(meta.is_dir() || meta.is_file()) {
        return Err(invalid());
    }
    Ok(meta)
}

fn configured(key: &str) -> Result<PathBuf> {
    let path =
        PathBuf::from(env::var_os(key).ok_or_else(|| {
            Error::new("garden_setup", format!("请先配置 {key}，再启动工作台。"))
        })?);
    if !path.is_absolute() {
        return Err(invalid());
    }
    safe(&path)?;
    io(path.canonicalize())
}

fn copy_tree(
    source: &Path,
    dest: &Path,
    relative: &Path,
    files: &mut BTreeMap<String, String>,
) -> Result<()> {
    let dir = source.join(relative);
    safe(&dir)?;
    io(fs::create_dir_all(dest.join(relative)))?;
    for entry in io(fs::read_dir(&dir))? {
        let entry = io(entry)?;
        let path = entry.path();
        let rel = relative.join(entry.file_name());
        let meta = safe(&path)?;
        if meta.is_dir() {
            copy_tree(source, dest, &rel, files)?;
        } else {
            let key = rel.to_str().ok_or_else(invalid)?.replace('\\', "/");
            let bytes = io(fs::read(path))?;
            files.insert(key, hash(&bytes));
            io(fs::write(dest.join(rel), bytes))?;
        }
    }
    Ok(())
}

// Only the operator can select executable code. Never discover a builder from the target.
fn revision(unified: bool) -> Result<String> {
    if !unified {
        return Ok(ENGINE.into());
    }
    env::var("WORKBENCH_UNIFIED_REVISION")
        .ok()
        .filter(|s| {
            s.len() == 40
                && s.bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        })
        .ok_or_else(|| {
            Error::new(
                "garden_setup",
                "请设置 WORKBENCH_UNIFIED_REVISION 为可信引擎的完整 Git 提交号。",
            )
        })
}

struct Projection {
    unified: bool,
    revision: String,
    tmp: tempfile::TempDir,
    engine: PathBuf,
    node: PathBuf,
    fingerprint: String,
    _lock: fs::File,
}
impl Projection {
    fn new(root: &Path, changes: &[Change], unified: bool) -> Result<Self> {
        let engine = configured(if unified {
            "WORKBENCH_UNIFIED_ENGINE"
        } else {
            "WORKBENCH_GARDEN_ENGINE"
        })?;
        let revision = revision(unified)?;
        let node = configured("WORKBENCH_GARDEN_NODE")?;
        let root = io(root.canonicalize())?;
        let tmp = io(tempfile::tempdir())?;
        let scratch = io(tmp.path().canonicalize())?;
        if engine.starts_with(&root)
            || root.starts_with(&engine)
            || scratch.starts_with(&root)
            || scratch.starts_with(&engine)
            || !safe(&engine.join(".git"))?.is_dir()
        {
            return Err(invalid());
        }
        let lock = io(fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(engine.join(".git/workbench-build.lock")))?;
        fs2::FileExt::try_lock_exclusive(&lock)
            .map_err(|_| Error::new("garden_busy", "数字花园正在构建，请稍后重试。"))?;
        if git(&engine, &["rev-parse", "HEAD"])?.trim() != revision
            || !git(
                &engine,
                &["status", "--porcelain", "--untracked-files=normal"],
            )?
            .is_empty()
        {
            return Err(Error::new(
                "garden_engine",
                "请使用指定版本、已安装依赖的干净测试引擎。",
            ));
        }
        // Track npm's installed tree as well as the committed lock. Installation remains trusted.
        let installed = engine.join("node_modules/.package-lock.json");

        let dependencies = || {
            Error::new(
                "garden_dependencies",
                "请在独立引擎运行 npm ci，并核对依赖与锁文件。",
            )
        };
        let packages: serde_json::Value = serde_json::from_slice(
            &fs::read(engine.join("package-lock.json")).map_err(|_| dependencies())?,
        )
        .map_err(|_| dependencies())?;
        let inventory = fs::read(installed).map_err(|_| dependencies())?;
        let tree: serde_json::Value =
            serde_json::from_slice(&inventory).map_err(|_| dependencies())?;
        let mut required = vec!["next"];
        if unified {
            let deps = packages["packages"][""]["dependencies"]
                .as_object()
                .ok_or_else(dependencies)?;
            if deps.is_empty() {
                return Err(dependencies());
            }
            required = deps.keys().map(String::as_str).collect();
        }
        for name in required {
            let key = format!("node_modules/{name}");
            let version = packages["packages"][&key]["version"]
                .as_str()
                .ok_or_else(dependencies)?;
            let manifest: serde_json::Value = serde_json::from_slice(
                &fs::read(engine.join(&key).join("package.json")).map_err(|_| dependencies())?,
            )
            .map_err(|_| dependencies())?;
            if manifest["version"] != version || tree["packages"][&key]["version"] != version {
                return Err(dependencies());
            }
        }
        let input = tmp.path().join("content");
        io(fs::create_dir(&input))?;
        let source = root.join("content");
        let mut files = BTreeMap::new();
        if io(source.try_exists())? {
            copy_tree(&source, &input, Path::new(""), &mut files)?
        }
        let canonical = io(input.canonicalize())?;
        for change in changes {
            let key = change.path.strip_prefix("content/").ok_or_else(invalid)?;
            let candidate = checked_path(&canonical, key)?;
            if let Some(data) = &change.after {
                io(fs::create_dir_all(candidate.parent().ok_or_else(invalid)?))?;
                io(fs::write(candidate, data))?;
                files.insert(key.to_string(), hash(data));
            } else if files.remove(key).is_some() {
                io(fs::remove_file(candidate))?;
            }
        }
        // Include ignored content, the target commit and the actual runtime. No file contents enter logs.
        let fingerprint = hash(
            json!([
                if unified {
                    format!("static:{revision}")
                } else {
                    revision.clone()
                },
                hash(&inventory),
                engine,
                node,
                hash(&io(fs::read(&node))?),
                root,
                git(&root, &["rev-parse", "HEAD"])?.trim(),
                files
            ])
            .to_string()
            .as_bytes(),
        );
        Ok(Self {
            unified,
            revision,
            tmp,
            engine,
            node,
            fingerprint,
            _lock: lock,
        })
    }

    fn build(&self, slug: Option<&str>) -> Result<Export> {
        // The static builder confines output to .build. Allocate a unique child
        // there and pass a relative path (Node and Win32 canonical paths differ).
        let stage = if self.unified {
            let base = self.engine.join(".build");
            if !io(base.try_exists())? {
                io(fs::create_dir(&base))?;
            }
            if !safe(&base)?.is_dir() {
                return Err(invalid());
            }
            Some(io(tempfile::tempdir_in(base))?)
        } else {
            None
        };
        let output = stage
            .as_ref()
            .map_or(self.tmp.path(), |dir| dir.path())
            .join("export");
        let destination = if self.unified {
            output.strip_prefix(&self.engine).map_err(|_| invalid())?
        } else {
            output.as_path()
        };
        let mut cmd = Command::new(&self.node);
        cmd.current_dir(&self.engine)
            .env_clear()
            .env("NEXT_TELEMETRY_DISABLED", "1");
        for key in [
            "SystemRoot",
            "ComSpec",
            "TEMP",
            "TMP",
            "PATH",
            "HOME",
            "USERPROFILE",
            "LOCALAPPDATA",
        ] {
            if let Some(v) = env::var_os(key) {
                cmd.env(key, v);
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let stdout = self.tmp.path().join("build.log");
        let mut child = cmd
            .arg(if self.unified {
                "scripts/build-static.mjs"
            } else {
                "scripts/build-public.mjs"
            })
            .arg("--source")
            .arg(self.tmp.path().join("content"))
            .arg("--output-dir")
            .arg(destination)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(io(fs::File::create(&stdout))?)
            .spawn()
            .map_err(|_| failed())?;
        let started = Instant::now();
        let result = loop {
            if let Some(status) = child.try_wait().map_err(|_| failed())? {
                break status;
            }
            if started.elapsed() >= Duration::from_secs(300) {
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    if let Some(root) = env::var_os("SystemRoot") {
                        let _ = Command::new(PathBuf::from(root).join("System32/taskkill.exe"))
                            .creation_flags(0x08000000)
                            .args(["/T", "/F", "/PID", &child.id().to_string()])
                            .output();
                    }
                }
                let _ = child.kill();
                let _ = child.wait();
                return Err(Error::new(
                    "garden_timeout",
                    "构建超过五分钟。请检查引擎进程和依赖后重新核对。",
                ));
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        let bytes = io(fs::read(stdout))?;
        let log = String::from_utf8_lossy(&bytes);
        if !result.success()
            || ![
                if self.unified {
                    "Static build:"
                } else {
                    "Publication gate passed:"
                },
                "Internal link check passed:",
                "Artifact audit passed:",
            ]
            .iter()
            .all(|s| log.lines().any(|l| l.starts_with(s)))
        {
            return Err(failed());
        }
        let page = if let Some(slug) = slug {
            output.join("writing").join(slug).join("index.html")
        } else {
            output.join("index.html")
        };
        let bytes = fs::read(page).map_err(|_| failed())?;
        if bytes.is_empty() {
            return Err(failed());
        }
        let digest = hash(&bytes);
        // Sanitize before IPC. Never expose executable export code to the desktop.
        let html = if slug.is_some() {
            let raw = std::str::from_utf8(&bytes).map_err(|_| failed())?;
            ammonia::Builder::default()
                .tags(
                    [
                        "article",
                        "main",
                        "section",
                        "header",
                        "footer",
                        "p",
                        "h1",
                        "h2",
                        "h3",
                        "h4",
                        "h5",
                        "h6",
                        "li",
                        "ul",
                        "ol",
                        "blockquote",
                        "hr",
                        "pre",
                        "code",
                        "strong",
                        "em",
                        "br",
                        "table",
                        "thead",
                        "tbody",
                        "tr",
                        "th",
                        "td",
                        "del",
                        "sup",
                        "sub",
                    ]
                    .into_iter()
                    .collect(),
                )
                .clean(raw)
                .to_string()
        } else {
            String::new()
        };
        Ok(Export { digest, html })
    }
}

pub(crate) struct Export {
    pub digest: String,
    pub html: String,
}

#[cfg(feature = "desktop")]
pub(crate) fn preview(
    root: &Path,
    slug: &str,
    doc: &str,
    previous: Option<&str>,
    build: bool,
    unified: bool,
) -> Result<(String, Option<Export>, String)> {
    let path = format!("content/published/posts/{slug}.md");
    let mut changes = vec![Change {
        path: path.clone(),
        before: None,
        after: Some(doc.as_bytes().to_vec()),
    }];
    if let Some(old) = previous.filter(|p| *p != path) {
        changes.push(Change {
            path: old.into(),
            before: None,
            after: None,
        });
    }
    let projection = Projection::new(root, &changes, unified)?;
    let page = if build {
        Some(projection.build(Some(slug))?)
    } else {
        None
    };
    Ok((projection.fingerprint, page, projection.revision))
}

pub(super) fn enforce(
    root: &Path,
    changes: &[Change],
    expected: Option<&str>,
    unified: bool,
) -> Result<()> {
    let projection = Projection::new(root, changes, unified)?;
    if let Some(input) = expected {
        if input != projection.fingerprint {
            return Err(Error::new("conflict", "构建输入已变化，请重新审核。"));
        }
    } else {
        projection.build(None)?;
        let before = projection.fingerprint.clone();
        drop(projection);
        if Projection::new(root, changes, unified)?.fingerprint != before {
            return Err(invalid());
        }
    }
    Ok(())
}
