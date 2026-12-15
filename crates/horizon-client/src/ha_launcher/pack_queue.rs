//! Downloads outlive individual launcher pages and the parked launcher itself.
use super::*;
use std::sync::atomic::{AtomicU32, AtomicU64};

struct Transfer {
    home: PathBuf,
    source: browser::SourceId,
    id: String,
    title: String,
    percent: AtomicU32,
    result: Mutex<Option<Result<(), String>>>,
}
static JOBS: Mutex<Vec<Arc<Transfer>>> = Mutex::new(Vec::new());
static COMMIT: Mutex<()> = Mutex::new(());

pub(super) fn commit_lock() -> std::sync::MutexGuard<'static, ()> {
    COMMIT.lock().unwrap_or_else(|e| e.into_inner())
}

fn jobs() -> std::sync::MutexGuard<'static, Vec<Arc<Transfer>>> {
    JOBS.lock().unwrap_or_else(|e| e.into_inner())
}

pub(super) fn running() -> bool {
    jobs().iter().any(|job| job.result.lock().unwrap_or_else(|e| e.into_inner()).is_none())
}

pub(super) fn label(home: &Path, project: &Project) -> Option<String> {
    let all = jobs();
    let job = all.iter().find(|j| j.home == home && j.source == project.source && j.id == project.id)?;
    Some(match job.percent.load(Ordering::Relaxed) {
        101 => "Chờ tải".into(),
        n => format!("{n}%"),
    })
}

pub(super) fn poll(home: &Path) -> Option<String> {
    let mut messages = Vec::new();
    jobs().retain(|job| {
        if job.home != home { return true; }
        let Some(result) = job.result.lock().unwrap_or_else(|e| e.into_inner()).take() else { return true; };
        messages.push(match result {
            Ok(()) => format!("Đã tải {} · Bật trong Đã cài", job.title),
            Err(e) => format!("{}: {e}", job.title),
        });
        false
    });
    (!messages.is_empty()).then(|| messages.join(" · "))
}

type Work = (Arc<Transfer>, Project);
fn pool() -> &'static mpsc::Sender<Work> {
    static POOL: std::sync::OnceLock<mpsc::Sender<Work>> = std::sync::OnceLock::new();
    POOL.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Work>();
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..3 {
            let rx = rx.clone();
            std::thread::spawn(move || loop {
                let next = rx.lock().unwrap_or_else(|e| e.into_inner()).recv();
                let Ok((job, project)) = next else { break; };
                job.percent.store(0, Ordering::Relaxed);
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| fetch(&job, &project)))
                    .unwrap_or_else(|_| Err("Download worker stopped".into()));
                horizon_gamecontroller::pocket::pack_transfer(false);
                if let Err(error) = &result { log::warn!("Pack download failed: {error}"); }
                *job.result.lock().unwrap_or_else(|e| e.into_inner()) = Some(result);
            });
        }
        tx
    })
}

pub(super) fn enqueue(home: PathBuf, project: Project) -> String {
    let mut all = jobs();
    all.retain(|j| j.home == home || j.result.lock().unwrap_or_else(|e| e.into_inner()).is_none());
    if all.len() >= 32 { return "Hàng đợi đầy, thử lại sau".into(); }
    if all.iter().any(|j| j.home == home && j.source == project.source && j.id == project.id) {
        return "Đã có trong hàng đợi".into();
    }
    let job = Arc::new(Transfer {home, source: project.source, id: project.id.clone(),
        title: project.title.clone(), percent: AtomicU32::new(101), result: Mutex::new(None)});
    horizon_gamecontroller::pocket::pack_transfer(true);
    if pool().send((job.clone(),project)).is_err() {
        horizon_gamecontroller::pocket::pack_transfer(false);
        return "Không thể tải".into();
    }
    all.push(job);
    format!("Tải nền: {} · Tối đa 3 tệp cùng lúc", all.len())
}

