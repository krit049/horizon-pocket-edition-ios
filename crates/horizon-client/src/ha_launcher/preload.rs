//! CPU-only startup work. Do not install global registries, start a second
//! event loop or allocate another Metal surface while the launcher is up.
use std::{path::{Path, PathBuf}, sync::{Mutex, Once, mpsc}, time::SystemTime};
use horizon_client::mobs::EntityModelDocument;
use horizon_world::registry::BlockRegistry;

type Registry = (BlockRegistry, Vec<(bool, bool)>);
type Stamp = (u64, SystemTime);
struct Pending {
    root: PathBuf,
    facts: Stamp,
    models: Stamp,
    registry: Option<mpsc::Receiver<Registry>>,
    entities: Option<mpsc::Receiver<EntityModelDocument>>,
}
static JOB: Mutex<Option<Pending>> = Mutex::new(None);
fn stamp(path: &Path) -> Option<Stamp> {
    let m = path.metadata().ok()?;
    Some((m.len(), m.modified().ok()?))
}
fn room() -> bool {
    horizon_client::system_stats::available_now().is_some_and(|n| n > 768 << 20)
}
static START: Once = Once::new();
/// A directly launched game must not preload a second copy on return to Launcher.
pub fn game_started() { START.call_once(|| {}); }
pub(super) fn begin(root: PathBuf) {
    START.call_once(|| {
        if !room() { return; }
        let (Some(facts), Some(models)) = (stamp(&root.join("facts.json")), stamp(&root.join("entity-models.json"))) else { return };
        let (a, registry) = mpsc::channel();
        let (b, entities) = mpsc::channel();
        *JOB.lock().unwrap() = Some(Pending { root: root.clone(), facts, models, registry: Some(registry), entities: Some(entities) });
        let _ = std::thread::Builder::new().name("Minecraft preload".into()).spawn(move || {
            if let Ok(data) = horizon_world::level::data::load_registry_with_flags(&root)
                && a.send(data).is_err() { return; }
            drop(a);
            if room() && let Ok(doc) = EntityModelDocument::load(&root) {
                let _ = b.send(doc);
            }
        });
    });
}
pub fn discard() { *JOB.lock().unwrap() = None; }
// Called only from loader workers. A quick Play joins work already underway.
pub(crate) fn registry(root: &Path) -> Option<Registry> {
    let mut guard = JOB.lock().unwrap();
    let job = guard.as_mut()?;
    if job.root != root { *guard = None; return None; }
    let rx = job.registry.take()?;
    let expected = job.facts;
    drop(guard);
    let value = rx.recv().ok()?;
    (stamp(&root.join("facts.json"))? == expected).then_some(value)
}
pub(crate) fn entities(root: &Path) -> Option<EntityModelDocument> {
    let mut guard = JOB.lock().unwrap();
    let job = guard.as_mut()?;
    if job.root != root { *guard = None; return None; }
    let rx = job.entities.take()?;
    let expected = job.models;
    drop(guard);
    let value = rx.recv().ok()?;
    (stamp(&root.join("entity-models.json"))? == expected).then_some(value)
}
