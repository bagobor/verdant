//! The wind shaders in `engine/` against the Rust wind they are ported from.
//!
//! No engine runs here. Each shader file holds the same block of plain arithmetic between
//! two `VERDANT-WIND-CORE` marks; this test reads that block out of every file and works
//! it line by line on the vertices of `engine/wind_samples.json`, which the Rust wind
//! (`verdant_plants::wind`) wrote together with where it moves each of them. What is
//! around the block in each file (reading the texture coordinates, turning the engine's
//! axes into the file's) is not run by anything in this repository.

use std::{collections::HashMap, path::PathBuf};

use bevy::math::Vec3;
use serde_json::{Value, json};
use verdant_plants::{
    plant::WindResponse,
    wind::{self, Moment, UV_NAMES, Wind},
};

fn engine() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("engine")
}

const SHADERS: [&str; 3] = [
    "godot/verdant_wind.gdshader",
    "unity/VerdantWind.hlsl",
    "unreal/VerdantWind.ush",
];

/// The lines between the marks of a shader file, without their indent.
fn core(file: &str) -> Vec<String> {
    let text =
        std::fs::read_to_string(engine().join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
    let mut lines = text
        .lines()
        .skip_while(|line| !line.trim_start().starts_with("// VERDANT-WIND-CORE-BEGIN"))
        .skip(1)
        .map(|line| line.trim().to_string());
    let core: Vec<String> = lines
        .by_ref()
        .take_while(|line| !line.starts_with("// VERDANT-WIND-CORE-END"))
        .collect();
    assert!(core.len() > 20, "{file}: no block between the CORE marks");
    core
}

// A reader of the block's language: `float a = b * sin(c);`, `a = a + b;` and
// `if (a > 0.0 && b > 1.0) {` ... `}`, in single precision as a graphics card works.

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Number(f32),
    Name(String),
    Sign(&'static str),
}

fn tokens(line: &str) -> Vec<Token> {
    const SIGNS: [&str; 16] = [
        "&&", ">=", "<=", "(", ")", "{", "}", ",", ";", "=", "+", "-", "*", "/", ">", "<",
    ];
    let mut out = Vec::new();
    let mut rest = line;
    'next: while let Some(first) = rest.chars().next() {
        if first.is_whitespace() {
            rest = &rest[1..];
        } else if first.is_ascii_digit() {
            let end = rest
                .find(|c: char| !c.is_ascii_digit() && c != '.')
                .unwrap_or(rest.len());
            out.push(Token::Number(rest[..end].parse().expect("a number")));
            rest = &rest[end..];
        } else if first.is_ascii_alphabetic() || first == '_' {
            let end = rest
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .unwrap_or(rest.len());
            out.push(Token::Name(rest[..end].to_string()));
            rest = &rest[end..];
        } else {
            for sign in SIGNS {
                if let Some(after) = rest.strip_prefix(sign) {
                    out.push(Token::Sign(sign));
                    rest = after;
                    continue 'next;
                }
            }
            panic!("the block has '{first}' in '{line}', which this test cannot read");
        }
    }
    out
}

struct Reader<'a> {
    tokens: &'a [Token],
    at: usize,
    values: &'a HashMap<String, f32>,
}

