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
