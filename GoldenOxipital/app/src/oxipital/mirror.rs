//! Mirror of the Unity scene as Golden nodes: one folder per GameObject and component, one parameter per field.
//!
//! Golden nodes are found again by their `decl_id` (`oxn:<name>` for a container, `oxp:<name>` for a value), so a
//! reconnection or a structure change only adds and removes what changed: the other nodes keep their identity, and
//! the dashboards and mappings that point at them keep working, also after the project is saved and reopened.

use super::live::LiveNode;
use golden_core::color::Color;
use golden_core::edit::{Edit, EditQueue, NodeTree};
use golden_core::node::{
    CurveEasing, CurveHandle, CurveKeyNode, CurveNode, DeclId, Folder, GradientInterpolation, GradientNode,
    GradientStopNode, Node, NodeId, NodeMetaPatch, curve_from_snapshot, gradient_from_snapshot,
};
use golden_core::parameter::{
    ParamValue, Parameter, ParameterChangeCheck, ParameterConstraints, ParameterEnumDomainPolicy,
    ParameterEnumOption,
    ParameterEventBehaviour, RangeConstraint,
};
use golden_core::process_ctx::ProcessTreeSnapshot;
use serde_json::{Value, json};
use std::collections::HashMap;

pub const NODE: &str = "oxn:";
pub const PARAM: &str = "oxp:";
/// A section of a component's inspector: the fields under one C# `[Header]`.
pub const SECTION: &str = "oxs:";
pub const ADD: &str = "ox_add";
pub const REMOVE: &str = "ox_remove";
/// "Add <type>" on a manager whose items have a type: `ox_add_type:<Type>`.
pub const ADD_TYPE: &str = "ox_add_type:";
/// Force types, in the order of Oxipital Core's `StandardForceGroup.ForceType` (Standard first, added by "Add").
pub const FORCE_TYPES: &[&str] = &[
    "Standard", "Radial", "Axial", "Linear", "Orthoradial", "Curl", "Perlin", "Orthoaxial", "Spiral",
];

/// The typed items a manager can add, with the values that type them: (type, item-relative address, value).
pub fn typed_adds(node: &LiveNode) -> Vec<(&'static str, &'static str, i64)> {
    if node.child("StandardForceManager").is_some() {
        return FORCE_TYPES
            .iter()
            .enumerate()
            .skip(1)
            .map(|(i, t)| (*t, "StandardForceGroup/forceType", i as i64))
            .collect();
    }
    Vec::new()
}

fn typed_add_triggers(node: &LiveNode) -> Vec<NodeTree> {
    typed_adds(node)
        .into_iter()
        .map(|(t, _, _)| {
            trigger(
                &format!("Add {t}"),
                &format!("{ADD_TYPE}{t}"),
                &format!("Adds one item of type {t}."),
            )
        })
        .collect()
}
const GRADIENT_STOP: &str = "gradient_stop";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Float,
    Int,
    Bool,
    Enum,
    Vector2,
    Vector3,
    Vector4,
    Color,
    Text,
    Gradient,
    Curve,
    Trigger,
    /// A string chosen from a list Unity sends apart (`OXI_OPTIONS`, e.g. the ballet names): a dropdown.
    Choice,
}

/// Lists of allowed strings by name (`LISTS`), e.g. `balletNames`.
pub type Lists = HashMap<String, Vec<String>>;

impl Kind {
    pub fn of(node: &LiveNode) -> Kind {
        if node.options.is_some() {
            return Kind::Choice;
        }
        match node.kind.as_deref() {
            Some("float") => Kind::Float,
            Some("int") => Kind::Int,
            Some("bool") => Kind::Bool,
            Some("enum") => Kind::Enum,
            Some("vector2") => Kind::Vector2,
            Some("vector3") => Kind::Vector3,
            Some("vector4") => Kind::Vector4,
            Some("color") => Kind::Color,
            Some("gradient") => Kind::Gradient,
            Some("curve") => Kind::Curve,
            Some("trigger") => Kind::Trigger,
            Some(_) => Kind::Text,
            // Plain OSCQuery server without OXI_KIND: guess from the type tag
            None => match node.type_tag.as_deref() {
                Some("f") | Some("d") => Kind::Float,
                Some("i") => Kind::Int,
                Some("T") | Some("F") => Kind::Bool,
                Some("ff") => Kind::Vector2,
                Some("fff") => Kind::Vector3,
                Some("ffff") => Kind::Vector4,
                Some("r") => Kind::Color,
                Some("N") | Some("I") => Kind::Trigger,
                _ => Kind::Text,
            },
        }
    }
}

/// Enum names and values of a Unity enum field (`OXI_ENUM`).
pub type EnumList = Vec<(String, i64)>;

fn enum_list(node: &LiveNode) -> EnumList {
    let Some(Value::Array(items)) = &node.enums else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let pair = item.as_array()?;
            Some((pair.first()?.as_str()?.to_string(), pair.get(1)?.as_i64()?))
        })
        .collect()
}

fn number(value: &Value, index: usize) -> f64 {
    match value {
        Value::Array(items) => items.get(index).and_then(Value::as_f64).unwrap_or(0.0),
        other if index == 0 => other.as_f64().unwrap_or(0.0),
        _ => 0.0,
    }
}

/// Unity JSON value to a Golden value.
pub fn to_param(kind: Kind, value: &Value, enums: &EnumList) -> ParamValue {
    match kind {
        Kind::Float => ParamValue::Float(number(value, 0)),
        Kind::Int => ParamValue::Int(number(value, 0).round() as i32),
        Kind::Bool => ParamValue::Bool(value.as_bool().unwrap_or_else(|| number(value, 0) != 0.0)),
        Kind::Enum => {
            let index = number(value, 0).round() as i64;
            let name = enums
                .iter()
                .find(|(_, v)| *v == index)
                .map(|(n, _)| n.clone())
                .unwrap_or_else(|| index.to_string());
            ParamValue::Enum(name)
        }
        Kind::Vector2 => ParamValue::Vec2(number(value, 0), number(value, 1)),
        Kind::Vector3 => ParamValue::Vec3(number(value, 0), number(value, 1), number(value, 2)),
        Kind::Color => ParamValue::Color(number(value, 0), number(value, 1), number(value, 2), {
            let a = value
                .as_array()
                .and_then(|a| a.get(3))
                .and_then(Value::as_f64);
            a.unwrap_or(1.0)
        }),
        Kind::Text => ParamValue::Str(
            value
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| value.to_string()),
        ),
        // No vector4 parameter type in Golden: edited as its JSON text (curves are CurveNodes, this is a fallback)
        Kind::Vector4 | Kind::Curve | Kind::Gradient => ParamValue::Str(value.to_string()),
        Kind::Choice => ParamValue::Enum(
            value
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| value.to_string()),
        ),
        Kind::Trigger => ParamValue::Trigger(),
    }
}

