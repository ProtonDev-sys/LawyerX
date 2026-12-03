//! Presets as Json.NET writes them in ShareX's settings and `.sxie` packages (spec §1.3), with
//! `Name` only when set. serde_json keeps keys sorted, which still puts `"$type"` first, as
//! Json.NET needs to read it back. Unknown effect types and unknown fields are kept, so a
//! rewrite loses nothing.

use super::model::*;
use super::names;
use serde_json::{Map, Number, Value};

/// A number as Json.NET writes it: integers bare, floats with at least one decimal.
fn number(v: f64, ty: Ty) -> Value {
    match ty {
        Ty::Float | Ty::Double => {
            let text = if matches!(ty, Ty::Float) { format!("{:?}", v as f32) } else { format!("{v:?}") };
            text.parse::<f64>().ok().and_then(Number::from_f64).map(Value::Number).unwrap_or(Value::from(0.0))
        }
        _ => Value::from(v as i64),
    }
}

fn pair_text(a: i32, b: i32) -> String {
    format!("{a}, {b}")
}

/// "a, b, ..." as integers; empty when any part is not a number (the TypeConverter throws).
fn parse_ints(s: &str) -> Vec<i32> {
    s.split(',').map(|p| p.trim().parse::<i32>().ok()).collect::<Option<Vec<_>>>().unwrap_or_default()
}

fn color_value(c: &Color) -> Value {
    Value::String(names::text(c))
}

fn read_color(v: &Value) -> Option<Color> {
    match v {
        Value::String(s) => Some(names::parse(s).unwrap_or(Color { a: 255, r: 0, g: 0, b: 0, name: Some(s.clone()) })),
        // Json.NET with a custom converter could write {A,R,G,B}; accept it.
        Value::Object(o) => {
            let g = |k: &str| o.get(k).and_then(Value::as_u64).unwrap_or(0).min(255) as u8;
            Some(Color::argb(if o.contains_key("A") { g("A") } else { 255 }, g("R"), g("G"), g("B")))
        }
        _ => None,
    }
}

pub fn gradient_value(g: &Gradient) -> Value {
    let mut o = Map::new();
    o.insert("Type".into(), Value::String(GRADIENT_MODE.name_of(g.mode).to_string()));
    o.insert("Colors".into(), Value::Array(g.stops.iter().map(|(c, l)| {
        let mut s = Map::new();
        s.insert("Color".into(), color_value(c));
        s.insert("Location".into(), number(*l as f64, Ty::Float));
        Value::Object(s)
    }).collect()));
    Value::Object(o)
}

fn read_gradient(v: &Value) -> Option<Gradient> {
    let o = v.as_object()?;
    let mode = match o.get("Type") {
        Some(Value::String(s)) => GRADIENT_MODE.parse(s).unwrap_or(1),
        Some(Value::Number(n)) => n.as_u64().unwrap_or(1) as u32,
        _ => 1,
    };
    let stops = o
        .get("Colors")
        .and_then(Value::as_array)
        .map(|a| a.iter().map(|s| (s.get("Color").and_then(read_color).unwrap_or(Color::named("Black")), s.get("Location").and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, 100.0) as f32)).collect())
        .unwrap_or_default();
    Some(Gradient { mode, stops })
}

/// One property's JSON.
pub fn value_json(f: &Field, v: &Val) -> Value {
    match (f.ty, v) {
        (_, Val::Bool(b)) => Value::Bool(*b),
        (ty, Val::Num(n)) => number(*n, ty),
        (_, Val::Color(c)) => color_value(c),
        (_, Val::Pair(a, b)) => Value::String(pair_text(*a, *b)),
        (_, Val::Margins(m)) => Value::String(format!("{}, {}, {}, {}", m[0], m[1], m[2], m[3])),
        (_, Val::Font(fo)) => Value::String(fo.text()),
        (_, Val::Text(t)) => Value::String(t.clone()),
        (Ty::Flags(def), Val::Enum(e)) => Value::String(flags_text(def, *e)),
        (Ty::Enum(def), Val::Enum(e)) => Value::String(def.text_of(*e)),
        (_, Val::Enum(e)) => Value::from(*e),
        (_, Val::Gradient(g)) => gradient_value(g),
    }
}

