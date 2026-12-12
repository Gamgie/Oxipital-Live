//! Oxipital Live protocol (Unity side: `com.gamgie.oxipital.live`, see its PROTOCOL.md).
//!
//! The scene arrives as OSCQuery JSON. Its `CONTENTS` objects are read in their written order (the order of the
//! fields in the Unity components), which `serde_json::Value` would lose without `preserve_order`.

use serde::Deserialize;
use serde::de::{self, Deserializer, IgnoredAny, MapAccess, Visitor};
use serde_json::Value;
use std::fmt;

/// One node of the Unity scene tree.
#[derive(Debug, Default, Clone)]
pub struct LiveNode {
    pub full_path: String,
    pub contents: Vec<(String, LiveNode)>,
    pub type_tag: Option<String>,
    pub kind: Option<String>,
    pub access: Option<i64>,
    pub value: Option<Value>,
    pub range: Option<Value>,
    pub enums: Option<Value>,
    pub description: Option<String>,
    /// Name of a list of allowed strings (`OXI_OPTIONS`), sent apart in `LISTS`.
    pub options: Option<String>,
    /// The C# `[Header]` the field is under (`OXI_HEADER`): its section in the inspector.
    pub header: Option<String>,
    /// A section folder made by Golden Oxipital (not a Unity object): it adds no segment to the addresses.
    pub section: bool,
}

impl LiveNode {
    /// A parameter (leaf with a type), as opposed to a container.
    pub fn is_parameter(&self) -> bool {
        self.type_tag.is_some() && self.kind.as_deref() != Some("component")
    }

    /// The first value of `VALUE` (the protocol wraps it in a one-element array).
    pub fn first_value(&self) -> Option<&Value> {
        match &self.value {
            Some(Value::Array(values)) => values.first(),
            _ => None,
        }
    }

    pub fn child(&self, name: &str) -> Option<&LiveNode> {
        self.contents
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, c)| c)
    }

    /// Finds a node by its full address ("/" = this node when it is the root).
    pub fn find(&self, path: &str) -> Option<&LiveNode> {
        let mut node = self;
        for segment in path.split('/').filter(|s| !s.is_empty()) {
            node = node.child(segment)?;
        }
        Some(node)
    }

    /// Replaces (or inserts) the node at `path`; its parent must exist. Returns false when it does not.
    pub fn replace(&mut self, path: &str, replacement: LiveNode) -> bool {
        let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        let Some((last, parents)) = segments.split_last() else {
            *self = replacement;
            return true;
        };
        let mut node = self;
        for segment in parents {
            match node.contents.iter_mut().find(|(n, _)| n == segment) {
                Some((_, child)) => node = child,
                None => return false,
            }
        }
        match node.contents.iter_mut().find(|(n, _)| n == last) {
            Some((_, child)) => *child = replacement,
            None => node.contents.push(((*last).to_string(), replacement)),
        }
        true
    }

    /// Removes the node at `path`. Returns whether it existed.
    pub fn remove(&mut self, path: &str) -> bool {
        let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        let Some((last, parents)) = segments.split_last() else {
            return false;
        };
        let mut node = self;
        for segment in parents {
            match node.contents.iter_mut().find(|(n, _)| n == segment) {
                Some((_, child)) => node = child,
                None => return false,
            }
        }
        let before = node.contents.len();
        node.contents.retain(|(n, _)| n != last);
        before != node.contents.len()
    }

    /// Sets the cached value of a parameter (kept so a later rebuild does not bring back an old value).
    pub fn set_value(&mut self, path: &str, value: Value) {
        let mut node = self;
        for segment in path.split('/').filter(|s| !s.is_empty()) {
            match node.contents.iter_mut().find(|(n, _)| n == segment) {
                Some((_, child)) => node = child,
                None => return,
            }
        }
        node.value = Some(Value::Array(vec![value]));
    }
}

impl<'de> Deserialize<'de> for LiveNode {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_map(NodeVisitor)
    }
}

struct NodeVisitor;

