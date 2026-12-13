//! `Oxipital Engine`: one Unity instance running Oxipital with a LiveServer, mirrored and driven from Golden.

use super::live::{self, LiveNode, Message};
use super::mirror::{self, Bindings, Kind, Plan};
use super::transport::{Incoming, SharedFrame, SharedPreview, Transport};
use golden_core::edit::{Edit, EditCompletion, EditCompletionStatus, EditQueue};
use golden_core::engine::{NodeExecutionRule, NodeWaker};
use golden_core::events::{Event, EventKind};
use golden_core::node::{Node, NodeCreationContext, NodeId};
use golden_core::parameter::{Enum, ParamValue, ParameterEnumDomainPolicy, ParameterEnumOption};
use golden_core::process_ctx::{ProcessCtx, ProcessTreeSnapshot};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

pub const NODE_TYPE: &str = "oxipital_engine";
const WARNING: &str = "oxipital_connection";
const SCENE: &str = "scene";
const NO_PRESET: &str = "none";
/// Messages handled per wake before yielding (the rest on the next wake).
const BUDGET: usize = 512;
/// Restore on connection: how long Golden waits for Unity's groups to come back after its last tree.
const RESTORE_WINDOW: Duration = Duration::from_secs(3);
/// Unity values received this soon after Golden sent its own are stale (sent before Unity got Golden's).
const STALE_AFTER_PUSH: Duration = Duration::from_millis(500);

/// Golden is the master when Unity (re)starts: on a connection, Golden sends its values instead of taking Unity's,
/// managers' counts included, so the groups come back; the values of those groups are sent as they appear.
struct Restore {
    deadline: Instant,
    /// Addresses already sent, with the time (Unity values for them are ignored for a moment).
    pushed: HashMap<String, Instant>,
}

fn preset_options(names: &[String]) -> Vec<ParameterEnumOption> {
    std::iter::once((NO_PRESET.to_string(), "(no preset)".to_string()))
        .chain(names.iter().map(|n| (n.clone(), n.clone())))
        .map(|(id, label)| ParameterEnumOption {
            variant_id: id.clone(),
            value: ParamValue::Enum(id),
            label,
            tags: Vec::new(),
            ordering: None,
        })
        .collect()
}

fn ease_options() -> Vec<ParameterEnumOption> {
    [("smooth", "Smooth"), ("linear", "Linear")]
        .into_iter()
        .map(|(id, label)| ParameterEnumOption {
            variant_id: id.into(),
            value: ParamValue::Enum(id.into()),
            label: label.into(),
            tags: Vec::new(),
            ordering: None,
        })
        .collect()
}

fn one(path: String, value: Value) -> Value {
    let mut map = serde_json::Map::new();
    map.insert(path, value);
    Value::Object(map)
}

#[golden_core::node("oxipital_engine", label = "Oxipital Engine")]
#[children(
    folder(connection, label = "Connection") {
        host: String = "127.0.0.1".to_string() (
            label = "Host",
            description = "Machine running Unity (Oxipital scene in Play mode with a LiveServer)."
        );
        port: i32 = 9020 [1..65535] (label = "Port", description = "LiveServer port.", widget = "text");
        connected: bool = false (label = "Connected", read_only = true);
        status: String = "Not connected".to_string() (label = "Status", read_only = true);
        unity: String = String::new() (label = "Unity", description = "What the LiveServer says about itself.", read_only = true);
    }
    folder(presets, label = "Presets") {
        preset: Enum = "none" (
            label = "Preset",
            description = "Presets saved in the Unity project (StreamingAssets/presets).",
            enum_options = preset_options(&[]),
            enum_domain = ParameterEnumDomainPolicy::Open
        );
        time: f64 = 2.0 [0.0..120.0] (label = "Time", description = "Transition time in seconds.", unit = "s");
        switch_at: f64 = 0.5 [0.0..1.0] (
            label = "Switch At",
            description = "When booleans, enums, gradients and curves switch during the transition (0 = start, 1 = end)."
        );
        ease: Enum = "smooth" (label = "Ease", enum_options = ease_options());
        scope: String = "/".to_string() (
            label = "Scope",
            description = "\"/\" = whole scene (forces, orbs, lights, camera). A group address, e.g. /Ballet/Orb_Groups/Orb_Group_2, saves or loads a group preset (loadable onto another group)."
        );
        new_name: String = String::new() (label = "Save As", description = "Name for Save. Empty: overwrite the selected preset.");
        load: ParamValue = ParamValue::Trigger() (label = "Load");
        save: ParamValue = ParamValue::Trigger() (label = "Save");
        delete: ParamValue = ParamValue::Trigger() (label = "Delete", description = "Deletes the selected preset (or an empty folder, \"Act 1/\").");
        snapshot: ParamValue = ParamValue::Trigger() (label = "Snapshot", description = "New thumbnail of the selected preset: a small screenshot of Unity's Game view.");
        new_folder: ParamValue = ParamValue::Trigger() (label = "New Folder", description = "Creates the folder named in Save As (\"Act 1\", \"Act 1/Part A\").");
        move_preset: ParamValue = ParamValue::Trigger() (label = "Move", description = "Moves the selected preset into the folder named in Save As (ending with /, \"/\" = top), or renames it to that name.");
        last: String = String::new() (label = "Last", read_only = true);
    }
    folder(view, label = "3D View") {
        stream_rate: i32 = 30 [0..60] (
            label = "Stream Rate",
            description = "Dancer positions per second sent to the 3D View panel (0 = off).",
            widget = "text"
        );
        preview_rate: i32 = 10 [0..30] (
            label = "Camera Preview Rate",
            description = "Images per second of Unity's camera in the Camera panel (0 = off). Sent only while the panel is shown.",
            widget = "text"
        );
        preview_width: i32 = 480 [64..1920] (
            label = "Camera Preview Width",
            description = "Width in pixels of the camera preview.",
            widget = "text"
        );
    }
    folder(scene, label = "Scene") {}
)]
pub struct OxipitalEngine {
    #[state(default = Runtime::default())]
    runtime: Runtime,
}