impl Reader<'_> {
    fn sign(&mut self, sign: &str) -> bool {
        let found = matches!(self.tokens.get(self.at), Some(Token::Sign(s)) if *s == sign);
        self.at += found as usize;
        found
    }

    fn expect(&mut self, sign: &str) {
        assert!(
            self.sign(sign),
            "expected '{sign}' at {:?}",
            &self.tokens[self.at..]
        );
    }

    fn sum(&mut self) -> f32 {
        let mut value = self.product();
        loop {
            if self.sign("+") {
                value += self.product();
            } else if self.sign("-") {
                value -= self.product();
            } else {
                return value;
            }
        }
    }

    fn product(&mut self) -> f32 {
        let mut value = self.one();
        loop {
            if self.sign("*") {
                value *= self.one();
            } else if self.sign("/") {
                value /= self.one();
            } else {
                return value;
            }
        }
    }

    fn one(&mut self) -> f32 {
        if self.sign("-") {
            return -self.one();
        }
        if self.sign("(") {
            let value = self.sum();
            self.expect(")");
            return value;
        }
        let token = self.tokens[self.at].clone();
        self.at += 1;
        match token {
            Token::Number(n) => n,
            Token::Name(name) if self.sign("(") => {
                let mut arguments = vec![self.sum()];
                while self.sign(",") {
                    arguments.push(self.sum());
                }
                self.expect(")");
                match (name.as_str(), arguments.as_slice()) {
                    ("sin", [a]) => a.sin(),
                    ("cos", [a]) => a.cos(),
                    ("tanh", [a]) => a.tanh(),
                    ("abs", [a]) => a.abs(),
                    ("sqrt", [a]) => a.sqrt(),
                    ("min", [a, b]) => a.min(*b),
                    ("max", [a, b]) => a.max(*b),
                    _ => panic!("the block calls {name} with {} values", arguments.len()),
                }
            }
            Token::Name(name) => *self
                .values
                .get(&name)
                .unwrap_or_else(|| panic!("the block reads {name} before it is set")),
            Token::Sign(sign) => panic!("a value cannot start with '{sign}'"),
        }
    }

    fn holds(&mut self) -> bool {
        let mut all = true;
        loop {
            let left = self.sum();
            let sign = match self.tokens.get(self.at) {
                Some(Token::Sign(s @ (">" | "<" | ">=" | "<="))) => *s,
                other => panic!("expected a comparison, not {other:?}"),
            };
            self.at += 1;
            let right = self.sum();
            all &= match sign {
                ">" => left > right,
                "<" => left < right,
                ">=" => left >= right,
                _ => left <= right,
            };
            if !self.sign("&&") {
                return all;
            }
        }
    }
}

/// Works the block on `values`, which hold its inputs and afterwards everything it set.
fn run(core: &[String], values: &mut HashMap<String, f32>) {
    // How many blocks are open, and from which depth on lines are skipped.
    let mut depth = 0usize;
    let mut skipped: Option<usize> = None;
    for line in core {
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        let tokens = tokens(line);
        if tokens == [Token::Sign("}")] {
            depth -= 1;
            if skipped == Some(depth) {
                skipped = None;
            }
            continue;
        }
        let opens = tokens.first() == Some(&Token::Name("if".into()));
        if skipped.is_some() {
            depth += opens as usize;
            continue;
        }
        let mut reader = Reader {
            tokens: &tokens,
            at: 0,
            values,
        };
        if opens {
            reader.at = 1;
            reader.expect("(");
            let holds = reader.holds();
            reader.expect(")");
            reader.expect("{");
            assert_eq!(reader.at, tokens.len(), "{line}");
            if !holds {
                skipped = Some(depth);
            }
            depth += 1;
            continue;
        }
        // `float name = value;` declares, `name = value;` sets what was declared.
        let declares = tokens.first() == Some(&Token::Name("float".into()));
        reader.at = declares as usize;
        let Some(Token::Name(name)) = tokens.get(reader.at).cloned() else {
            panic!("'{line}' sets nothing");
        };
        reader.at += 1;
        reader.expect("=");
        let value = reader.sum();
        reader.expect(";");
        assert_eq!(reader.at, tokens.len(), "{line}");
        assert_eq!(
            values.contains_key(&name),
            !declares,
            "'{line}': {name} is declared once, before it is set again"
        );
        values.insert(name, value);
    }
    assert_eq!(depth, 0, "a block is left open");
}

// The samples.

/// Numbers that are the same on every run and every machine.
struct Dice(u64);

impl Dice {
    /// From 0 to 1.
    fn roll(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 40) as f32) / (1u64 << 24) as f32
    }

    fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.roll()
    }

    fn direction(&mut self) -> Vec3 {
        loop {
            let v = Vec3::new(
                self.between(-1.0, 1.0),
                self.between(-1.0, 1.0),
                self.between(-1.0, 1.0),
            );
            if (0.1..1.0).contains(&v.length()) {
                return v.normalize();
            }
        }
    }
}

/// What the sample file says of a moment and of a vertex. Written from these, an `f32`
/// is the number it is (0.24, not 0.23999999463558197).
#[derive(serde::Serialize)]
struct MomentSample {
    direction: [f32; 2],
    gust_along: f32,
    gust_across: f32,
    plant: f32,
    gusty: f32,
}

