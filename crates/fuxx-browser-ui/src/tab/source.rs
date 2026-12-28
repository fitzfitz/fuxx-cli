//! Where the picked elements are in your code: what the page's framework noted, then the scripts and maps it names, read
//! by the page itself. Must not: read or parse on the UI thread; that is `fuxx_browser::source`'s, in the background.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui::BackgroundExecutor;
use serde_json::{Map, Value, json};

use fuxx_browser::pick::Source;
use fuxx_browser::source::{self, Frame, Level, Script};
use fuxx_ui::platform::web_answer::within;

use crate::engine::{Answer, World};

/// How long the page may take for one script and its map.
const SCRIPT_LIMIT: Duration = Duration::from_secs(9);

/// For each marked element of the page (`data-fuxx-pick`, in order), its source as far as it is known: the file only when
/// it is in `root`. `call` runs a script in the page; none: there is no page any more.
pub async fn find(
    call: impl Fn(World, &str, &Map<String, Value>) -> Option<Answer<Value>>,
    root: Option<PathBuf>,
    ex: &BackgroundExecutor,
) -> Vec<Option<Source>> {
    let Some(noted) = call(World::Page, source::sources_js(), &Map::new()) else {
        return vec![];
    };
    let Ok(noted) = within(noted, SCRIPT_LIMIT, ex).await else {
        return vec![];
    };
    let mut scripts: HashMap<String, Arc<Script>> = HashMap::new();
    let mut found = vec![];
    for levels in source::levels(noted) {
        let mut at = None;
        if let Some(root) = &root {
            for level in &levels {
                if let Some(place) = place(level, root, &call, &mut scripts, ex).await {
                    at = Some((level, place));
                    break;
                }
            }
        }
        // Who wrote it where it was found; else whoever is nearest.
        let named = |level: &&Level| !level.component.is_empty();
        let by = at.as_ref().map(|(level, _)| *level).filter(named);
        let component = by.or_else(|| levels.iter().find(named));
        let component = component.map(|level| level.component.clone());
        let (file, line) = at.map_or((None, None), |(_, (file, line))| (Some(file), line));
        found.push((component.is_some() || file.is_some()).then_some(Source {
            component,
            file,
            line,
        }));
    }
    found
}

/// The file of `root` that `level` was written in, and the line where it says so.
async fn place(
    level: &Level,
    root: &Path,
    call: &impl Fn(World, &str, &Map<String, Value>) -> Option<Answer<Value>>,
    scripts: &mut HashMap<String, Arc<Script>>,
    ex: &BackgroundExecutor,
) -> Option<(PathBuf, Option<u32>)> {
    if !level.file.is_empty() {
        let (file, root) = (level.file.clone(), root.to_path_buf());
        let file = ex.spawn(async move { source::workspace_file(&file, "", &root) });
        if let Some(file) = file.await {
            return Some((file, (level.line > 0).then_some(level.line)));
        }
    }
    for frame in source::own_frames(&level.stack) {
        let script = match scripts.get(&frame.url) {
            Some(script) => script.clone(),
            None => {
                let script = Arc::new(read(&frame, call, ex).await?);
                scripts.insert(frame.url.clone(), script.clone());
                script
            }
        };
        let root = root.to_path_buf();
        let place = ex.spawn(async move { source::place(&frame, &script, &root) });
        if let Some(place) = place.await {
            return Some(place);
        }
    }
    None
}

/// The script `frame` is in, as the page reads it; none: there is no page any more. A bundler's own address isn't one.
async fn read(
    frame: &Frame,
    call: &impl Fn(World, &str, &Map<String, Value>) -> Option<Answer<Value>>,
    ex: &BackgroundExecutor,
) -> Option<Script> {
    if !frame.url.starts_with("http") {
        return Some(Script::default());
    }
    let args = Map::from_iter([("url".to_string(), json!(frame.url))]);
    let answer = call(World::Fuxx, source::script_js(), &args)?;
    let script = within(answer, SCRIPT_LIMIT, ex).await.unwrap_or_default();
    Some(serde_json::from_value(script).unwrap_or_default())
}