#[derive(Default)]
struct Runtime {
    waker: Option<NodeWaker>,
    transport: Option<Transport>,
    config: Option<(String, u16)>,
    config_dirty: bool,
    tree: Option<LiveNode>,
    /// A rebuild of the mirror is due; `true` = also take Unity's values for existing nodes.
    rebuild: Option<bool>,
    topology: Option<EditCompletion>,
    bind_dirty: bool,
    bindings: Bindings,
    scene: Option<NodeId>,
    /// Values received while the mirror was being rebuilt, applied once it is bound.
    pending_values: Vec<(String, Value)>,
    /// Gradients and curves received from Unity, applied with a snapshot.
    unity_gradients: Vec<(String, Value)>,
    /// Gradients and curves edited in Golden, sent with a snapshot.
    golden_gradients: HashSet<NodeId>,
    /// Last gradient or curve known on each side (comparable key), to send only real edits.
    gradient_keys: HashMap<String, String>,
    /// Last gradient or curve received from Unity (its mode, wrap modes and end tangents are kept).
    structured_last: HashMap<String, Value>,
    preset_catalog: Option<Vec<String>>,
    /// A connection was made: the next full tree decides between restoring Golden's state and taking Unity's.
    restore_armed: bool,
    restore: Option<Restore>,
    /// Lists of allowed strings from Unity (`LISTS`), the choices of dropdown fields.
    lists: mirror::Lists,
    /// Position stream for the 3D view
    frame: SharedFrame,
    stream_groups: Vec<String>,
    /// Camera preview for the Camera panel
    preview: SharedPreview,
    /// Presets as Unity lists them, with their thumbnails, for the Presets panel.
    shelf: PresetShelf,
}

#[derive(Default)]
struct PresetShelf {
    folders: Vec<String>,
    presets: Vec<Value>,
    /// name → (stamp, base64 JPEG)
    thumbnails: HashMap<String, (String, String)>,
}

impl OxipitalEngine {
    /// Latest position frame for the 3D view: `{"groups": [...], "sequence": n, "frame": base64}`.
    pub fn stream_snapshot(&self, since: u64) -> Value {
        use base64::Engine as _;
        let (sequence, frame) = match self.runtime.frame.lock() {
            Ok(latest) if latest.sequence != since => (
                latest.sequence,
                base64::engine::general_purpose::STANDARD.encode(&latest.bytes),
            ),
            Ok(latest) => (latest.sequence, String::new()),
            Err(_) => (0, String::new()),
        };
        json!({ "groups": self.runtime.stream_groups, "sequence": sequence, "frame": frame, "connected": self.connected.get() })
    }

    /// Latest camera image for the Camera panel: `{"sequence", "jpeg": base64 (empty when not newer than since),
    /// "width", "height", "connected", "rate"}`. Polling it is what keeps the preview coming from Unity.
    pub fn preview_snapshot(&self, since: u64) -> Value {
        use base64::Engine as _;
        use std::sync::atomic::Ordering;
        let link = &self.runtime.preview;
        link.last_poll_ms.store(super::transport::now_ms(), Ordering::Relaxed);
        link.rate.store(self.preview_rate.get().clamp(0, 30) as u32, Ordering::Relaxed);
        link.width.store(self.preview_width.get().clamp(64, 1920) as u32, Ordering::Relaxed);
        let (sequence, jpeg, width, height) = match link.frame.lock() {
            Ok(latest) if latest.sequence != since && !latest.jpeg.is_empty() => (
                latest.sequence,
                base64::engine::general_purpose::STANDARD.encode(&latest.jpeg),
                latest.width,
                latest.height,
            ),
            Ok(latest) => (latest.sequence, String::new(), latest.width, latest.height),
            Err(_) => (0, String::new(), 0, 0),
        };
        json!({ "sequence": sequence, "jpeg": jpeg, "width": width, "height": height,
                "connected": self.connected.get(), "rate": self.preview_rate.get() })
    }