#[derive(serde::Serialize)]
struct PlantSample {
    is: &'static str,
    height: f32,
    response: WindResponse,
}

#[derive(serde::Serialize)]
struct VertexSample {
    plant: PlantSample,
    position: [f32; 3],
    normal: [f32; 3],
    weights: [f32; 4],
    limb: [f32; 6],
    uv: [[f32; 2]; wind::UV_SETS],
    offset: [f32; 3],
}

fn written<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap()
}

/// The sample file as the Rust wind writes it now.
fn samples() -> String {
    // Plants of every build the wind tells apart: (name, height in metres, response).
    let plants = [
        ("a tree", 14.0, 0.004, 0.03, 0.012, 1.0, true),
        (
            "a slender tree that sways at its own pace",
            9.5,
            0.02,
            0.02,
            0.01,
            0.62,
            true,
        ),
        ("a conifer", 9.0, 0.01, 0.012, 0.003, 1.0, false),
        ("grass", 0.4, 0.5, 0.12, 0.004, 1.0, false),
        ("a flower", 0.45, 0.3, 0.1, 0.006, 0.8, false),
    ];
    // Winds, moments and places: the default wind, a storm from another side, a light
    // steady wind far from the origin late in the day, and still air.
    let storm = Wind {
        direction: 2.1,
        strength: 3.0,
        gust: 0.9,
        gust_scale: 0.2,
        gust_speed: 2.4,
    };
    let light = Wind {
        direction: -1.0,
        strength: 0.5,
        gust: 0.0,
        ..Wind::default()
    };
    let still = Wind {
        strength: 0.0,
        ..Wind::default()
    };
    let cases = [
        (Wind::default(), 0.0, Vec3::ZERO),
        (Wind::default(), 2.7, Vec3::new(12.5, 0.0, -31.0)),
        (storm, 7.3, Vec3::new(-4.0, 0.0, 9.0)),
        (light, 41.9, Vec3::new(100.0, 0.0, 250.0)),
        (still, 1.0, Vec3::ZERO),
    ];
    let mut dice = Dice(2026);
    let mut out = String::from("{\n");
    let about = [
        "Vertices and where the Verdant wind moves them, to check a port of the wind against.",
        "Written by tests/engine.rs from verdant_plants::wind (VERDANT_BLESS=1 cargo test --release --test engine); do not edit.",
        "Each case is a wind at a moment over a plant rooted at origin (metres, Y up). 'moment' holds what the wind makes of that: its direction on the ground (x, z), where the plant stands along and across it, the plant's own phase and the strength now. The phase is a hash that single and double precision work out differently: take it from here.",
        "Each vertex has the plant's height and wind response, its position and normal in the plant's space, its wind weights (_WIND) and limb matrix (xx, yy, zz, xy, xz, yz, as _LIMB_DIAGONAL and _LIMB_ACROSS hold it), the same packed into six texture coordinate sets (uv, as --wind-uvs writes TEXCOORD_1 to TEXCOORD_6), and 'offset': how far the wind moves it, metres, in the plant's space.",
        "A port in single precision comes within 0.02 mm of 'offset'.",
    ];
    out += &format!(
        "\"about\": {},\n",
        serde_json::to_string_pretty(&about).unwrap()
    );
    out += &format!("\"uv_values\": {},\n\"cases\": [\n", json!(UV_NAMES));
    for (c, (wind, time, origin)) in cases.iter().enumerate() {
        let moment = Moment::new(wind, *origin, *time);
        out += &format!(
            "{{\n\"wind\": {},\n\"time\": {},\n\"origin\": {},\n\"moment\": {},\n\"vertices\": [\n",
            written(wind),
            written(time),
            written(&origin.to_array()),
            written(&MomentSample {
                direction: moment.dir,
                gust_along: moment.gust_along,
                gust_across: moment.gust_across,
                plant: moment.plant,
                gusty: moment.gusty,
            }),
        );
        let mut lines = Vec::new();
        for (name, height, bend, sway, flutter, rate, limbs) in plants {
            let response = WindResponse {
                bend,
                sway,
                flutter,
                rate,
                limbs,
            };
            for _ in 0..4 {
                let up = dice.roll();
                let weights = [up, dice.roll() * up, dice.roll().powi(2), dice.roll()];
                // A limb matrix as a mesh has it: a a^T of the limb's direction, times
                // some of the sway weight.
                let a = dice.direction();
                let k = weights[1] * dice.roll();
                let limb = [
                    k * a.x * a.x,
                    k * a.y * a.y,
                    k * a.z * a.z,
                    k * a.x * a.y,
                    k * a.x * a.z,
                    k * a.y * a.z,
                ];
                let reach = height * 0.4;
                let position = Vec3::new(
                    dice.between(-reach, reach),
                    up * height,
                    dice.between(-reach, reach),
                );
                let normal = dice.direction();
                let offset = moment.offset(&response, height, position, normal, weights, limb);
                lines.push(written(&VertexSample {
                    plant: PlantSample {
                        is: name,
                        height,
                        response,
                    },
                    position: position.to_array(),
                    normal: normal.to_array(),
                    weights,
                    limb,
                    uv: wind::pack(&response, height, weights, limb),
                    offset: offset.to_array(),
                }));
            }
        }
        out += &lines.join(",\n");
        out += if c + 1 < cases.len() {
            "\n]\n},\n"
        } else {
            "\n]\n}\n"
        };
    }
    out += "]\n}\n";
    out
}