/// One property read from JSON, or None when it does not fit (the default stays).
pub fn read_value(f: &Field, v: &Value) -> Option<Val> {
    if v.is_null() {
        // A null gradient is no gradient (drawn as the plain colour); a null text is empty.
        return match f.ty {
            Ty::Gradient => Some(Val::Gradient(Gradient { mode: 1, stops: Vec::new() })),
            Ty::Text => Some(Val::Text(String::new())),
            _ => None,
        };
    }
    Some(match f.ty {
        Ty::Bool => Val::Bool(v.as_bool()?),
        Ty::Int | Ty::Float | Ty::Double | Ty::Byte => Val::Num(match v {
            Value::Number(n) => n.as_f64()?,
            Value::String(s) => s.trim().parse().ok()?,
            _ => return None,
        }),
        Ty::Color => Val::Color(read_color(v)?),
        Ty::Point | Ty::Size => {
            let p = parse_ints(v.as_str()?);
            Val::Pair(*p.first()?, *p.get(1)?)
        }
        Ty::Margins => {
            let p = parse_ints(v.as_str()?);
            match p.as_slice() {
                [a] => Val::Margins([*a; 4]),
                [l, t, r, b] => Val::Margins([*l, *t, *r, *b]),
                _ => return None,
            }
        }
        Ty::Font => Val::Font(Font::parse(v.as_str()?)?),
        Ty::Text => Val::Text(v.as_str()?.to_string()),
        Ty::Enum(def) => Val::Enum(match v {
            Value::String(s) => def.parse(s)?,
            Value::Number(n) => n.as_u64()? as u32,
            _ => return None,
        }),
        Ty::Flags(def) => Val::Enum(match v {
            Value::String(s) => parse_flags(def, s)?,
            Value::Number(n) => n.as_u64()? as u32,
            _ => return None,
        }),
        Ty::Gradient => Val::Gradient(read_gradient(v)?),
    })
}

/// The class from a `$type` ("ShareX.ImageEffectsLib.Canvas, ShareX.ImageEffectsLib").
fn class_of(type_name: &str) -> &str {
    type_name.split(',').next().unwrap_or("").trim().rsplit('.').next().unwrap_or("")
}

impl Effect {
    pub fn from_json(v: &Value) -> Option<Effect> {
        let o = v.as_object()?;
        let type_name = o.get("$type").and_then(Value::as_str).unwrap_or("").to_string();
        let Some(kind) = Kind::by_class(class_of(&type_name)) else {
            return Some(Effect { kind: None, enabled: o.get("Enabled").and_then(Value::as_bool).unwrap_or(true), name: String::new(), vals: Vec::new(), type_name, extra: o.clone() });
        };
        // Defaults first (the constructor), then each property through its setter.
        let mut e = Effect::new(kind, 0);
        e.type_name = type_name;
        for (k, val) in o {
            match k.as_str() {
                "$type" => {}
                "Enabled" => e.enabled = val.as_bool().unwrap_or(true),
                "Name" => e.name = val.as_str().unwrap_or("").to_string(),
                _ => match kind.fields().iter().position(|f| f.name == k) {
                    Some(i) => {
                        // A null gradient stays null in ShareX; LawyerX keeps the default.
                        if let Some(x) = read_value(&kind.fields()[i], val) {
                            e.set_at(i, x);
                        }
                    }
                    None => {
                        e.extra.insert(k.clone(), val.clone());
                    }
                },
            }
        }
        Some(e)
    }

    pub fn to_json(&self) -> Value {
        let Some(kind) = self.kind else {
            let mut o = self.extra.clone();
            o.insert("Enabled".into(), Value::Bool(self.enabled));
            return Value::Object(o);
        };
        let mut o = Map::new();
        o.insert("$type".into(), Value::String(if self.type_name.is_empty() { kind.type_name() } else { self.type_name.clone() }));
        for (f, v) in kind.fields().iter().zip(&self.vals) {
            o.insert(f.name.into(), value_json(f, v));
        }
        for (k, v) in &self.extra {
            o.insert(k.clone(), v.clone());
        }
        o.insert("Enabled".into(), Value::Bool(self.enabled));
        if !self.name.is_empty() {
            o.insert("Name".into(), Value::String(self.name.clone()));
        }
        Value::Object(o)
    }
}

impl Preset {
    pub fn from_json(v: &Value) -> Option<Preset> {
        let o = v.as_object()?;
        let mut p = Preset::default();
        for (k, val) in o {
            match k.as_str() {
                "Name" => p.name = val.as_str().unwrap_or("").to_string(),
                "Effects" => p.effects = val.as_array().map(|a| a.iter().filter_map(Effect::from_json).collect()).unwrap_or_default(),
                _ => {
                    p.extra.insert(k.clone(), val.clone());
                }
            }
        }
        Some(p)
    }

    pub fn to_json(&self) -> Value {
        let mut o = Map::new();
        o.insert("Name".into(), Value::String(self.name.clone()));
        o.insert("Effects".into(), Value::Array(self.effects.iter().map(Effect::to_json).collect()));
        for (k, v) in &self.extra {
            o.insert(k.clone(), v.clone());
        }
        Value::Object(o)
    }

    /// A preset from text (an `.sxie`'s Config.json, or an import).
    pub fn parse(text: &str) -> Option<Preset> {
        let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
        Preset::from_json(&v)
    }

    /// Indented like ShareX's JSON (Json.NET, Formatting.Indented: two spaces).
    pub fn to_text(&self) -> String {
        serde_json::to_string_pretty(&self.to_json()).unwrap_or_default()
    }
}

/// `ImageSettings.ImageEffectPresets` read from a TaskSettings document.
pub fn presets_from(v: Option<&Value>) -> Vec<Preset> {
    v.and_then(Value::as_array).map(|a| a.iter().filter_map(Preset::from_json).collect()).unwrap_or_default()
}

pub fn presets_json(p: &[Preset]) -> Value {
    Value::Array(p.iter().map(Preset::to_json).collect())
}