fn round6(v: f64) -> Value {
    let r = (v * 1e6).round() / 1e6;
    json!(r)
}

/// Golden value to a Unity JSON value (`None` when it cannot be sent, e.g. unparsable JSON text).
pub fn from_param(kind: Kind, value: &ParamValue, enums: &EnumList) -> Option<Value> {
    Some(match (kind, value) {
        (Kind::Float, ParamValue::Float(v)) => round6(*v),
        (Kind::Float, ParamValue::Int(v)) | (Kind::Int, ParamValue::Int(v)) => json!(v),
        (Kind::Int, ParamValue::Float(v)) => json!(v.round() as i64),
        (Kind::Bool, ParamValue::Bool(v)) => json!(if *v { 1 } else { 0 }),
        (Kind::Enum, ParamValue::Enum(name)) => {
            let v = enums
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, v)| *v)
                .or_else(|| name.parse().ok())?;
            json!(v)
        }
        (Kind::Vector2, ParamValue::Vec2(x, y)) => json!([round6(*x), round6(*y)]),
        (Kind::Vector3, ParamValue::Vec3(x, y, z)) => json!([round6(*x), round6(*y), round6(*z)]),
        (Kind::Color, ParamValue::Color(r, g, b, a)) => {
            json!([round6(*r), round6(*g), round6(*b), round6(*a)])
        }
        (Kind::Text, ParamValue::Str(s)) | (Kind::Choice, ParamValue::Enum(s)) => json!(s),
        (Kind::Vector4 | Kind::Curve, ParamValue::Str(s)) => serde_json::from_str(s).ok()?,
        _ => return None,
    })
}

// ------------------------------------------------------------------------------------------------ gradients