    /// The Presets panel's view: `{"connected", "selected", "folders", "presets": [{"name", "scope", "saved",
    /// "thumbnail": stamp}]}`; `thumbnail` is only there once Golden has the picture (see `thumbnail`).
    pub fn presets_snapshot(&self) -> Value {
        let presets: Vec<Value> = self
            .runtime
            .shelf
            .presets
            .iter()
            .map(|p| {
                let mut p = p.clone();
                let name = p.get("name").and_then(Value::as_str).unwrap_or_default().to_string();
                match self.runtime.shelf.thumbnails.get(&name) {
                    Some((stamp, _)) => p["thumbnail"] = json!(stamp),
                    None => {
                        if let Some(o) = p.as_object_mut() {
                            o.remove("thumbnail");
                        }
                    }
                }
                p
            })
            .collect();
        json!({
            "connected": self.connected.get(),
            "selected": self.preset.get_ref().as_str(),
            "time": self.time.get(),
            "folders": self.runtime.shelf.folders,
            "presets": presets,
        })
    }

    /// `{"stamp", "jpeg": base64}` of a preset's thumbnail.
    pub fn thumbnail(&self, name: &str) -> Option<Value> {
        self.runtime
            .shelf
            .thumbnails
            .get(name)
            .map(|(stamp, jpeg)| json!({ "stamp": stamp, "jpeg": jpeg }))
    }

    fn receive_preset_list(&mut self, data: &Value) {
        let items = data.as_array().cloned().unwrap_or_default();
        let (folders, presets): (Vec<Value>, Vec<Value>) = items
            .into_iter()
            .partition(|i| i.get("folder").and_then(Value::as_bool).unwrap_or(false));
        let name_of = |v: &Value| v.get("name").and_then(Value::as_str).map(str::to_string);
        let names: Vec<String> = presets.iter().filter_map(name_of).collect();
        // Ask for the thumbnails that are new or changed, forget those of deleted presets
        for p in &presets {
            let (Some(name), Some(stamp)) = (name_of(p), p.get("thumbnail").and_then(Value::as_str)) else {
                continue;
            };
            if self.runtime.shelf.thumbnails.get(&name).map(|(s, _)| s.as_str()) != Some(stamp) {
                self.send("PRESET_THUMBNAIL", json!({ "name": name }));
            }
        }
        self.runtime
            .shelf
            .thumbnails
            .retain(|name, _| names.contains(name));
        self.runtime.shelf.folders = folders.iter().filter_map(name_of).collect();
        self.runtime.shelf.presets = presets;
        self.runtime.preset_catalog = Some(names);
    }

    fn wake(&self) {
        if let Some(waker) = &self.runtime.waker {
            let _ = waker.wake();
        }
    }

    fn send(&self, name: &str, data: Value) {
        if let Some(transport) = &self.runtime.transport {
            transport.send(live::command(name, data));
        }
    }

    fn configure(&mut self, ctx: &mut ProcessCtx, enabled: bool) {
        self.runtime.config_dirty = false;
        let config = enabled.then(|| {
            (
                self.host.get_ref().trim().to_string(),
                self.port.get().clamp(1, 65535) as u16,
            )
        });
        if config == self.runtime.config && (config.is_none() || self.runtime.transport.is_some()) {
            return;
        }
        self.runtime.transport = None;
        self.runtime.config = config.clone();
        self.set_connected(
            ctx,
            false,
            if enabled { "Connecting..." } else { "Disabled" },
        );
        let (Some((host, port)), Some(waker)) = (config, self.runtime.waker.clone()) else {
            return;
        };
        self.runtime.transport = Some(Transport::start(
            host,
            port,
            self.runtime.frame.clone(),
            self.runtime.preview.clone(),
            move || {
                let _ = waker.wake();
            },
        ));
    }

    fn set_connected(&mut self, ctx: &mut ProcessCtx, connected: bool, status: &str) {
        if self.connected.get() != connected {
            self.connected.set(ctx, connected);
        }
        if self.status.get_ref() != status {
            self.status.set(ctx, status.to_string());
        }
        if connected || status == "Disabled" || status == "Connecting..." {
            ctx.clear_node_warning(self.id(), Some(WARNING));
        } else {
            ctx.set_node_warning_with(self.id(), Some(WARNING), status.to_string(), None);
        }
    }