fn fetch(job: &Transfer, project: &Project) -> Result<(), String> {
    use std::fs;
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let source = browser::source(project.source).ok_or("Unsupported source")?;
    let home = &job.home;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let stage = home.join(format!(".pack-job-{stamp}-{}", NEXT.fetch_add(1,Ordering::Relaxed)));
    fs::create_dir_all(home).map_err(|e| e.to_string())?;
    fs::create_dir(&stage).map_err(|e| e.to_string())?;
    let report = |_: &str, fraction: f32| {
        if fraction.is_finite() { job.percent.store((fraction.clamp(0.,1.)*99.) as u32,Ordering::Relaxed); }
    };
    let result = (|| -> Result<(),String> {
        if project.kind == Kind::Shader && project.source == browser::SourceId::Modrinth {
            crate::ha_launcher::shader_catalog::install(source.as_ref(),project,&stage,&report)?;
        } else {
            browser::installed::install(source.as_ref(),project,true,&stage,&report)?;
        }
        publish(home,&stage)
    })();
    let _ = fs::remove_dir_all(stage);
    result
}

// Network and checksum verification run in parallel. Only publishing the
// completed files and merging their manifest is serialized. Same-volume links
// expose complete files atomically without replacing another app's import.
fn publish(home: &Path, stage: &Path) -> Result<(),String> {
    use std::fs;
    let entries = Installed::load(stage).entries;
    if entries.is_empty() { return Err("Missing download manifest".into()); }
    let _guard = commit_lock();
    let mut installed = Installed::load(home);
    let mut created = Vec::new();
    let result = (|| {
        for entry in entries {
            let folder = entry.kind.folder().ok_or("Install required mod separately")?;
            let name = entry.file.strip_prefix(folder).and_then(|s| s.strip_prefix('/'))
                .and_then(browser::safe_name).ok_or("Unsafe pack path")?;
            let dir = home.join(folder);
            fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            if !fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) { return Err("Unsafe pack folder".into()); }
            let target = dir.join(name);
            if let Some(old) = installed.find(entry.source,&entry.project)
                && old.file == entry.file && old.checksum == entry.checksum && target.is_file() { continue; }
            let staged = stage.join(&entry.file);
            if !fs::symlink_metadata(&staged).is_ok_and(|m| m.is_file()) { return Err("Invalid pack file".into()); }
            fs::hard_link(staged,&target).map_err(|e| format!("{name}: {e}"))?;
            created.push(target);
            installed.entries.retain(|old| old.file != entry.file && (old.source != entry.source || old.project != entry.project));
            installed.entries.push(entry);
        }
        installed.save(home)
    })();
    if result.is_err() { for file in created { let _ = fs::remove_file(file); } }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parallel_publish_merges_manifest_and_preserves_existing_files() {
        let home = std::env::temp_dir().join(format!("pack-publish-{}",std::process::id()));
        let stage = |id: &str, name: &str| {
            let dir = home.join(id);
            std::fs::create_dir_all(dir.join("resourcepacks")).unwrap();
            let file = format!("resourcepacks/{name}.zip");
            std::fs::write(dir.join(&file),id).unwrap();
            let mut manifest = Installed::default();
            manifest.entries.push(browser::installed::Entry {
                source: browser::SourceId::Modrinth, project:id.into(), slug:id.into(), title:id.into(),
                kind:Kind::ResourcePack, version:"1".into(), number:"1".into(), file,
                checksum:id.into(), page:String::new(), dependency:false, verdict:None,
                skipped:vec![], namespaces:vec![],
            });
            manifest.save(&dir).unwrap();
            dir
        };
        let a = stage("a","one");
        let b = stage("b","two");
        std::thread::scope(|scope| {
            scope.spawn(|| publish(&home,&a).unwrap());
            scope.spawn(|| publish(&home,&b).unwrap());
        });
        assert!(publish(&home,&stage("c","one")).is_err());
        assert_eq!(Installed::load(&home).entries.len(),2);
        assert_eq!(std::fs::read_to_string(home.join("resourcepacks/one.zip")).unwrap(),"a");
        std::fs::remove_dir_all(home).unwrap();
    }
}