fn numbers<const N: usize>(value: &Value) -> [f32; N] {
    let list: Vec<f32> = value
        .as_array()
        .expect("a list")
        .iter()
        .map(|v| v.as_f64().expect("a number") as f32)
        .collect();
    list.try_into().expect("as many numbers as asked for")
}

#[test]
fn the_sample_file_is_what_the_wind_gives() {
    let file = engine().join("wind_samples.json");
    let fresh = samples();
    if std::env::var("VERDANT_BLESS").is_ok() {
        std::fs::write(&file, &fresh).unwrap();
        return;
    }
    let text = std::fs::read_to_string(&file)
        .unwrap_or_else(|_| panic!("{} is missing; VERDANT_BLESS=1 writes it", file.display()));
    // The sines of two systems' libraries differ in the last bit: near, not equal.
    let (was, now): (Value, Value) = (
        serde_json::from_str(&text).unwrap(),
        serde_json::from_str(&fresh).unwrap(),
    );
    fn near(a: &Value, b: &Value, at: &str) {
        match (a, b) {
            (Value::Number(a), Value::Number(b)) => {
                let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
                assert!(
                    (a - b).abs() <= 2e-6 + 1e-5 * a.abs(),
                    "{at}: {a} in the file, {b} now. If the wind was meant to change, \
                     VERDANT_BLESS=1 writes the file anew, and the shaders in engine/ change with it"
                );
            }
            (Value::Array(a), Value::Array(b)) => {
                assert_eq!(a.len(), b.len(), "{at}");
                for (i, (a, b)) in a.iter().zip(b).enumerate() {
                    near(a, b, &format!("{at}[{i}]"));
                }
            }
            (Value::Object(a), Value::Object(b)) => {
                assert_eq!(a.len(), b.len(), "{at}");
                for (key, a) in a {
                    near(a, &b[key], &format!("{at}.{key}"));
                }
            }
            _ => assert_eq!(a, b, "{at}"),
        }
    }
    near(&was, &now, "wind_samples.json");
}

