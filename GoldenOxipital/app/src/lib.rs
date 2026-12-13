//! Golden Oxipital application: node types and project lifecycle.

extern crate golden_core as golden_engine;

pub mod oxipital;

use golden_core::app::ProjectLifecycle;
use golden_core::node::{Node, NodeData, UserContainerRules};
pub use oxipital::OxipitalEngine;

/// "Engines": the Unity instances this console drives (a show can run several render machines).
pub struct Engines(NodeData);

impl Engines {
    pub const NODE_TYPE: &str = "oxipital_engines";

    pub fn new() -> Self {
        let mut data = NodeData::new("Engines".into());
        data.meta.can_be_disabled = false;
        Self(data)
    }
}

impl Default for Engines {
    fn default() -> Self {
        Self::new()
    }
}

impl Node for Engines {
    fn get_type(&self) -> &str {
        Self::NODE_TYPE
    }
    fn node_data(&self) -> &NodeData {
        &self.0
    }
    fn node_data_mut(&mut self) -> &mut NodeData {
        &mut self.0
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn user_container_rules(&self) -> Option<UserContainerRules> {
        Some(UserContainerRules::new(&[oxipital::engine::NODE_TYPE]))
    }
    fn project_create(node_type: &str) -> Option<Self> {
        (node_type == Self::NODE_TYPE).then(Self::new)
    }
}

golden_core::define_node_enum!(
    pub enum AppNode {
        Engines,
        OxipitalEngine,
    }
);

pub type AppEngine = golden_core::engine::Engine<AppNode>;

impl ProjectLifecycle for AppNode {
    fn application_id() -> &'static str {
        "gamgie.golden-oxipital"
    }

    fn application_display_name() -> &'static str {
        "Golden Oxipital"
    }

    fn application_version() -> &'static str {
        env!("CARGO_PKG_VERSION")
    }

    fn project_file_spec() -> golden_core::app::ProjectFileSpec {
        golden_core::app::ProjectFileSpec::new("Golden Oxipital", "oxipital")
    }

    fn app_data_directory_name() -> &'static str {
        "Golden Oxipital"
    }

    /// Chataigne 2 listens on 42000 and MapGyver on 43000.
    fn oscquery_default_port() -> u16 {
        44000
    }

    fn create_project_root() -> Self {
        golden_core::node::Folder::new("Root").into()
    }

    /// `oxipital.presets {"engine"}` / `oxipital.thumbnail {"engine", "name"}`: the Presets panel's list and pictures.
    /// `oxipital.preview {"engine", "since"}`: the Camera panel polls the latest camera image (and keeps it coming).
    /// `oxipital.stream {"engine": node id, "since": sequence}`: the 3D view polls the latest dancer positions
    /// (the page cannot open its own connection to Unity: the workbench's content security policy only allows
    /// its own host).
    fn query_app_operation(
        engine: &AppEngine,
        namespace: &str,
        operation: &str,
        payload: &serde_json::Value,
    ) -> Option<Result<serde_json::Value, String>> {
        if namespace != "oxipital" || !matches!(operation, "stream" | "preview" | "presets" | "thumbnail") {
            return None;
        }
        let wanted = payload.get("engine").and_then(serde_json::Value::as_u64);
        let found = engine.nodes.iter().find_map(|(id, node)| {
            let engine_node = node.as_any().downcast_ref::<OxipitalEngine>()?;
            (wanted.is_none() || wanted == Some(id.0)).then_some(engine_node)
        });
        let Some(found) = found else {
            return Some(Err("no such Oxipital Engine".to_string()));
        };
        Some(match operation {
            "stream" => {
                let since = payload
                    .get("since")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(u64::MAX);
                Ok(found.stream_snapshot(since))
            }
            "presets" => Ok(found.presets_snapshot()),
            "preview" => {
                let since = payload
                    .get("since")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(u64::MAX);
                Ok(found.preview_snapshot(since))
            }
            _ => {
                let name = payload.get("name").and_then(serde_json::Value::as_str).unwrap_or_default();
                found.thumbnail(name).ok_or_else(|| format!("no thumbnail for {name}"))
            }
        })
    }

    fn initialize_new_project(engine: &mut AppEngine) -> Result<(), String> {
        golden_core::app::add_default_project_nodes(engine);
        let root = engine.root;
        engine.edits.push(golden_core::edit::Edit::AddNodeTree {
            parent: root,
            prev_sibling: None,
            tree: golden_core::edit::NodeTree::new(Engines::new()).with_child(
                golden_core::edit::NodeTree::new(OxipitalEngine::create()).as_user_item(),
            ),
        });
        Ok(())
    }
}