    fn receive(&mut self, ctx: &mut ProcessCtx) {
        let mut batch = Vec::new();
        if let Some(transport) = &self.runtime.transport {
            while batch.len() < BUDGET {
                match transport.incoming.try_recv() {
                    Ok(item) => batch.push(item),
                    Err(_) => break,
                }
            }
        }
        let more = batch.len() == BUDGET;
        for item in batch {
            match item {
                Incoming::Connected => {
                    self.set_connected(ctx, true, "Connected");
                    self.runtime.restore_armed = true;
                    self.runtime.restore = None;
                    self.send("STREAM", json!(self.stream_rate.get().clamp(0, 60)));
                }
                Incoming::Disconnected(reason) => {
                    self.set_connected(ctx, false, &reason);
                    self.runtime.pending_values.clear();
                    self.runtime.restore = None;
                }
                Incoming::Message(Message::Tree(node)) => self.receive_tree(node),
                Incoming::Message(Message::Other { command, data }) => {
                    self.receive_message(ctx, &command, data)
                }
            }
        }
        if more {
            self.wake();
        }
    }

    fn receive_tree(&mut self, node: LiveNode) {
        let path = if node.full_path.is_empty() {
            "/".to_string()
        } else {
            node.full_path.clone()
        };
        if path == "/" {
            self.runtime.tree = Some(node);
            self.runtime.rebuild = Some(true);
        } else if let Some(tree) = &mut self.runtime.tree {
            if tree.replace(&path, node) {
                self.runtime.rebuild.get_or_insert(false);
            }
        }
        // Groups are coming back while restoring: wait for the rest
        if self.runtime.restore.is_some() {
            self.extend_restore();
        }
    }

    fn extend_restore(&mut self) {
        let deadline = Instant::now() + RESTORE_WINDOW;
        if let Some(restore) = &mut self.runtime.restore {
            restore.deadline = restore.deadline.max(deadline);
        }
        if let Some(waker) = self.runtime.waker.clone() {
            std::thread::spawn(move || {
                std::thread::sleep(RESTORE_WINDOW + Duration::from_millis(50));
                let _ = waker.wake();
            });
        }
    }

    /// True when a Unity value for `path` must not overwrite Golden's (Golden has just sent its own).
    fn stale(&self, path: &str) -> bool {
        self.runtime
            .restore
            .as_ref()
            .and_then(|r| r.pushed.get(path))
            .is_some_and(|t| t.elapsed() < STALE_AFTER_PUSH)
    }

    /// Sends Golden's value of every bound field not sent yet in this restore; returns the addresses sent.
    fn push_restore(&mut self, snapshot: &ProcessTreeSnapshot) -> HashSet<String> {
        let mut sent = HashSet::new();
        let Some(restore) = &mut self.runtime.restore else {
            return sent;
        };
        let now = Instant::now();
        let mut values = serde_json::Map::new();
        for (node, bound) in &self.runtime.bindings.by_node {
            if !bound.writable || restore.pushed.contains_key(&bound.path) {
                continue;
            }
            let value = if mirror::is_structured(bound.kind) {
                let last = self.runtime.structured_last.get(&bound.path);
                let Some(value) = mirror::structured_value(bound.kind, snapshot, *node, last) else {
                    continue;
                };
                self.runtime
                    .gradient_keys
                    .insert(bound.path.clone(), mirror::structured_key(bound.kind, &value));
                value
            } else {
                let Some(current) = snapshot.node(*node).and_then(|n| n.param_value.as_ref()) else {
                    continue;
                };
                let Some(value) = mirror::from_param(bound.kind, current, &bound.enums) else {
                    continue;
                };
                value
            };
            restore.pushed.insert(bound.path.clone(), now);
            sent.insert(bound.path.clone());
            if let Some(tree) = &mut self.runtime.tree {
                tree.set_value(&bound.path, value.clone());
            }
            values.insert(bound.path.clone(), value);
        }
        if !values.is_empty() {
            if std::env::var_os("GOLDEN_OXIPITAL_TRACE").is_some() {
                eprintln!("Golden Oxipital: restore sends {} values", values.len());
            }
            self.send("SET", Value::Object(values));
        }
        sent
    }