impl<'de> Visitor<'de> for NodeVisitor {
    type Value = LiveNode;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("an OSCQuery node")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<LiveNode, A::Error> {
        let mut node = LiveNode::default();
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "FULL_PATH" => node.full_path = map.next_value()?,
                "CONTENTS" => node.contents = map.next_value::<Ordered>()?.0,
                "TYPE" => node.type_tag = Some(map.next_value()?),
                "OXI_KIND" => node.kind = Some(map.next_value()?),
                "ACCESS" => node.access = Some(map.next_value()?),
                "VALUE" => node.value = Some(map.next_value()?),
                "RANGE" => node.range = Some(map.next_value()?),
                "OXI_ENUM" => node.enums = Some(map.next_value()?),
                "DESCRIPTION" => node.description = Some(map.next_value()?),
                "OXI_OPTIONS" => node.options = Some(map.next_value()?),
                "OXI_HEADER" => node.header = Some(map.next_value()?),
                _ => {
                    map.next_value::<IgnoredAny>()?;
                }
            }
        }
        Ok(node)
    }
}

struct Ordered(Vec<(String, LiveNode)>);

impl<'de> Deserialize<'de> for Ordered {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Ordered;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("OSCQuery CONTENTS")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Ordered, A::Error> {
                let mut items = Vec::new();
                while let Some((key, value)) = map.next_entry::<String, LiveNode>()? {
                    items.push((key, value));
                }
                Ok(Ordered(items))
            }
        }
        deserializer.deserialize_map(V)
    }
}

/// A message from Unity: `{"COMMAND": "...", "DATA": ...}`. `TREE` data is parsed as a [`LiveNode`] (ordered).
#[derive(Debug)]
pub enum Message {
    Tree(LiveNode),
    Other { command: String, data: Value },
}

impl<'de> Deserialize<'de> for Message {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Message;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an Oxipital Live message")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Message, A::Error> {
                let mut command: Option<String> = None;
                let mut tree: Option<LiveNode> = None;
                let mut data = Value::Null;
                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "COMMAND" => command = Some(map.next_value()?),
                        // Unity writes COMMAND first: a TREE is then read in order
                        "DATA" if command.as_deref() == Some("TREE") => {
                            tree = Some(map.next_value()?)
                        }
                        "DATA" => data = map.next_value()?,
                        _ => {
                            map.next_value::<IgnoredAny>()?;
                        }
                    }
                }
                let command = command.ok_or_else(|| de::Error::missing_field("COMMAND"))?;
                Ok(match tree {
                    Some(tree) => Message::Tree(tree),
                    None => Message::Other { command, data },
                })
            }
        }
        deserializer.deserialize_map(V)
    }
}

/// Builds a client command.
pub fn command(name: &str, data: Value) -> String {
    serde_json::json!({ "COMMAND": name, "DATA": data }).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tree_keeps_order_and_replaces() {
        let text = r#"{"COMMAND":"TREE","DATA":{"FULL_PATH":"/","CONTENTS":{
            "Zeta":{"FULL_PATH":"/Zeta","CONTENTS":{"C":{"FULL_PATH":"/Zeta/C","OXI_KIND":"component","CONTENTS":{
                "b":{"FULL_PATH":"/Zeta/C/b","TYPE":"f","OXI_KIND":"float","ACCESS":3,"VALUE":[1.5]},
                "a":{"FULL_PATH":"/Zeta/C/a","TYPE":"T","OXI_KIND":"bool","ACCESS":3,"VALUE":[1]}}}}},
            "Alpha":{"FULL_PATH":"/Alpha","CONTENTS":{}}}}}"#;
        let Message::Tree(mut root) = serde_json::from_str::<Message>(text).unwrap() else {
            panic!()
        };
        assert_eq!(root.contents[0].0, "Zeta");
        let c = root.find("/Zeta/C").unwrap();
        assert!(!c.is_parameter());
        assert_eq!(
            c.contents
                .iter()
                .map(|(n, _)| n.as_str())
                .collect::<Vec<_>>(),
            ["b", "a"]
        );
        assert_eq!(
            root.find("/Zeta/C/b").unwrap().first_value(),
            Some(&serde_json::json!(1.5))
        );
        assert!(root.replace(
            "/Alpha/New",
            LiveNode {
                full_path: "/Alpha/New".into(),
                ..Default::default()
            }
        ));
        assert!(root.find("/Alpha/New").is_some());
        assert!(root.remove("/Zeta/C/a"));
        assert!(root.find("/Zeta/C/a").is_none());
        root.set_value("/Zeta/C/b", serde_json::json!(3));
        assert_eq!(
            root.find("/Zeta/C/b").unwrap().first_value(),
            Some(&serde_json::json!(3))
        );
        let other: Message =
            serde_json::from_str(r#"{"COMMAND":"VALUES","DATA":{"/a":1}}"#).unwrap();
        assert!(matches!(other, Message::Other { ref command, .. } if command == "VALUES"));
    }
}