#[test]
fn the_shaders_move_the_samples_as_the_wind_does() {
    // One block, the same in every file.
    let blocks: Vec<Vec<String>> = SHADERS.iter().map(|file| core(file)).collect();
    for (file, block) in SHADERS.iter().zip(&blocks).skip(1) {
        assert_eq!(
            block, &blocks[0],
            "{file} and {} differ between the CORE marks",
            SHADERS[0]
        );
    }
    let text = std::fs::read_to_string(engine().join("wind_samples.json")).unwrap();
    let samples: Value = serde_json::from_str(&text).unwrap();
    let names: Vec<String> = ["h", "lean", "sway", "flutter", "phase", "rate_limbs"]
        .into_iter()
        .chain(["lxx", "lyy", "lzz", "lxy", "lxz", "lyz"])
        .map(String::from)
        .collect();
    let (mut checked, mut moved, mut swung_less, mut arced, mut far) = (0, 0, 0, 0, 0);
    for case in samples["cases"].as_array().unwrap() {
        let wind = &case["wind"];
        let moment = &case["moment"];
        let direction: [f32; 2] = numbers(&moment["direction"]);
        let number = |value: &Value| value.as_f64().unwrap() as f32;
        for vertex in case["vertices"].as_array().unwrap() {
            let mut values: HashMap<String, f32> = HashMap::new();
            let mut set = |name: &str, value: f32| values.insert(name.to_string(), value);
            set("time", number(&case["time"]));
            set("dx", direction[0]);
            set("dz", direction[1]);
            set("gust_along", number(&moment["gust_along"]));
            set("gust_across", number(&moment["gust_across"]));
            set("plant", number(&moment["plant"]));
            set("strength", number(&wind["strength"]));
            set("gust", number(&wind["gust"]));
            set("gust_size", number(&wind["gust_scale"]));
            set("gust_speed", number(&wind["gust_speed"]));
            let position: [f32; 3] = numbers(&vertex["position"]);
            let normal: [f32; 3] = numbers(&vertex["normal"]);
            for (axis, name) in ["x", "y", "z"].iter().enumerate() {
                set(&format!("p{name}"), position[axis]);
                set(&format!("n{name}"), normal[axis]);
            }
            let uv: Vec<[f32; 2]> = vertex["uv"]
                .as_array()
                .unwrap()
                .iter()
                .map(numbers)
                .collect();
            for (name, value) in names.iter().zip(uv.iter().flatten()) {
                set(name, *value);
            }
            run(&blocks[0], &mut values);
            let shader = Vec3::new(values["offx"], values["offy"], values["offz"]);
            let expected = Vec3::from_array(numbers(&vertex["offset"]));
            assert!(
                (shader - expected).length() <= 2e-5,
                "the shaders move {vertex} by {shader}, the wind by {expected}"
            );
            // The Rust twin of the block gives the same.
            let uv: [[f32; 2]; wind::UV_SETS] = uv.try_into().unwrap();
            let blows = Wind {
                direction: number(&wind["direction"]),
                strength: number(&wind["strength"]),
                gust: number(&wind["gust"]),
                gust_scale: number(&wind["gust_scale"]),
                gust_speed: number(&wind["gust_speed"]),
            };
            let origin = Vec3::from_array(numbers(&case["origin"]));
            let twin = Moment::new(&blows, origin, number(&case["time"])).offset_packed(
                Vec3::from_array(position),
                Vec3::from_array(normal),
                &uv,
            );
            assert!(
                (twin - expected).length() <= 2e-5,
                "{vertex}: {twin} and {expected}"
            );
            // What the samples cover: every branch of the block.
            checked += 1;
            moved += (expected.length() > 1e-4) as usize;
            swung_less += (values["swaying"] < values["gusty"]) as usize;
            arced += (values["u"] > 0.0001) as usize;
            far += (values["u"] > 0.5) as usize;
        }
    }
    assert!(
        checked >= 100 && moved >= 60,
        "{checked} samples, {moved} of them moved"
    );
    assert!(
        swung_less >= 4 && arced >= 20 && far >= 2,
        "{swung_less}, {arced}, {far}"
    );
}

#[test]
fn the_block_reader_reads_what_it_should() {
    let block: Vec<String> = [
        "float a = 2.0 * (b - 1.5) / -0.5;",
        "float c = max(a, 0.0) + min(1.0, 2.0) * sqrt(16.0);",
        "if (a > 0.0 && b > 1.0) {",
        "c = c + 100.0;",
        "if (b < 0.0) {",
        "c = c + 1000.0;",
        "}",
        "}",
        "if (a <= -2.0) {",
        "float d = abs(a);",
        "c = c + d;",
        "}",
    ]
    .map(String::from)
    .to_vec();
    let mut values = HashMap::from([("b".to_string(), 2.0f32)]);
    run(&block, &mut values);
    // a = 2 * 0.5 / -0.5 = -2; c = 0 + 1 * 4 = 4, then + 2 from the last block alone.
    assert_eq!(values["a"], -2.0);
    assert_eq!(values["c"], 6.0);
}