    fn receive_message(&mut self, ctx: &mut ProcessCtx, command: &str, data: Value) {
        match command {
            "VALUES" => {
                let Value::Object(values) = data else { return };
                let rebuilding = self.runtime.rebuild.is_some()
                    || self.runtime.topology.is_some()
                    || self.runtime.bind_dirty;
                if std::env::var_os("GOLDEN_OXIPITAL_TRACE").is_some() {
                    eprintln!(
                        "Golden Oxipital: VALUES x{} rebuilding={rebuilding}",
                        values.len()
                    );
                }
                for (path, value) in values {
                    if self.stale(&path) {
                        continue;
                    }
                    if let Some(tree) = &mut self.runtime.tree {
                        tree.set_value(&path, value.clone());
                    }
                    if rebuilding {
                        self.runtime.pending_values.push((path, value));
                    } else {
                        self.apply_value(ctx, &path, value);
                    }
                }
            }
            "PATH_ADDED" => {
                if let Some(path) = data.as_str() {
                    self.send("GET", json!(path));
                }
            }
            "PATH_REMOVED" => {
                if let (Some(path), Some(tree)) = (data.as_str(), &mut self.runtime.tree) {
                    if tree.remove(path) {
                        self.runtime.rebuild.get_or_insert(false);
                    }
                }
            }
            "PRESET_LIST" => self.receive_preset_list(&data),
            "PRESET_THUMBNAIL" => {
                let field = |k: &str| data.get(k).and_then(Value::as_str).map(str::to_string);
                if let (Some(name), Some(stamp), Some(jpeg)) = (field("name"), field("stamp"), field("jpeg")) {
                    self.runtime.shelf.thumbnails.insert(name, (stamp, jpeg));
                }
            }
            "PRESET_SAVED" | "PRESET_LOADING" => {
                let verb = if command == "PRESET_SAVED" {
                    "Saved"
                } else {
                    "Loading"
                };
                let name = data.get("name").and_then(Value::as_str).unwrap_or("?");
                let count = data.get("values").and_then(Value::as_i64).unwrap_or(0);
                self.last
                    .set(ctx, format!("{verb} \"{name}\" ({count} values)"));
            }
            "HOST_INFO" => {
                let name = data
                    .get("NAME")
                    .and_then(Value::as_str)
                    .unwrap_or("Oxipital Live");
                let protocol = data
                    .get("OXI_PROTOCOL")
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                self.unity.set(ctx, format!("{name}, protocol {protocol}"));
                // The 3D view panel asks for the stream itself; nothing to do here.
            }
            "LISTS" => {
                if let Ok(lists) = serde_json::from_value::<mirror::Lists>(data) {
                    if lists != self.runtime.lists {
                        self.runtime.lists = lists;
                        // Reconcile updates the dropdowns' options
                        self.runtime.rebuild.get_or_insert(false);
                    }
                }
            }
            "STREAM_LAYOUT" => {
                self.runtime.stream_groups = data
                    .get("groups")
                    .and_then(Value::as_array)
                    .map(|g| {
                        g.iter()
                            .filter_map(|v| v.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default();
            }
            "ERROR" => {
                let message = data
                    .as_str()
                    .map(str::to_string)
                    .unwrap_or_else(|| data.to_string());
                golden_core::logwarning!(origin = self.id(); format!("Unity: {message}"));
                self.last.set(ctx, format!("Error: {message}"));
            }
            _ => {}
        }
    }

    fn apply_value(&mut self, ctx: &mut ProcessCtx, path: &str, value: Value) {
        let Some(&node) = self.runtime.bindings.by_path.get(path) else {
            return;
        };
        let Some(bound) = self.runtime.bindings.by_node.get(&node) else {
            return;
        };
        if mirror::is_structured(bound.kind) {
            self.runtime.unity_gradients.push((path.to_string(), value));
            self.wake();
            return;
        }
        if bound.kind == Kind::Trigger {
            return;
        }
        let value = mirror::to_param(bound.kind, &value, &bound.enums);
        if std::env::var_os("GOLDEN_OXIPITAL_TRACE").is_some() {
            eprintln!("Golden Oxipital: {path} <- {value:?}");
        }
        ctx.set_param_from(
            self.id(),
            node,
            value,
            golden_core::parameter::ParameterEventBehaviour::Coalesce,
        );
    }

    fn scene_folder(&mut self, snapshot: &ProcessTreeSnapshot) -> Option<NodeId> {
        if let Some(scene) = self.runtime.scene.filter(|s| snapshot.node(*s).is_some()) {
            return Some(scene);
        }
        self.runtime.scene = snapshot.find_child_by_decl_id(self.id(), SCENE);
        self.runtime.scene
    }

    fn update_mirror(&mut self, ctx: &mut ProcessCtx, snapshot: &ProcessTreeSnapshot) {
        if let Some(receipt) = &self.runtime.topology {
            match receipt.status() {
                EditCompletionStatus::Pending => {
                    self.wake();
                    return;
                }
                EditCompletionStatus::Failed => {
                    golden_core::logwarning!(origin = self.id(); "Some scene nodes could not be created; retrying");
                    self.runtime.rebuild.get_or_insert(false);
                }
                EditCompletionStatus::Applied => {}
            }
            self.runtime.topology = None;
            self.runtime.bind_dirty = true;
        }
        let Some(scene) = self.scene_folder(snapshot) else {
            return;
        };
        if self.runtime.restore_armed && self.runtime.rebuild == Some(true) {
            // First full tree of a connection: a Golden project that already mirrors a scene is the master
            self.runtime.restore_armed = false;
            let known = snapshot.child_ids_slice(scene).iter().any(|c| {
                snapshot
                    .node(*c)
                    .is_some_and(|n| n.decl_id.starts_with(mirror::NODE))
            });
            if known {
                self.runtime.rebuild = Some(false);
                self.runtime.restore = Some(Restore {
                    deadline: Instant::now() + RESTORE_WINDOW,
                    pushed: HashMap::new(),
                });
                self.extend_restore();
            }
        }
        if let Some(restore) = &self.runtime.restore {
            if Instant::now() >= restore.deadline {
                // Restore over: what Unity still does not have goes
                self.runtime.restore = None;
                self.runtime.rebuild.get_or_insert(false);
            }
        }
        if let (Some(pull), Some(tree)) = (self.runtime.rebuild.take(), &self.runtime.tree) {
            let mut plan = Plan {
                source: self.id(),
                snapshot,
                pull,
                prune: self.runtime.restore.is_none(),
                lists: &self.runtime.lists,
                edits: EditQueue::new(),
            };
            plan.reconcile(scene, &mirror::sectioned(tree));
            let mut edits = plan.edits;
            let receipt = edits.completion();
            let edits = edits.drain();
            self.runtime.bind_dirty = true;
            if !edits.is_empty() {
                self.runtime.topology = Some(receipt);
                ctx.edits.pending.extend(edits);
                self.wake();
                return;
            }
        }
        if self.runtime.bind_dirty {
            self.runtime.bind_dirty = false;
            if let Some(tree) = &self.runtime.tree {
                self.runtime.bindings = mirror::bind(snapshot, scene, &mirror::sectioned(tree));
                for (path, node) in &self.runtime.bindings.by_path {
                    if !self.runtime.bindings.structured.contains_key(node) {
                        continue;
                    }
                    let Some(kind) = self.runtime.bindings.by_node.get(node).map(|b| b.kind) else {
                        continue;
                    };
                    if let Some(value) = tree.find(path).and_then(LiveNode::first_value) {
                        self.runtime
                            .gradient_keys
                            .insert(path.clone(), mirror::structured_key(kind, value));
                        self.runtime.structured_last.insert(path.clone(), value.clone());
                    }
                }
            }
            let sent = self.push_restore(snapshot);
            for (path, value) in std::mem::take(&mut self.runtime.pending_values) {
                if sent.contains(&path) {
                    continue; // received before Golden's value was sent: older
                }
                self.apply_value(ctx, &path, value);
            }
        }
    }

    fn update_gradients(&mut self, ctx: &mut ProcessCtx, snapshot: &ProcessTreeSnapshot) {
        for (path, value) in std::mem::take(&mut self.runtime.unity_gradients) {
            let Some(&node) = self.runtime.bindings.by_path.get(&path) else {
                continue;
            };
            let Some(kind) = self.runtime.bindings.by_node.get(&node).map(|b| b.kind) else {
                continue;
            };
            self.runtime
                .gradient_keys
                .insert(path.clone(), mirror::structured_key(kind, &value));
            self.runtime.structured_last.insert(path.clone(), value.clone());
            let mut edits = EditQueue::new();
            mirror::update_structured(kind, &mut edits, self.id(), snapshot, node, &value);
            ctx.edits.pending.extend(edits.drain());
        }
        for node in std::mem::take(&mut self.runtime.golden_gradients) {
            let Some(path) = self.runtime.bindings.structured.get(&node).cloned() else {
                continue;
            };
            let Some(kind) = self.runtime.bindings.by_node.get(&node).map(|b| b.kind) else {
                continue;
            };
            let last = self.runtime.structured_last.get(&path);
            let Some(value) = mirror::structured_value(kind, snapshot, node, last) else {
                continue;
            };
            let key = mirror::structured_key(kind, &value);
            if self.runtime.gradient_keys.get(&path) == Some(&key) {
                continue;
            }
            self.runtime.gradient_keys.insert(path.clone(), key);
            if let Some(tree) = &mut self.runtime.tree {
                tree.set_value(&path, value.clone());
            }
            self.send("SET", one(path, value));
        }
    }

    fn publish_presets(&mut self, ctx: &mut ProcessCtx, snapshot: &ProcessTreeSnapshot) {
        let Some(names) = self.runtime.preset_catalog.take() else {
            return;
        };
        let id = self.preset.id();
        let Some(node) = snapshot.node(id) else {
            return;
        };
        let Some(ParamValue::Enum(selected)) = &node.param_value else {
            return;
        };
        let options = preset_options(&names);
        let selected_value = (!names.contains(selected) && selected != NO_PRESET)
            .then(|| ParamValue::Enum(NO_PRESET.into()));
        ctx.edits.push(Edit::SetParamEnumOptions {
            node: id,
            expected_uuid: node.uuid,
            expected_value: ParamValue::Enum(selected.clone()),
            selected_value,
            options: options.into(),
        });
    }

    /// Oxipital Core's OrbVFX has 4 force slots: a 5th force group is created but moves nothing. Said, not refused
    /// (another VFX could have more slots).
    fn warn_force_slots(&mut self, ctx: &mut ProcessCtx, manager: &str) {
        const SLOTS: f64 = 4.0;
        let count = self
            .runtime
            .tree
            .as_ref()
            .and_then(|tree| tree.find(&format!("{manager}/StandardForceManager/count")))
            .and_then(LiveNode::first_value)
            .and_then(Value::as_f64);
        if count.is_some_and(|c| c >= SLOTS) {
            let message = format!(
                "Force Group {} will have no effect: Oxipital's OrbVFX has {SLOTS} force slots",
                count.unwrap_or(SLOTS) as i64 + 1
            );
            golden_core::logwarning!(origin = self.id(); message.clone());
            self.last.set(ctx, message);
        }
    }

    fn gradient_of(&self, snapshot: &ProcessTreeSnapshot, node: NodeId) -> Option<NodeId> {
        // A stop parameter's parent is the stop, whose parent is the gradient; a curve key parameter's parent is the
        // key, and an easing parameter's parent is the easing, whose parent is the key
        let mut current = Some(node);
        for _ in 0..4 {
            let id = current?;
            if self.runtime.bindings.structured.contains_key(&id) {
                return Some(id);
            }
            current = snapshot.node(id)?.parent;
        }
        None
    }

    fn preset_command(&mut self, param: NodeId) -> bool {
        let selected = self.preset.get_ref().as_str().to_string();
        let scope = match self.scope.get_ref().trim() {
            "" => "/".to_string(),
            s => s.to_string(),
        };
        if param == self.load.id() {
            if selected != NO_PRESET {
                self.send(
                    "PRESET_LOAD",
                    json!({
                        "name": selected,
                        "time": self.time.get(),
                        "scope": scope,
                        "switchAt": self.switch_at.get(),
                        "ease": self.ease.get_ref().as_str(),
                    }),
                );
            }
        } else if param == self.save.id() {
            let name = match self.new_name.get_ref().trim() {
                "" if selected != NO_PRESET => selected,
                "" => return true,
                n => n.to_string(),
            };
            self.send("PRESET_SAVE", json!({ "name": name, "scope": scope }));
        } else if param == self.delete.id() {
            if selected != NO_PRESET {
                self.send("PRESET_DELETE", json!({ "name": selected }));
            }
        } else if param == self.snapshot.id() {
            if selected != NO_PRESET {
                self.send("PRESET_SNAPSHOT", json!({ "name": selected }));
            }
        } else if param == self.new_folder.id() {
            let name = self.new_name.get_ref().trim().trim_matches('/').to_string();
            if !name.is_empty() {
                self.send("PRESET_FOLDER", json!({ "name": name }));
            }
        } else if param == self.move_preset.id() {
            let dest = self.new_name.get_ref().trim().to_string();
            if selected != NO_PRESET && !dest.is_empty() {
                let to = if dest.ends_with('/') {
                    let folder = dest.trim_matches('/');
                    let base = selected.rsplit('/').next().unwrap_or(&selected);
                    if folder.is_empty() { base.to_string() } else { format!("{folder}/{base}") }
                } else {
                    dest
                };
                if to != selected {
                    self.send("PRESET_MOVE", json!({ "name": selected, "to": to }));
                }
            }
        } else {
            return false;
        }
        true
    }

    fn needs_snapshot(&self) -> bool {
        self.runtime.config_dirty
            || self.runtime.transport.is_none()
            || self.runtime.rebuild.is_some()
            || self.runtime.topology.is_some()
            || self.runtime.bind_dirty
            || self.runtime.preset_catalog.is_some()
            || !self.runtime.unity_gradients.is_empty()
            || !self.runtime.golden_gradients.is_empty()
            || self.runtime.restore.is_some()
    }
}

#[golden_core::node("oxipital_engine", from_struct)]
impl Node for OxipitalEngine {
    fn on_node_ready(&mut self, ctx: &mut ProcessCtx, _creation: NodeCreationContext) {
        match ctx.node_waker() {
            Ok(waker) => {
                self.runtime.waker = Some(waker);
                self.runtime.config_dirty = true;
                self.wake();
            }
            Err(error) => self.set_connected(ctx, false, &error.to_string()),
        }
    }

    fn on_worker_wake(&mut self, ctx: &mut ProcessCtx) {
        let snapshot = ctx.tree_snapshot_arc();
        if self.runtime.config_dirty || self.runtime.transport.is_none() {
            if let Some(snapshot) = &snapshot {
                let enabled = snapshot.node(self.id()).is_some_and(|n| n.enabled);
                self.configure(ctx, enabled);
            }
        }
        self.receive(ctx);
        match &snapshot {
            Some(snapshot) => {
                self.update_mirror(ctx, snapshot);
                if self.runtime.topology.is_none() && !self.runtime.bind_dirty {
                    self.update_gradients(ctx, snapshot);
                }
                self.publish_presets(ctx, snapshot);
            }
            None if self.needs_snapshot() => self.wake(),
            None => {}
        }
    }

    fn worker_wake_requires_tree_snapshot(&self) -> bool {
        self.needs_snapshot()
    }

    fn destroy(&mut self, _ctx: &mut ProcessCtx) {
        self.runtime.transport = None;
        self.runtime.waker = None;
    }

    fn needs_update(&self) -> bool {
        false
    }

    fn execution_rule(&self) -> NodeExecutionRule {
        NodeExecutionRule::passive()
    }

    fn on_effective_enabled_changed(&mut self, ctx: &mut ProcessCtx, enabled: bool) {
        if enabled {
            self.runtime.config_dirty = true;
            self.wake();
        } else {
            self.runtime.transport = None;
            self.runtime.config = None;
            self.set_connected(ctx, false, "Disabled");
        }
    }

    fn child_event_interest_depth(&self, event: &Event) -> u32 {
        match event.kind {
            EventKind::ParamChanged { .. }
            | EventKind::ChildAdded { .. }
            | EventKind::ChildRemoved { .. } => u32::MAX,
            _ => 0,
        }
    }

    fn on_child_added(&mut self, ctx: &mut ProcessCtx, parent: NodeId, _child: NodeId) {
        if self.runtime.bindings.structured.is_empty() {
            return;
        }
        // A stop or key added to a gradient / curve, or a parameter added to a new key (its values arrive then)
        if let Some(snapshot) = ctx.tree_snapshot_arc() {
            if let Some(owner) = self.gradient_of(&snapshot, parent) {
                self.runtime.golden_gradients.insert(owner);
                self.wake();
            }
        }
    }

    fn on_child_removed(&mut self, _ctx: &mut ProcessCtx, parent: NodeId, _child: NodeId) {
        if self.runtime.bindings.structured.contains_key(&parent) {
            self.runtime.golden_gradients.insert(parent);
            self.wake();
        }
    }

    fn on_param_change(&mut self, ctx: &mut ProcessCtx, param: NodeId, _old: ParamValue) {
        let Some(EventKind::ParamChanged {
            new_value, source, ..
        }) = ctx.current_event().map(|e| &e.kind)
        else {
            return;
        };
        if *source == Some(self.id()) {
            return;
        }
        let value = new_value.clone();
        if param == self.stream_rate.id() {
            self.send("STREAM", json!(self.stream_rate.get().clamp(0, 60)));
            return;
        }
        if param == self.host.id() || param == self.port.id() {
            self.runtime.config_dirty = true;
            self.wake();
            return;
        }
        if self.preset_command(param) {
            return;
        }
        if let Some(path) = self.runtime.bindings.add.get(&param).cloned() {
            self.warn_force_slots(ctx, &path);
            self.send("ADD", json!(path));
            return;
        }
        if let Some((path, field, value)) = self.runtime.bindings.add_typed.get(&param).cloned() {
            self.warn_force_slots(ctx, &path);
            self.send("ADD", json!({ "path": path, "set": { field.as_str(): value } }));
            return;
        }
        if let Some(path) = self.runtime.bindings.remove.get(&param) {
            self.send("REMOVE", json!(path));
            return;
        }
        if let Some(bound) = self.runtime.bindings.by_node.get(&param) {
            if bound.kind == Kind::Trigger {
                self.send("CALL", json!(bound.path));
            } else if let Some(json_value) = mirror::from_param(bound.kind, &value, &bound.enums) {
                let path = bound.path.clone();
                if let Some(tree) = &mut self.runtime.tree {
                    tree.set_value(&path, json_value.clone());
                }
                self.send("SET", one(path, json_value));
            }
            return;
        }
        if !self.runtime.bindings.structured.is_empty() {
            if let Some(snapshot) = ctx.tree_snapshot_arc() {
                if let Some(gradient) = self.gradient_of(&snapshot, param) {
                    self.runtime.golden_gradients.insert(gradient);
                    self.wake();
                }
            }
        }
    }

    fn project_create(node_type: &str) -> Option<Self> {
        (node_type == NODE_TYPE).then(Self::create)
    }
}