/// Unity gradient (`{"mode", "colors": [[t, r, g, b]], "alphas": [[t, a]]}`) to Golden stops: one stop per key
/// time, colour and alpha each sampled from their own keys (Unity keeps them apart, Golden stops are RGBA).
pub fn gradient_stops(value: &Value) -> Vec<(f64, Color, GradientInterpolation)> {
    let read = |name: &str, width: usize| -> Vec<Vec<f64>> {
        value
            .get(name)
            .and_then(Value::as_array)
            .map(|keys| {
                keys.iter()
                    .filter_map(|k| {
                        let k = k.as_array()?;
                        (k.len() >= width)
                            .then(|| k.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect())
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let colors = read("colors", 4);
    let alphas = read("alphas", 2);
    let fixed = value.get("mode").and_then(Value::as_i64) == Some(1);
    let sample = |keys: &[Vec<f64>], t: f64, channel: usize, default: f64| -> f64 {
        if keys.is_empty() {
            return default;
        }
        if t <= keys[0][0] {
            return keys[0][channel];
        }
        for pair in keys.windows(2) {
            let (a, b) = (&pair[0], &pair[1]);
            if t <= b[0] {
                if fixed {
                    return b[channel];
                }
                let span = b[0] - a[0];
                let f = if span > 1e-9 { (t - a[0]) / span } else { 1.0 };
                return a[channel] + (b[channel] - a[channel]) * f;
            }
        }
        keys[keys.len() - 1][channel]
    };
    let mut times: Vec<f64> = colors
        .iter()
        .chain(alphas.iter())
        .map(|k| k[0].clamp(0.0, 1.0))
        .collect();
    times.sort_by(f64::total_cmp);
    times.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
    if times.is_empty() {
        times = vec![0.0, 1.0];
    }
    let interpolation = if fixed {
        GradientInterpolation::None
    } else {
        GradientInterpolation::Linear
    };
    times
        .into_iter()
        .map(|t| {
            let color = Color::new(
                sample(&colors, t, 1, 1.0),
                sample(&colors, t, 2, 1.0),
                sample(&colors, t, 3, 1.0),
                sample(&alphas, t, 1, 1.0),
            );
            (t, color, interpolation)
        })
        .collect()
}

/// Golden stops to a Unity gradient. Unity takes at most 8 colour and 8 alpha keys: more stops are resampled.
pub fn gradient_value(stops: &[(f64, Color, GradientInterpolation)], mode: i64) -> Value {
    let mut stops: Vec<(f64, Color, GradientInterpolation)> = stops.to_vec();
    stops.sort_by(|a, b| a.0.total_cmp(&b.0));
    if stops.len() > 8 {
        let sample = |t: f64| -> Color {
            let i = stops
                .iter()
                .position(|s| s.0 >= t)
                .unwrap_or(stops.len() - 1);
            if i == 0 {
                return stops[0].1;
            }
            let (a, b) = (&stops[i - 1], &stops[i]);
            let f = if b.0 - a.0 > 1e-9 {
                (t - a.0) / (b.0 - a.0)
            } else {
                1.0
            };
            Color::new(
                a.1.red + (b.1.red - a.1.red) * f,
                a.1.green + (b.1.green - a.1.green) * f,
                a.1.blue + (b.1.blue - a.1.blue) * f,
                a.1.alpha + (b.1.alpha - a.1.alpha) * f,
            )
        };
        let interpolation = stops[0].2;
        stops = (0..8)
            .map(|i| i as f64 / 7.0)
            .map(|t| (t, sample(t), interpolation))
            .collect();
    }
    let fixed = stops.iter().all(|s| s.2 == GradientInterpolation::None) && !stops.is_empty();
    let mode = if fixed {
        1
    } else if mode == 1 {
        0
    } else {
        mode
    };
    json!({
        "mode": mode,
        "colors": stops.iter().map(|s| json!([round6(s.0), round6(s.1.red), round6(s.1.green), round6(s.1.blue)])).collect::<Vec<_>>(),
        "alphas": stops.iter().map(|s| json!([round6(s.0), round6(s.1.alpha)])).collect::<Vec<_>>(),
    })
}

/// Comparable form of a gradient (4 decimals), to tell a real edit from the echo of what Unity sent.
pub fn gradient_key(value: &Value) -> String {
    let stops = gradient_stops(value);
    stops
        .iter()
        .map(|(t, c, i)| {
            format!(
                "{t:.4}:{:.4},{:.4},{:.4},{:.4}:{}",
                c.red,
                c.green,
                c.blue,
                c.alpha,
                i.variant_id()
            )
        })
        .collect::<Vec<_>>()
        .join(";")
}

pub fn stops_from_snapshot(
    snapshot: &ProcessTreeSnapshot,
    node: NodeId,
) -> Option<Vec<(f64, Color, GradientInterpolation)>> {
    let gradient = gradient_from_snapshot(snapshot, node)?;
    Some(
        gradient
            .stops()
            .iter()
            .map(|s| (s.position, s.color, s.interpolation))
            .collect(),
    )
}

// ------------------------------------------------------------------------------------------------ curves

const THIRD: f64 = 1.0 / 3.0;
const CURVE_KEY: &str = "animation_curve_key";
pub const CURVE: &str = "animation_curve";

/// One Unity keyframe. Tangents may be infinite (stepped key); weights are 1/3 when the key is not weighted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnityKey {
    pub t: f64,
    pub v: f64,
    pub tin: f64,
    pub tout: f64,
    pub win: f64,
    pub wout: f64,
}

fn tangent_of(x: Option<&Value>) -> f64 {
    match x {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(Value::String(s)) if s.starts_with('-') => f64::NEG_INFINITY,
        Some(Value::String(s)) if s.to_ascii_lowercase().starts_with("inf") => f64::INFINITY,
        _ => 0.0,
    }
}

fn tangent_json(t: f64) -> Value {
    if t == f64::INFINITY {
        json!("Infinity")
    } else if t == f64::NEG_INFINITY {
        json!("-Infinity")
    } else {
        round6(t)
    }
}

/// Keys of a Unity curve (`{"keys": [[t, v, in, out(, inWeight, outWeight, weightedMode)]], "pre", "post"}`),
/// sorted by time.
pub fn unity_keys(value: &Value) -> Vec<UnityKey> {
    let mut keys: Vec<UnityKey> = value
        .get("keys")
        .and_then(Value::as_array)
        .map(|keys| {
            keys.iter()
                .filter_map(|k| {
                    let k = k.as_array()?;
                    let num = |i: usize, d: f64| k.get(i).and_then(Value::as_f64).unwrap_or(d);
                    let mode = k.get(6).and_then(Value::as_i64).unwrap_or(0);
                    (k.len() >= 2).then(|| UnityKey {
                        t: num(0, 0.0),
                        v: num(1, 0.0),
                        tin: tangent_of(k.get(2)),
                        tout: tangent_of(k.get(3)),
                        win: if mode & 1 != 0 { num(4, THIRD) } else { THIRD },
                        wout: if mode & 2 != 0 { num(5, THIRD) } else { THIRD },
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    keys.sort_by(|a, b| a.t.total_cmp(&b.t));
    keys
}

/// Unity curve to Golden keys. A Unity segment is a cubic Hermite, which is exactly a Bézier whose handles sit at
/// the key weights (1/3 when unweighted) along the tangents; a stepped segment (infinite tangent) is a Hold.
/// Golden's curve editor reads a handle's value as an offset in value units from its key.
pub fn curve_keys(value: &Value) -> Vec<(f64, f64, CurveEasing)> {
    let keys = unity_keys(value);
    (0..keys.len())
        .map(|i| {
            let a = keys[i];
            let easing = match keys.get(i + 1) {
                Some(b) if !a.tout.is_finite() || !b.tin.is_finite() => CurveEasing::Hold,
                Some(b) if b.t - a.t > 1e-9 => {
                    let dt = b.t - a.t;
                    CurveEasing::Bezier {
                        out_handle: CurveHandle::new(a.wout, a.tout * a.wout * dt),
                        in_handle: CurveHandle::new(-b.win, -b.tin * b.win * dt),
                    }
                }
                _ => CurveEasing::Linear,
            };
            (a.t, a.v, easing)
        })
        .collect()
}

/// Golden keys to a Unity curve. `last` is the last Unity value: its wrap modes, and the in tangent of the first
/// key and the out tangent of the last one (no Golden segment holds them), are kept. Easings Unity cannot draw
/// (steps, shapes, noise...) become straight segments.
pub fn curve_value(keys: &[(f64, f64, CurveEasing)], last: &Value) -> Value {
    let mut keys = keys.to_vec();
    keys.sort_by(|a, b| a.0.total_cmp(&b.0));
    let n = keys.len();
    let mut out: Vec<UnityKey> = keys
        .iter()
        .map(|(t, v, _)| UnityKey { t: *t, v: *v, tin: 0.0, tout: 0.0, win: THIRD, wout: THIRD })
        .collect();
    for i in 0..n.saturating_sub(1) {
        let dt = out[i + 1].t - out[i].t;
        let secant = if dt > 1e-9 { (out[i + 1].v - out[i].v) / dt } else { 0.0 };
        match &keys[i].2 {
            CurveEasing::Hold => {
                out[i].tout = f64::INFINITY;
                out[i + 1].tin = f64::INFINITY;
            }
            CurveEasing::Bezier { out_handle, in_handle } if dt > 1e-9 => {
                let wo = out_handle.position.clamp(1e-4, 1.0);
                let wi = (-in_handle.position).clamp(1e-4, 1.0);
                out[i].tout = out_handle.value / (wo * dt);
                out[i].wout = wo;
                out[i + 1].tin = -in_handle.value / (wi * dt);
                out[i + 1].win = wi;
            }
            _ => {
                out[i].tout = secant;
                out[i + 1].tin = secant;
            }
        }
    }
    let previous = unity_keys(last);
    if n > 0 {
        let (first, end) = (previous.first(), previous.last());
        out[0].tin = first.map_or(if n > 1 { out[0].tout } else { 0.0 }, |k| k.tin);
        out[0].win = first.map_or(THIRD, |k| k.win);
        out[n - 1].tout = end.map_or(if n > 1 { out[n - 1].tin } else { 0.0 }, |k| k.tout);
        out[n - 1].wout = end.map_or(THIRD, |k| k.wout);
    }
    let keys: Vec<Value> = out
        .iter()
        .map(|k| {
            let mode = i64::from((k.win - THIRD).abs() > 1e-4) | (i64::from((k.wout - THIRD).abs() > 1e-4) << 1);
            let mut a = vec![round6(k.t), round6(k.v), tangent_json(k.tin), tangent_json(k.tout)];
            if mode != 0 {
                a.extend([round6(k.win), round6(k.wout), json!(mode)]);
            }
            Value::Array(a)
        })
        .collect();
    json!({
        "keys": keys,
        "pre": last.get("pre").cloned().unwrap_or(json!(8)),
        "post": last.get("post").cloned().unwrap_or(json!(8)),
    })
}

/// Comparable form of a curve (what Golden can change: not the first in / last out tangents nor the wrap modes).
pub fn curve_key(value: &Value) -> String {
    let fmt = |x: f64| -> String {
        if x.is_infinite() {
            if x > 0.0 { "inf".into() } else { "-inf".into() }
        } else if x.abs() < 1e-5 {
            "0".into()
        } else {
            format!("{x:.3e}")
        }
    };
    let keys = unity_keys(value);
    let n = keys.len();
    keys.iter()
        .enumerate()
        .map(|(i, k)| {
            format!(
                "{}:{}:{}:{}:{}:{}",
                fmt(k.t),
                fmt(k.v),
                if i == 0 { "-".into() } else { fmt(k.tin) },
                if i + 1 == n { "-".into() } else { fmt(k.tout) },
                if i == 0 { "-".into() } else { fmt(k.win) },
                if i + 1 == n { "-".into() } else { fmt(k.wout) },
            )
        })
        .collect::<Vec<_>>()
        .join(";")
}

fn easing_params(easing: &CurveEasing) -> Vec<(&'static str, ParamValue)> {
    match easing {
        CurveEasing::Hold => vec![("kind", ParamValue::Enum("hold".into()))],
        CurveEasing::Bezier { out_handle, in_handle } => vec![
            ("kind", ParamValue::Enum("bezier".into())),
            ("out_position", ParamValue::Float(out_handle.position)),
            ("out_value", ParamValue::Float(out_handle.value)),
            ("in_position", ParamValue::Float(in_handle.position)),
            ("in_value", ParamValue::Float(in_handle.value)),
        ],
        _ => vec![("kind", ParamValue::Enum("linear".into()))],
    }
}

/// Brings a Golden curve to a Unity value: key parameters are set in place when the key count matches, otherwise
/// the keys are replaced.
pub fn update_curve(edits: &mut EditQueue, source: NodeId, snapshot: &ProcessTreeSnapshot, id: NodeId, value: &Value) {
    let keys = curve_keys(value);
    let existing: Vec<NodeId> = snapshot
        .child_ids_slice(id)
        .iter()
        .copied()
        .filter(|c| snapshot.node(*c).is_some_and(|n| n.node_type == CURVE_KEY))
        .collect();
    let float_of = |node: NodeId, decl: &str| -> f64 {
        snapshot
            .find_child_by_decl_id(node, decl)
            .and_then(|p| snapshot.node(p))
            .and_then(|p| match p.param_value {
                Some(ParamValue::Float(v)) => Some(v),
                _ => None,
            })
            .unwrap_or(0.0)
    };
    let set = |edits: &mut EditQueue, parent: NodeId, decl: &str, value: ParamValue| {
        let Some(param) = snapshot.find_child_by_decl_id(parent, decl) else {
            return;
        };
        if snapshot.node(param).and_then(|n| n.param_value.as_ref()) != Some(&value) {
            edits.push_from(
                source,
                Edit::SetParam { node: param, value, behaviour: ParameterEventBehaviour::Coalesce },
            );
        }
    };
    if existing.len() == keys.len() {
        let mut current: Vec<(NodeId, f64)> = existing.iter().map(|k| (*k, float_of(*k, "position"))).collect();
        current.sort_by(|a, b| a.1.total_cmp(&b.1));
        for ((key, _), (t, v, easing)) in current.iter().zip(keys) {
            set(edits, *key, "position", ParamValue::Float(t));
            set(edits, *key, "value", ParamValue::Float(v));
            if let Some(easing_node) = snapshot.find_child_by_decl_id(*key, "easing") {
                for (decl, value) in easing_params(&easing) {
                    set(edits, easing_node, decl, value);
                }
            }
        }
        return;
    }
    for key in existing {
        edits.push_from(source, Edit::RemoveNode { node: key });
    }
    for (t, v, easing) in keys {
        edits.push_from(
            source,
            Edit::AddUserItemTree {
                parent: id,
                prev_sibling: None,
                tree: NodeTree::new(CurveKeyNode::new_with_values_and_range_and_easing(t, v, None, easing)),
            },
        );
    }
}

pub fn curve_keys_from_snapshot(snapshot: &ProcessTreeSnapshot, node: NodeId) -> Option<Vec<(f64, f64, CurveEasing)>> {
    let curve = curve_from_snapshot(snapshot, node)?;
    Some(curve.keys().iter().map(|k| (k.position, k.value, k.easing.clone())).collect())
}

// ------------------------------------------------------------------------------------------------ gradients and curves

/// Golden's value of a gradient or curve node, as a Unity value. `last` is the last value known from Unity.
pub fn structured_value(kind: Kind, snapshot: &ProcessTreeSnapshot, node: NodeId, last: Option<&Value>) -> Option<Value> {
    match kind {
        Kind::Gradient => {
            let stops = stops_from_snapshot(snapshot, node)?;
            let mode = last.and_then(|v| v.get("mode")).and_then(Value::as_i64).unwrap_or(0);
            Some(gradient_value(&stops, mode))
        }
        Kind::Curve => Some(curve_value(&curve_keys_from_snapshot(snapshot, node)?, last.unwrap_or(&Value::Null))),
        _ => None,
    }
}

/// Comparable form of a gradient or curve, to tell a real edit from the echo of what Unity sent.
pub fn structured_key(kind: Kind, value: &Value) -> String {
    match kind {
        Kind::Gradient => gradient_key(value),
        Kind::Curve => curve_key(value),
        _ => value.to_string(),
    }
}

pub fn update_structured(
    kind: Kind,
    edits: &mut EditQueue,
    source: NodeId,
    snapshot: &ProcessTreeSnapshot,
    id: NodeId,
    value: &Value,
) {
    match kind {
        Kind::Gradient => update_gradient(edits, source, snapshot, id, value),
        Kind::Curve => update_curve(edits, source, snapshot, id, value),
        _ => {}
    }
}

/// Gradients and curves are node trees in Golden (stops, keys), not single parameters.
pub fn is_structured(kind: Kind) -> bool {
    matches!(kind, Kind::Gradient | Kind::Curve)
}

// ------------------------------------------------------------------------------------------------ labels

/// `colorOverLife` → `Color Over Life`, `Orb_Group_1` → `Orb Group 1`.
pub fn label(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    let mut previous: Option<char> = None;
    for c in name.chars() {
        if c == '_' {
            out.push(' ');
            previous = Some(' ');
            continue;
        }
        if let Some(p) = previous {
            if c.is_uppercase() && (p.is_lowercase() || p.is_ascii_digit()) {
                out.push(' ');
            }
        }
        if previous.is_none() || previous == Some(' ') {
            out.extend(c.to_uppercase());
        } else {
            out.push(c);
        }
        previous = Some(c);
    }
    out
}

// ------------------------------------------------------------------------------------------------ building

/// The tree as the console shows it: in each component, the fields under a C# `[Header]` go into a section folder
/// named after it (in the Inspector's order); fields above the first header stay on top. Addresses are unchanged
/// (sections add no segment).
pub fn sectioned(node: &LiveNode) -> LiveNode {
    let mut out = node.clone();
    out.contents.clear();
    let component = node.kind.as_deref() == Some("component");
    let mut sections: Vec<(String, LiveNode)> = Vec::new();
    for (name, child) in &node.contents {
        match (&child.header, component && child.is_parameter()) {
            (Some(header), true) => {
                let index = match sections.iter().position(|(h, _)| h == header) {
                    Some(i) => i,
                    None => {
                        let mut section = LiveNode::default();
                        section.section = true;
                        section.full_path = node.full_path.clone();
                        sections.push((header.clone(), section));
                        // Keep the section where its first field was
                        out.contents.push((format!("{SECTION}{header}"), LiveNode::default()));
                        sections.len() - 1
                    }
                };
                sections[index].1.contents.push((name.clone(), child.clone()));
            }
            _ => out.contents.push((
                name.clone(),
                if child.is_parameter() { child.clone() } else { sectioned(child) },
            )),
        }
    }
    for (key, slot) in out.contents.iter_mut() {
        if let Some(header) = key.strip_prefix(SECTION) {
            let header = header.to_string();
            if let Some((_, section)) = sections.iter().find(|(h, _)| *h == header) {
                *slot = section.clone();
                *key = header;
            }
        }
    }
    out
}

fn container_decl(name: &str, node: &LiveNode) -> String {
    if node.section {
        format!("{SECTION}{name}")
    } else {
        format!("{NODE}{name}")
    }
}

fn options(enums: &EnumList) -> Vec<ParameterEnumOption> {
    enums
        .iter()
        .map(|(name, _)| ParameterEnumOption {
            variant_id: name.clone(),
            value: ParamValue::Enum(name.clone()),
            label: label(name),
            tags: Vec::new(),
            ordering: None,
        })
        .collect()
}

fn choices(node: &LiveNode, lists: &Lists) -> Vec<ParameterEnumOption> {
    let names = node
        .options
        .as_ref()
        .and_then(|list| lists.get(list))
        .cloned()
        .unwrap_or_default();
    // A group cannot follow itself (as in Unity's Inspector): its GameObject is the segment before the component
    let own = node.full_path.rsplit('/').nth(2).unwrap_or("");
    let sanitized = |n: &str| n.replace(' ', "_").replace(['(', ')'], "");
    // The current value stays selectable before the list arrives (or once its group is gone)
    let ballet = node.options.as_deref() == Some("balletNames");
    let mut names: Vec<String> = names
        .into_iter()
        .filter(|n| !ballet || own.is_empty() || sanitized(n) != own)
        .collect();
    if let Some(current) = node.first_value().and_then(Value::as_str) {
        if !names.iter().any(|n| n == current) {
            names.push(current.to_string());
        }
    }
    names
        .into_iter()
        .map(|name| ParameterEnumOption {
            variant_id: name.clone(),
            value: ParamValue::Enum(name.clone()),
            label: name,
            tags: Vec::new(),
            ordering: None,
        })
        .collect()
}

fn constraints(node: &LiveNode, kind: Kind, lists: &Lists) -> ParameterConstraints {
    let mut c = ParameterConstraints::default();
    if matches!(kind, Kind::Float | Kind::Int) {
        if let Some(first) = node
            .range
            .as_ref()
            .and_then(Value::as_array)
            .and_then(|r| r.first())
        {
            c.range = RangeConstraint::uniform(
                first.get("MIN").and_then(Value::as_f64),
                first.get("MAX").and_then(Value::as_f64),
            );
        }
    }
    if kind == Kind::Enum {
        c.enum_options = options(&enum_list(node)).into();
    }
    if kind == Kind::Choice {
        c.enum_options = choices(node, lists).into();
        c.enum_domain = Some(ParameterEnumDomainPolicy::Open);
    }
    c
}

fn default_value(kind: Kind) -> Value {
    match kind {
        Kind::Vector2 => json!([0, 0]),
        Kind::Vector3 => json!([0, 0, 0]),
        Kind::Vector4 | Kind::Color => json!([0, 0, 0, 1]),
        Kind::Text | Kind::Choice => json!(""),
        Kind::Gradient => {
            json!({"mode": 0, "colors": [[0, 1, 1, 1], [1, 1, 1, 1]], "alphas": [[0, 1], [1, 1]]})
        }
        Kind::Curve => json!({"keys": [[0, 0, 0, 0], [1, 1, 0, 0]], "pre": 8, "post": 8}),
        _ => json!(0),
    }
}

fn read_only(node: &LiveNode) -> bool {
    node.access == Some(1)
}

fn parameter_tree(name: &str, node: &LiveNode, lists: &Lists) -> NodeTree {
    let kind = Kind::of(node);
    let value = node
        .first_value()
        .cloned()
        .unwrap_or_else(|| default_value(kind));
    if kind == Kind::Gradient {
        let mut gradient = GradientNode::new_with_label(label(name));
        gradient.node_data_mut().meta.decl_id = DeclId(format!("{PARAM}{name}"));
        gradient.node_data_mut().meta.description = node.description.clone();
        let mut tree = NodeTree::new(gradient);
        for (t, color, interpolation) in gradient_stops(&value) {
            tree.push_child(
                NodeTree::new(GradientStopNode::new_with_values(t, color, interpolation))
                    .as_user_item(),
            );
        }
        return tree;
    }
    if kind == Kind::Curve {
        let mut curve = CurveNode::new_with_label(label(name));
        curve.node_data_mut().meta.decl_id = DeclId(format!("{PARAM}{name}"));
        curve.node_data_mut().meta.description = node.description.clone();
        let mut tree = NodeTree::new(curve);
        for (t, v, easing) in curve_keys(&value) {
            tree.push_child(
                NodeTree::new(CurveKeyNode::new_with_values_and_range_and_easing(t, v, None, easing)).as_user_item(),
            );
        }
        return tree;
    }
    let mut param = Parameter::new(
        &label(name),
        to_param(kind, &value, &enum_list(node)),
        ParameterChangeCheck::ValueChange,
    );
    param.node_data_mut().meta.decl_id = DeclId(format!("{PARAM}{name}"));
    if let Some(description) = &node.description {
        param.node_data_mut().meta.description = Some(description.clone());
    }
    param.read_only = read_only(node);
    param.constraints = constraints(node, kind, lists);
    if kind == Kind::Trigger {
        param.event_behaviour = ParameterEventBehaviour::Append;
    }
    param.control_modes_enabled = !param.read_only && kind != Kind::Trigger;
    NodeTree::new(param)
}

fn trigger(label: &str, decl: &str, description: &str) -> NodeTree {
    let mut param = Parameter::new(
        label,
        ParamValue::Trigger(),
        ParameterChangeCheck::ValueChange,
    );
    param.node_data_mut().meta.decl_id = DeclId(decl.into());
    param.node_data_mut().meta.description = Some(description.into());
    param.event_behaviour = ParameterEventBehaviour::Append;
    NodeTree::new(param)
}

/// A GameObject whose component has a `count` field is a manager (orbs, forces, lights, a group's dancers): the
/// console can add or remove one item.
fn is_manager(node: &LiveNode) -> bool {
    node.contents.iter().any(|(_, child)| {
        child.kind.as_deref() == Some("component")
            && (child.child("count").is_some_and(LiveNode::is_parameter)
                || child.contents.iter().any(|(_, section)| {
                    section.section && section.child("count").is_some_and(LiveNode::is_parameter)
                }))
    })
}

/// Console name of a GameObject: "Orb Group 1" shows as "Orb 1" (MapGyver2-like; Unity keeps its names).
pub fn object_label(name: &str) -> String {
    let full = label(name);
    for kind in ["Orb", "Force", "Light"] {
        if let Some(rest) = full.strip_prefix(&format!("{kind} Group ")) {
            if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
                return format!("{kind} {rest}");
            }
        }
    }
    full
}

fn container_label(name: &str, node: &LiveNode) -> String {
    if node.section { name.to_string() } else { object_label(name) }
}

fn container_tree(name: &str, node: &LiveNode, lists: &Lists) -> NodeTree {
    let mut folder = Folder::new_schema_owned(container_label(name, node));
    folder.node_data_mut().meta.decl_id = DeclId(container_decl(name, node));
    let mut tree = NodeTree::new(folder);
    if is_manager(node) {
        tree.push_child(trigger("Add", ADD, "Adds one item (count + 1)."));
        tree.push_child(trigger(
            "Remove",
            REMOVE,
            "Removes the last item (count - 1).",
        ));
        for t in typed_add_triggers(node) {
            tree.push_child(t);
        }
    }
    for (child_name, child) in &node.contents {
        tree.push_child(if child.is_parameter() {
            parameter_tree(child_name, child, lists)
        } else {
            container_tree(child_name, child, lists)
        });
    }
    tree
}

/// Value kind mismatch between an existing Golden node and the Unity field (the field's type changed).
fn same_shape(snapshot: &ProcessTreeSnapshot, id: NodeId, node: &LiveNode) -> bool {
    let Some(existing) = snapshot.node(id) else {
        return false;
    };
    let kind = Kind::of(node);
    if kind == Kind::Gradient {
        return existing.node_type == "gradient";
    }
    if kind == Kind::Curve {
        return existing.node_type == CURVE;
    }
    let expected = to_param(kind, &default_value(kind), &Vec::new());
    match &existing.param_value {
        Some(value) => std::mem::discriminant(value) == std::mem::discriminant(&expected),
        None => false,
    }
}

pub struct Plan<'a> {
    pub source: NodeId,
    pub snapshot: &'a ProcessTreeSnapshot,
    /// Take Unity's values for existing nodes too (on connection). Otherwise only new nodes get values.
    pub pull: bool,
    /// Remove the nodes Unity does not have. Off while Golden restores its state on a connection: its groups
    /// come back in Unity once their manager's count has been sent.
    pub prune: bool,
    pub lists: &'a Lists,
    pub edits: EditQueue,
}

impl Plan<'_> {
    pub fn reconcile(&mut self, folder: NodeId, root: &LiveNode) {
        self.contents(folder, root);
    }

    fn insert(&mut self, parent: NodeId, tree: NodeTree) {
        self.edits.push(Edit::AddNodeTree {
            parent,
            prev_sibling: None,
            tree,
        });
    }

    fn contents(&mut self, id: NodeId, node: &LiveNode) {
        // Remove what Unity no longer has
        for child in self.snapshot.child_ids_slice(id).to_vec() {
            let Some(existing) = self.snapshot.node(child) else {
                continue;
            };
            // A node Unity does not have (yet) is kept while restoring; one whose type changed is replaced.
            let keep = if let Some(name) = existing.decl_id.strip_prefix(NODE) {
                match node.child(name) {
                    Some(c) => !c.is_parameter() && !c.section,
                    None => !self.prune,
                }
            } else if let Some(name) = existing.decl_id.strip_prefix(SECTION) {
                node.child(name).is_some_and(|c| c.section)
            } else if let Some(name) = existing.decl_id.strip_prefix(PARAM) {
                match node.child(name) {
                    Some(c) => c.is_parameter() && same_shape(self.snapshot, child, c),
                    None => !self.prune,
                }
            } else if existing.decl_id == ADD
                || existing.decl_id == REMOVE
                || existing.decl_id.starts_with(ADD_TYPE)
            {
                is_manager(node) || !self.prune
            } else {
                true
            };
            if !keep {
                self.edits.push(Edit::RemoveNode { node: child });
            }
        }
        if is_manager(node) && self.snapshot.find_child_by_decl_id(id, ADD).is_none() {
            self.insert(id, trigger("Add", ADD, "Adds one item (count + 1)."));
            self.insert(
                id,
                trigger("Remove", REMOVE, "Removes the last item (count - 1)."),
            );
        }
        if is_manager(node) {
            for (t, tree) in typed_adds(node).into_iter().zip(typed_add_triggers(node)) {
                if self.snapshot.find_child_by_decl_id(id, &format!("{ADD_TYPE}{}", t.0)).is_none() {
                    self.insert(id, tree);
                }
            }
        }
        for (name, child) in &node.contents {
            if child.is_parameter() {
                match self
                    .snapshot
                    .find_child_by_decl_id(id, &format!("{PARAM}{name}"))
                {
                    Some(existing) if same_shape(self.snapshot, existing, child) => {
                        self.update_parameter(existing, child)
                    }
                    _ => self.insert(id, parameter_tree(name, child, self.lists)),
                }
            } else {
                match self
                    .snapshot
                    .find_child_by_decl_id(id, &container_decl(name, child))
                {
                    Some(existing) => {
                        let wanted = container_label(name, child);
                        if self.snapshot.node(existing).is_some_and(|n| n.label != wanted) {
                            self.edits.push_from(
                                self.source,
                                Edit::PatchMeta {
                                    node: existing,
                                    patch: NodeMetaPatch { label: Some(wanted), ..Default::default() },
                                },
                            );
                        }
                        self.contents(existing, child)
                    }
                    None => self.insert(id, container_tree(name, child, self.lists)),
                }
            }
        }
    }

    fn update_parameter(&mut self, id: NodeId, node: &LiveNode) {
        let kind = Kind::of(node);
        let Some(existing) = self.snapshot.node(id) else {
            return;
        };
        if is_structured(kind) {
            if self.pull {
                if let Some(value) = node.first_value() {
                    update_structured(kind, &mut self.edits, self.source, self.snapshot, id, value);
                }
            }
            return;
        }
        let expected = constraints(node, kind, self.lists);
        if existing.param_constraints.as_ref() != Some(&expected) {
            self.edits.push_from(
                self.source,
                Edit::SetParamConstraints {
                    node: id,
                    constraints: expected,
                },
            );
        }
        if self.pull && kind != Kind::Trigger {
            if let Some(value) = node.first_value() {
                let value = to_param(kind, value, &enum_list(node));
                if existing.param_value.as_ref() != Some(&value) {
                    self.edits.push_from(
                        self.source,
                        Edit::SetParam {
                            node: id,
                            value,
                            behaviour: ParameterEventBehaviour::Coalesce,
                        },
                    );
                }
            }
        }
    }
}

/// Brings a Golden gradient to a Unity value: stop parameters are set in place when the stop count matches,
/// otherwise the stops are replaced.
pub fn update_gradient(
    edits: &mut EditQueue,
    source: NodeId,
    snapshot: &ProcessTreeSnapshot,
    id: NodeId,
    value: &Value,
) {
    let stops = gradient_stops(value);
    let existing: Vec<NodeId> = snapshot
        .child_ids_slice(id)
        .iter()
        .copied()
        .filter(|c| {
            snapshot
                .node(*c)
                .is_some_and(|n| n.node_type == GRADIENT_STOP)
        })
        .collect();
    if existing.len() == stops.len() {
        let mut current: Vec<(NodeId, f64)> = existing
            .iter()
            .map(|stop| {
                let position = snapshot
                    .find_child_by_decl_id(*stop, "position")
                    .and_then(|p| snapshot.node(p))
                    .and_then(|p| match p.param_value {
                        Some(ParamValue::Float(v)) => Some(v),
                        _ => None,
                    })
                    .unwrap_or(0.0);
                (*stop, position)
            })
            .collect();
        current.sort_by(|a, b| a.1.total_cmp(&b.1));
        for ((stop, _), (t, color, interpolation)) in current.iter().zip(stops) {
            let sets = [
                ("position", ParamValue::Float(t)),
                (
                    "color",
                    ParamValue::Color(color.red, color.green, color.blue, color.alpha),
                ),
                (
                    "interpolation",
                    ParamValue::Enum(interpolation.variant_id().into()),
                ),
            ];
            for (decl, value) in sets {
                let Some(param) = snapshot.find_child_by_decl_id(*stop, decl) else {
                    continue;
                };
                if snapshot.node(param).and_then(|n| n.param_value.as_ref()) != Some(&value) {
                    edits.push_from(
                        source,
                        Edit::SetParam {
                            node: param,
                            value,
                            behaviour: ParameterEventBehaviour::Coalesce,
                        },
                    );
                }
            }
        }
        return;
    }
    for stop in existing {
        edits.push_from(source, Edit::RemoveNode { node: stop });
    }
    for (t, color, interpolation) in stops {
        edits.push_from(
            source,
            Edit::AddUserItemTree {
                parent: id,
                prev_sibling: None,
                tree: NodeTree::new(GradientStopNode::new_with_values(t, color, interpolation)),
            },
        );
    }
}

// ------------------------------------------------------------------------------------------------ binding

pub struct Bound {
    pub path: String,
    pub kind: Kind,
    pub enums: EnumList,
    /// Not read-only in Unity and not a trigger: Golden may send its value (restore on connection).
    pub writable: bool,
}

#[derive(Default)]
pub struct Bindings {
    /// Unity address → Golden node (parameter or gradient).
    pub by_path: HashMap<String, NodeId>,
    /// Golden parameter → Unity field.
    pub by_node: HashMap<NodeId, Bound>,
    /// Golden gradient or curve node → Unity address.
    pub structured: HashMap<NodeId, String>,
    /// Add / Remove triggers → manager address.
    pub add: HashMap<NodeId, String>,
    pub remove: HashMap<NodeId, String>,
    /// "Add <type>" triggers → (manager address, item-relative field, value).
    pub add_typed: HashMap<NodeId, (String, String, i64)>,
}

pub fn bind(snapshot: &ProcessTreeSnapshot, folder: NodeId, root: &LiveNode) -> Bindings {
    let mut b = Bindings::default();
    bind_node(snapshot, folder, root, "", &mut b);
    b
}

fn bind_node(
    snapshot: &ProcessTreeSnapshot,
    id: NodeId,
    node: &LiveNode,
    path: &str,
    b: &mut Bindings,
) {
    if let Some(add) = snapshot.find_child_by_decl_id(id, ADD) {
        b.add.insert(add, path.to_string());
    }
    if let Some(remove) = snapshot.find_child_by_decl_id(id, REMOVE) {
        b.remove.insert(remove, path.to_string());
    }
    for (t, field, value) in typed_adds(node) {
        if let Some(add) = snapshot.find_child_by_decl_id(id, &format!("{ADD_TYPE}{t}")) {
            b.add_typed.insert(add, (path.to_string(), field.to_string(), value));
        }
    }
    for (name, child) in &node.contents {
        let child_path = format!("{path}/{name}");
        if child.is_parameter() {
            let Some(param) = snapshot.find_child_by_decl_id(id, &format!("{PARAM}{name}")) else {
                continue;
            };
            let kind = Kind::of(child);
            b.by_path.insert(child_path.clone(), param);
            if is_structured(kind) {
                b.structured.insert(param, child_path.clone());
            }
            b.by_node.insert(
                param,
                Bound {
                    path: child_path,
                    kind,
                    enums: enum_list(child),
                    writable: !read_only(child) && kind != Kind::Trigger,
                },
            );
        } else if let Some(container) = snapshot.find_child_by_decl_id(id, &container_decl(name, child))
        {
            // A section adds no segment to the addresses
            let child_path = if child.section { path.to_string() } else { child_path };
            bind_node(snapshot, container, child, &child_path, b);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels() {
        assert_eq!(label("colorOverLife"), "Color Over Life");
        assert_eq!(label("Orb_Group_1"), "Orb Group 1");
        assert_eq!(label("OrbGroup"), "Orb Group");
        assert_eq!(object_label("Orb_Group_12"), "Orb 12");
        assert_eq!(object_label("Force_Group_1"), "Force 1");
        assert_eq!(object_label("Orb_Groups"), "Orb Groups");
        assert_eq!(object_label("Light_Group_A"), "Light Group A");
        assert_eq!(label("life"), "Life");
    }

    #[test]
    fn values_round_trip() {
        let enums = vec![("UnlitOpaque".to_string(), 0), ("LitMesh".to_string(), 4)];
        let v = to_param(Kind::Enum, &json!(4), &enums);
        assert_eq!(v, ParamValue::Enum("LitMesh".into()));
        assert_eq!(from_param(Kind::Enum, &v, &enums), Some(json!(4)));
        let c = to_param(Kind::Color, &json!([2.0, 0.5, 0.25, 1]), &vec![]);
        assert_eq!(
            from_param(Kind::Color, &c, &vec![]),
            Some(json!([2.0, 0.5, 0.25, 1.0]))
        );
        assert_eq!(
            to_param(Kind::Bool, &json!(1), &vec![]),
            ParamValue::Bool(true)
        );
        assert_eq!(
            from_param(Kind::Bool, &ParamValue::Bool(false), &vec![]),
            Some(json!(0))
        );
        let choice = to_param(Kind::Choice, &json!("Orb Group 2"), &vec![]);
        assert_eq!(choice, ParamValue::Enum("Orb Group 2".into()));
        assert_eq!(from_param(Kind::Choice, &choice, &vec![]), Some(json!("Orb Group 2")));
        let mut field = LiveNode::default();
        field.full_path = "/Ballet/Orb_Groups/Orb_Group_2/OrbGroup/targetMasterBallet".into();
        field.options = Some("balletNames".into());
        field.value = Some(json!(["None"]));
        let lists: Lists = [("balletNames".to_string(), vec!["None".into(), "Orb Group 1".into(), "Orb Group 2".into()])].into();
        let ids: Vec<_> = choices(&field, &lists).into_iter().map(|o| o.variant_id).collect();
        assert_eq!(ids, vec!["None", "Orb Group 1"]);
        let curve = json!({"keys": [[0, 0, 0, 0]], "pre": 8, "post": 8});
        let p = to_param(Kind::Curve, &curve, &vec![]);
        assert_eq!(from_param(Kind::Curve, &p, &vec![]), Some(curve));
    }

    #[test]
    fn sections() {
        let param = |header: Option<&str>| LiveNode {
            type_tag: Some("f".into()),
            kind: Some("float".into()),
            header: header.map(str::to_string),
            ..Default::default()
        };
        let component = LiveNode {
            kind: Some("component".into()),
            contents: vec![
                ("count".into(), param(None)),
                ("life".into(), param(Some("Emission"))),
                ("color".into(), param(Some("Appearance"))),
                ("rate".into(), param(Some("Emission"))),
            ],
            ..Default::default()
        };
        let root = LiveNode { contents: vec![("OrbGroup".into(), component)], ..Default::default() };
        let view = sectioned(&root);
        let c = view.child("OrbGroup").unwrap();
        let names: Vec<_> = c.contents.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, vec!["count", "Emission", "Appearance"]);
        let emission: Vec<_> = c.child("Emission").unwrap().contents.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(emission, vec!["life", "rate"]);
        assert!(c.child("Emission").unwrap().section);
    }

    #[test]
    fn curves() {
        // Hermite with weights 1/3 = Bézier: Unity -> Golden -> Unity keeps the tangents
        let unity = json!({"keys": [[0, 0, 0, 2], [0.5, 1, 0, 0], [1, 0, -2, "Infinity"]], "pre": 8, "post": 2});
        let keys = curve_keys(&unity);
        assert_eq!(keys.len(), 3);
        match &keys[0].2 {
            CurveEasing::Bezier { out_handle, in_handle } => {
                assert!((out_handle.position - THIRD).abs() < 1e-9);
                assert!((out_handle.value - 2.0 * THIRD * 0.5).abs() < 1e-9);
                assert!((in_handle.position + THIRD).abs() < 1e-9);
                assert!(in_handle.value.abs() < 1e-9);
            }
            other => panic!("{other:?}"),
        }
        let back = curve_value(&keys, &unity);
        assert_eq!(curve_key(&back), curve_key(&unity));
        assert_eq!(back["post"], json!(2));
        assert_eq!(back["keys"][2][3], json!("Infinity"));
        // Stepped segment <-> Hold
        let stepped = json!({"keys": [[0, 0, 0, "Infinity"], [1, 1, "Infinity", 0]], "pre": 8, "post": 8});
        let keys = curve_keys(&stepped);
        assert_eq!(keys[0].2, CurveEasing::Hold);
        assert_eq!(curve_key(&curve_value(&keys, &stepped)), curve_key(&stepped));
        // Weighted key
        let weighted = json!({"keys": [[0, 0, 0, 1, 0.3333333, 0.6, 2], [2, 1, 0.5, 0]], "pre": 8, "post": 8});
        let back = curve_value(&curve_keys(&weighted), &weighted);
        assert_eq!(curve_key(&back), curve_key(&weighted));
        assert_eq!(back["keys"][0][6], json!(2));
        // An edit in Golden (linear) is seen as a change
        let mut keys = curve_keys(&unity);
        keys[0].2 = CurveEasing::Linear;
        assert_ne!(curve_key(&curve_value(&keys, &unity)), curve_key(&unity));
    }

    #[test]
    fn gradients() {
        let unity = json!({"mode": 0, "colors": [[0, 1, 0, 0], [1, 0, 0, 1]], "alphas": [[0, 1], [0.5, 0.5], [1, 0]]});
        let stops = gradient_stops(&unity);
        assert_eq!(stops.len(), 3);
        assert!((stops[1].1.red - 0.5).abs() < 1e-9 && (stops[1].1.alpha - 0.5).abs() < 1e-9);
        let back = gradient_value(&stops, 0);
        assert_eq!(gradient_key(&back), gradient_key(&unity));
        let many: Vec<_> = (0..12)
            .map(|i| {
                (
                    i as f64 / 11.0,
                    Color::new(1.0, 1.0, 1.0, 1.0),
                    GradientInterpolation::Linear,
                )
            })
            .collect();
        assert_eq!(
            gradient_value(&many, 0)["colors"].as_array().unwrap().len(),
            8
        );
    }
}
