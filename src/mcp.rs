//! `verdant mcp`: the generator as a Model Context Protocol server, for an agent that
//! has no shell in this repository or wants its pictures handed to it.
//!
//! The protocol is JSON-RPC, one message to a line on stdin and stdout, and the few
//! messages a server of tools needs are answered here by hand: a library for it would
//! bring an async runtime for six tools. What a tool does is not written a second
//! time either. A tool works out the plant it was asked about, writes it to a
//! parameter file and runs this program on it (`describe`, `export`, `--screenshot`),
//! so an agent gets what the command line gives, with its checks and its messages.

use std::{
    io::{BufRead, Write},
    path::{Path, PathBuf},
    process::{Command, ExitCode, Stdio},
    sync::atomic::{AtomicU32, Ordering},
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use verdant::{
    plant::{PlantKind, PlantParams, PlantSpec, RecipeParams},
    rng::Rng,
};

/// The versions of the protocol whose tool messages are the ones written here. A client
/// that asks for another is offered the last of them.
const VERSIONS: [&str; 3] = ["2024-11-05", "2025-03-26", "2025-06-18"];

/// How long a run of this program may take before it is stopped: an export of a large
/// recipe at six levels takes about a minute.
const PATIENCE: Duration = Duration::from_secs(600);

const INSTRUCTIONS: &str = "\
Verdant grows plants for games from parameters. A plant is a kind (tree, bush, grass, \
...), one of its presets, a seed, and any number of changed parameters. Start with \
list_presets, look at a preset with render, read what can be changed with describe, \
and pass changes (parameter path to new value) to render until the plant is right; \
then export it. params gives the whole parameter file of a plant, to keep or to edit.";

/// Answers messages on stdin until it closes.
pub fn serve() -> ExitCode {
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let answer = match serde_json::from_str::<Value>(&line) {
            Ok(message) => answer(&message),
            Err(error) => Some(failure(Value::Null, -32700, &format!("not JSON: {error}"))),
        };
        if let Some(answer) = answer
            && (writeln!(out, "{answer}").is_err() || out.flush().is_err())
        {
            break;
        }
    }
    ExitCode::SUCCESS
}

fn failure(id: Value, code: i32, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

/// The answer to one message; none to a notification, which has no id.
fn answer(message: &Value) -> Option<Value> {
    let id = message.get("id")?.clone();
    let Some(method) = message["method"].as_str() else {
        // An answer to something this server never asked.
        return None;
    };
    let params = &message["params"];
    let result = match method {
        "initialize" => {
            let asked = params["protocolVersion"].as_str().unwrap_or_default();
            let version = VERSIONS
                .iter()
                .find(|v| **v == asked)
                .unwrap_or(&VERSIONS[VERSIONS.len() - 1]);
            json!({
                "protocolVersion": version,
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "verdant", "version": env!("CARGO_PKG_VERSION") },
                "instructions": INSTRUCTIONS,
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools() }),
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or_default();
            let empty = json!({});
            let arguments = match &params["arguments"] {
                Value::Null => &empty,
                given => given,
            };
            // A tool that fails has still answered: the agent reads why and tries again.
            match call(name, arguments) {
                Ok(content) => json!({ "content": content }),
                Err(error) => json!({
                    "content": [{ "type": "text", "text": error }],
                    "isError": true,
                }),
            }
        }
        _ => return Some(failure(id, -32601, &format!("no method '{method}'"))),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

/// The tools, as `tools/list` gives them.
fn tools() -> Value {
    // What says which plant: the same in every tool that takes one.
    let plant = json!({
        "kind": {
            "type": "string",
            "description": "grass, flower, bush, tree, conifer, palm, fern or recipe (tree)",
        },
        "preset": {
            "type": ["string", "integer"],
            "description": "A preset of the kind: its number from 0, or part of its name (0)",
        },
        "seed": { "type": "integer", "minimum": 0, "description": "Random seed (1)" },
        "detail": { "type": "number", "description": "Mesh detail, 1 by default" },
        "params": {
            "type": "object",
            "description": "A whole parameter file in place of kind and preset, as the \
                            params tool gives it. Values it leaves out take the defaults \
                            of the kind.",
        },
        "params_file": {
            "type": "string",
            "description": "The path of a parameter file (.json), in place of kind and preset",
        },
        "changes": {
            "type": "object",
            "description": "Parameters to change, each by its path as describe gives it: \
                            {\"params.Tree.wood.density\": 400, \"seed\": 7}. A value may be \
                            a whole part of the file, such as a list.",
        },
    });
    let tool = |name: &str, about: &str, reads: bool, own: Value| {
        let mut properties = own;
        if name != "list_presets" && name != "random_recipe" {
            for (key, value) in plant.as_object().expect("an object") {
                properties[key] = value.clone();
            }
        }
        json!({
            "name": name,
            "description": about,
            "inputSchema": { "type": "object", "properties": properties },
            "annotations": { "readOnlyHint": reads },
        })
    };
    json!([
        tool(
            "list_presets",
            "The kinds of plant and the presets of each.",
            true,
            json!({}),
        ),
        tool(
            "describe",
            "Every parameter of a plant: its path in the parameter file, type, value, \
             what it means, the names an enum takes, and the label and range of its \
             slider in the viewer. Values beyond a slider are not refused, but untried. \
             The whole of a tree is some ten thousand tokens: under narrows it.",
            true,
            json!({
                "under": {
                    "type": "string",
                    "description": "Only the parameters whose path starts with this, such \
                                    as params.Tree.organs; the parameter file is then left out",
                },
            }),
        ),
        tool(
            "params",
            "The whole parameter file of a plant, with any changes made. Pass it back as \
             params, or save it and name it as params_file.",
            true,
            json!({}),
        ),
        tool(
            "random_recipe",
            "The parameter file of a random recipe plant, as the viewer's random recipe \
             button makes it.",
            true,
            json!({
                "recipe": { "type": "integer", "minimum": 0, "description": "Which recipe (1)" },
                "seed": { "type": "integer", "minimum": 0, "description": "Random seed of the plant (the number of the recipe)" },
            }),
        ),
        tool(
            "render",
            "A picture of a plant, rendered without a window. It takes a few seconds.",
            // It writes a file where `save_to` names one.
            false,
            json!({
                "scene": {
                    "type": "string",
                    "enum": ["day", "dusk", "night", "blacklight"],
                    "description": "The light the plant stands in (day). Judge shape by day.",
                },
                "yaw": { "type": "number", "description": "Camera angle around the plant, degrees (34)" },
                "pitch": { "type": "number", "description": "Camera angle above the horizon, degrees (11)" },
                "zoom": { "type": "number", "description": "1 frames the whole plant; larger is closer" },
                "look": { "type": "number", "description": "Height the camera looks at, 0 (ground) to 1 (top) (0.5)" },
                "wind": { "type": "number", "description": "Wind strength (1); 0 is still air" },
                "wind_time": { "type": "number", "description": "The moment of the wind shown, seconds" },
                "glow": { "type": "number", "description": "Show every glow this many times as bright (1)" },
                "patch": { "type": "boolean", "description": "A patch of plants instead of one" },
                "weights": { "type": "boolean", "description": "The wind weights instead of the textures" },
                "lods": { "type": "integer", "minimum": 1, "maximum": 6, "description": "Levels of detail (4)" },
                "lod": { "type": "integer", "minimum": 0, "description": "The level shown (0, the full plant)" },
                "cards": { "type": "boolean", "description": "Small branches as cards in the last two levels" },
                "voxels": { "type": "boolean", "description": "Small branches as voxels in the last level" },
                "width": {
                    "type": "integer",
                    "minimum": 200,
                    "maximum": 1600,
                    "description": "Width of the picture in pixels (800); its height is 9/16 of it",
                },
                "save_to": { "type": "string", "description": "Also keep the picture (1600x900) at this path, which ends in .png" },
                "overwrite": { "type": "boolean", "description": "Write save_to though there is a file of that name" },
            }),
        ),
        tool(
            "export",
            "Writes a plant as a .glb file with its levels of detail, and says what is in it.",
            false,
            json!({
                "out": { "type": "string", "description": "The path of the file to write, which ends in .glb" },
                "overwrite": { "type": "boolean", "description": "Write though there are files of those names" },
                "lods": { "type": "integer", "minimum": 1, "maximum": 6, "description": "Levels of detail (4)" },
                "lod_files": { "type": "boolean", "description": "Each level in a file of its own" },
                "cards": { "type": "boolean", "description": "Small branches as cards in the last two levels" },
                "voxels": { "type": "boolean", "description": "Small branches as voxels in the last level" },
                "texture_size": { "type": "integer", "minimum": 16, "description": "Texture width and height, pixels (512)" },
                "wind_as_color": { "type": "boolean", "description": "Wind weights in COLOR_0 instead of _WIND" },
                "save_params": { "type": "boolean", "description": "Also write the parameter file beside the model" },
            }),
        ),
    ])
}

fn text(text: impl Into<String>) -> Value {
    json!({ "type": "text", "text": text.into() })
}

/// Runs a tool: what it gives back, as the content of the answer.
fn call(name: &str, arguments: &Value) -> Result<Vec<Value>, String> {
    let tools = tools();
    let tool = tools
        .as_array()
        .and_then(|tools| tools.iter().find(|tool| tool["name"] == name))
        .ok_or(format!("there is no tool '{name}'"))?;
    // A misspelt argument would be left out without a word, as a misspelt parameter was.
    let known = tool["inputSchema"]["properties"]
        .as_object()
        .expect("an object");
    let given = arguments
        .as_object()
        .ok_or("the arguments are not an object")?;
    if let Some(unknown) = given.keys().find(|key| !known.contains_key(*key)) {
        let known: Vec<_> = known.keys().map(String::as_str).collect();
        return Err(format!(
            "{name} takes no '{unknown}'; it takes {}",
            known.join(", ")
        ));
    }
    match name {
        "list_presets" => {
            let kinds: Vec<_> = PlantKind::ALL
                .iter()
                .map(|kind| json!({ "kind": kind.slug(), "presets": kind.presets() }))
                .collect();
            Ok(vec![text(Value::Array(kinds).to_string())])
        }
        "params" => Ok(vec![text(plant(arguments)?.to_json())]),
        "random_recipe" => {
            // Numbered as the tests number them (`RECIPE=50`, `probe` with `random 50`),
            // so a recipe that fails here can be looked at there.
            let recipe = whole(arguments, "recipe")?.unwrap_or(1);
            let seed = whole(arguments, "seed")?.unwrap_or(recipe);
            let dice = &mut Rng::new(recipe as u64 * 7919 + 13);
            let spec = PlantSpec {
                params: PlantParams::Recipe(RecipeParams::random(dice)),
                ..PlantSpec::preset(PlantKind::Recipe, 0, seed)
            };
            Ok(vec![text(spec.to_json())])
        }
        "describe" => {
            let work = Work::new()?;
            let file = work.params(&plant(arguments)?)?;
            let described = run(&["describe".into(), "--params".into(), file], &work)?;
            // As it was printed for a reader, with a third of it spaces.
            let mut described: Value = serde_json::from_str(&described)
                .map_err(|e| format!("describe did not print JSON: {e}"))?;
            match &arguments["under"] {
                Value::Null => {}
                Value::String(under) => {
                    let fields = described["fields"].as_array_mut().expect("a list");
                    fields.retain(|f| f["path"].as_str().is_some_and(|p| p.starts_with(under)));
                    if fields.is_empty() {
                        return Err(format!("the plant has no parameter under '{under}'"));
                    }
                    described.as_object_mut().expect("an object").remove("spec");
                }
                other => return Err(format!("under: {other} is not a path")),
            }
            Ok(vec![text(described.to_string())])
        }
        "render" => render(arguments),
        "export" => {
            let out = arguments["out"]
                .as_str()
                .ok_or("export needs out, the path of the .glb file to write")?;
            let mut written = vec![PathBuf::from(out)];
            if arguments["save_params"] == true {
                written.push(Path::new(out).with_extension("json"));
            }
            if arguments["lod_files"] == true {
                let stem = Path::new(out).file_stem().unwrap_or_default();
                let stem = stem.to_string_lossy();
                written.extend(
                    (1..6).map(|i| Path::new(out).with_file_name(format!("{stem}_lod{i}.glb"))),
                );
            }
            may_write(&written, "glb", arguments)?;
            let work = Work::new()?;
            let mut command = vec![
                "export".to_string(),
                "--json".into(),
                "--params".into(),
                work.params(&plant(arguments)?)?,
                "--out".into(),
                out.into(),
            ];
            numbers(arguments, &["lods", "texture_size"], &mut command)?;
            switches(
                arguments,
                &[
                    "lod_files",
                    "cards",
                    "voxels",
                    "wind_as_color",
                    "save_params",
                ],
                &mut command,
            )?;
            Ok(vec![text(run(&command, &work)?.trim())])
        }
        _ => unreachable!("every tool of the list is run here"),
    }
}

/// An agent names the files a tool writes, and may have been talked into a name by
/// what it read. So the first of them ends as its kind of file does, and none takes the
/// place of a file that is there unless `overwrite` says so: the most a call can do is
/// add a model, a picture or a parameter file.
fn may_write(files: &[PathBuf], extension: &str, arguments: &Value) -> Result<(), String> {
    let first = &files[0];
    let ends = first
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(extension));
    if !ends {
        return Err(format!("{} does not end in .{extension}", first.display()));
    }
    match &arguments["overwrite"] {
        Value::Bool(true) => return Ok(()),
        Value::Null | Value::Bool(false) => {}
        other => return Err(format!("overwrite: {other} is not true or false")),
    }
    // A link counts as a file whatever it points at.
    match files.iter().find(|file| file.symlink_metadata().is_ok()) {
        Some(taken) => Err(format!(
            "{} is there already: name another file, or pass overwrite",
            taken.display()
        )),
        None => Ok(()),
    }
}

/// A whole number among the arguments, if it is there.
fn whole(arguments: &Value, name: &str) -> Result<Option<u32>, String> {
    match &arguments[name] {
        Value::Null => Ok(None),
        value => value
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .map(Some)
            .ok_or(format!("{name}: {value} is not a whole number from 0")),
    }
}

/// Adds `--name value` for each of the numbers that was given.
fn numbers(arguments: &Value, names: &[&str], command: &mut Vec<String>) -> Result<(), String> {
    for name in names {
        match &arguments[*name] {
            Value::Null => {}
            Value::Number(n) => command.extend([flag(name), n.to_string()]),
            other => return Err(format!("{name}: {other} is not a number")),
        }
    }
    Ok(())
}

/// Adds `--name` for each of the switches that is on.
fn switches(arguments: &Value, names: &[&str], command: &mut Vec<String>) -> Result<(), String> {
    for name in names {
        match &arguments[*name] {
            Value::Null | Value::Bool(false) => {}
            Value::Bool(true) => command.push(flag(name)),
            other => return Err(format!("{name}: {other} is not true or false")),
        }
    }
    Ok(())
}

fn flag(name: &str) -> String {
    format!("--{}", name.replace('_', "-"))
}

/// The plant the arguments name: a parameter file or a preset, with its seed, detail
/// and changes.
fn plant(arguments: &Value) -> Result<PlantSpec, String> {
    let named = !arguments["kind"].is_null() || !arguments["preset"].is_null();
    let mut spec = match (&arguments["params"], &arguments["params_file"]) {
        (Value::Null, Value::Null) => {
            let kind = match &arguments["kind"] {
                Value::Null => PlantKind::Tree,
                Value::String(slug) => {
                    PlantKind::from_slug(slug).ok_or(format!("unknown kind '{slug}'"))?
                }
                other => return Err(format!("kind: {other} is not a name")),
            };
            PlantSpec::preset(kind, preset(kind, &arguments["preset"])?, 1)
        }
        _ if named => {
            return Err("a parameter file is a plant already: leave kind and preset out".into());
        }
        (Value::Object(_), Value::Null) => PlantSpec::from_json(&arguments["params"].to_string())
            .map_err(|e| format!("params: {e}"))?,
        (Value::Null, Value::String(path)) => {
            PlantSpec::load(Path::new(path)).map_err(|e| format!("{path}: {e}"))?
        }
        (Value::Null, other) => return Err(format!("params_file: {other} is not a path")),
        (_, Value::Null) => return Err("params is not an object".into()),
        _ => return Err("give params or params_file, not both".into()),
    };
    if let Some(seed) = whole(arguments, "seed")? {
        spec.seed = seed;
    }
    match &arguments["detail"] {
        Value::Null => {}
        Value::Number(n) => spec.detail = n.as_f64().unwrap_or(1.0) as f32,
        other => return Err(format!("detail: {other} is not a number")),
    }
    match &arguments["changes"] {
        Value::Null => Ok(spec),
        Value::Object(changes) => {
            let mut file: Value = serde_json::from_str(&spec.to_json()).expect("JSON just written");
            // One at a time, so that the one the plant does not take is named.
            for (path, value) in changes {
                *at(&mut file, path)? = value.clone();
                spec = PlantSpec::from_json(&file.to_string())
                    .map_err(|e| format!("{path} cannot be {value}: {e}"))?;
            }
            Ok(spec)
        }
        other => Err(format!(
            "changes: {other} is not an object of paths and values"
        )),
    }
}

/// The number of a preset given as a number or as part of its name.
fn preset(kind: PlantKind, given: &Value) -> Result<usize, String> {
    let names = kind.presets();
    let all = || {
        let numbered: Vec<_> = names
            .iter()
            .enumerate()
            .map(|(i, name)| format!("{i} {name}"))
            .collect();
        numbered.join(", ")
    };
    match given {
        Value::Null => Ok(0),
        Value::Number(n) => n
            .as_u64()
            .map(|n| n as usize)
            .filter(|n| *n < names.len())
            .ok_or(format!("{} has no preset {n}: {}", kind.slug(), all())),
        Value::String(part) => names
            .iter()
            .position(|name| name.to_lowercase().contains(&part.to_lowercase()))
            .ok_or(format!(
                "no {} preset matches '{part}': {}",
                kind.slug(),
                all()
            )),
        other => Err(format!("preset: {other} is not a number or a name")),
    }
}

/// The value of a parameter file at a path as `describe` writes it:
/// `params.Recipe.rules[0].grows[2].grows.Organ.width`.
fn at<'a>(file: &'a mut Value, path: &str) -> Result<&'a mut Value, String> {
    let missing = || format!("the plant has no parameter '{path}' (describe lists them)");
    let mut here = file;
    for step in path.split('.') {
        let mut parts = step.split('[');
        let name = parts.next().unwrap_or_default();
        here = here.get_mut(name).ok_or_else(missing)?;
        for index in parts {
            let index: usize = index
                .strip_suffix(']')
                .and_then(|n| n.parse().ok())
                .ok_or_else(missing)?;
            here = here.get_mut(index).ok_or_else(missing)?;
        }
    }
    Ok(here)
}

/// A folder for the files of one call, gone when the call is over.
struct Work(PathBuf);

impl Work {
    /// The folder is made here and is this user's alone: one that is there already, or
    /// a link in its place, is somebody else's, and the next name is tried.
    fn new() -> Result<Self, String> {
        static CALLS: AtomicU32 = AtomicU32::new(0);
        let mut builder = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        let mut last = String::new();
        for _ in 0..16 {
            let moment = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.subsec_nanos());
            let name = format!(
                "verdant-mcp-{}-{}-{moment:08x}",
                std::process::id(),
                CALLS.fetch_add(1, Ordering::Relaxed)
            );
            let dir = std::env::temp_dir().join(name);
            match builder.create(&dir) {
                Ok(()) => return Ok(Self(dir)),
                Err(error) => last = format!("{}: {error}", dir.display()),
            }
        }
        Err(format!("no folder to work in: {last}"))
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// The plant as a parameter file, and the path of it for a command line.
    fn params(&self, spec: &PlantSpec) -> Result<String, String> {
        let path = self.file("plant.json");
        spec.save(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(path.to_string_lossy().into_owned())
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Runs this program with a command line and gives what it printed. Its output goes to
/// files: stdout here is the protocol's, and a pipe nobody reads fills up.
fn run(command: &[String], work: &Work) -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| format!("this program has no path: {e}"))?;
    let (printed, said) = (work.file("stdout"), work.file("stderr"));
    let create =
        |path: &Path| std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()));
    let mut run = Command::new(&exe);
    run.args(command)
        .stdin(Stdio::null())
        .stdout(create(&printed)?)
        .stderr(create(&said)?);
    // The shaders are read from the source tree, which `cargo run` points at and a
    // client that starts the program does not.
    let assets = Path::new(env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("BEVY_ASSET_ROOT").is_none() && assets.join("assets").is_dir() {
        run.env("BEVY_ASSET_ROOT", assets);
    }
    let mut child = run
        .spawn()
        .map_err(|e| format!("{} did not start: {e}", exe.display()))?;
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() > PATIENCE => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "stopped after {} s without an end",
                    PATIENCE.as_secs()
                ));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(error) => return Err(format!("lost the run: {error}")),
        }
    };
    if status.success() {
        return std::fs::read_to_string(&printed)
            .map_err(|e| format!("{}: {e}", printed.display()));
    }
    // What the command line said of itself, without the log of the renderer around it.
    let said = std::fs::read_to_string(&said).unwrap_or_default();
    let own: Vec<_> = said
        .lines()
        .filter_map(|line| line.strip_prefix("verdant: "))
        .collect();
    Err(match own.is_empty() {
        true => format!("the run failed ({status}): {}", said.trim()),
        false => own.join("\n"),
    })
}

/// A picture of the plant, as the viewer shows it.
fn render(arguments: &Value) -> Result<Vec<Value>, String> {
    let width = match whole(arguments, "width")? {
        None => 800,
        Some(width) if (200..=1600).contains(&width) => width,
        Some(width) => return Err(format!("width: {width} is not from 200 to 1600")),
    };
    // Asked before the seconds of rendering are spent.
    if let Value::String(path) = &arguments["save_to"] {
        may_write(&[PathBuf::from(path)], "png", arguments)?;
    }
    let work = Work::new()?;
    let picture = work.file("plant.png");
    let mut command = vec![
        "--params".to_string(),
        work.params(&plant(arguments)?)?,
        "--headless".into(),
        "--no-ui".into(),
        "--screenshot".into(),
        picture.to_string_lossy().into_owned(),
    ];
    match &arguments["scene"] {
        Value::Null => {}
        Value::String(scene) => command.extend(["--scene".into(), scene.clone()]),
        other => return Err(format!("scene: {other} is not a name")),
    }
    numbers(
        arguments,
        &[
            "yaw",
            "pitch",
            "zoom",
            "look",
            "wind",
            "wind_time",
            "glow",
            "lods",
            "lod",
        ],
        &mut command,
    )?;
    switches(
        arguments,
        &["patch", "weights", "cards", "voxels"],
        &mut command,
    )?;
    run(&command, &work)?;
    let mut said = String::from("1600x900");
    match &arguments["save_to"] {
        Value::Null => said.clear(),
        Value::String(path) => {
            if let Some(dir) = Path::new(path)
                .parent()
                .filter(|d| !d.as_os_str().is_empty())
            {
                std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            }
            std::fs::copy(&picture, path).map_err(|e| format!("{path}: {e}"))?;
            said = format!("Kept at {path} ({said}).");
        }
        other => return Err(format!("save_to: {other} is not a path")),
    }
    let full = image::open(&picture).map_err(|e| format!("the picture was not written: {e}"))?;
    let small = match width < full.width() {
        true => full.resize(width, u32::MAX, image::imageops::FilterType::Triangle),
        false => full,
    };
    let mut png = std::io::Cursor::new(Vec::new());
    small
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|e| format!("the picture could not be written as PNG: {e}"))?;
    let mut content = vec![json!({
        "type": "image",
        "data": base64(png.get_ref()),
        "mimeType": "image/png",
    })];
    if !said.is_empty() {
        content.push(text(said));
    }
    Ok(content)
}

/// Bytes as base64 text, which is how a picture travels in JSON.
fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, byte)| n | (*byte as u32) << (16 - 8 * i));
        for i in 0..4 {
            text.push(match i <= chunk.len() {
                true => LETTERS[(n >> (18 - 6 * i) & 63) as usize] as char,
                false => '=',
            });
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_is_the_standard_one() {
        // The examples of RFC 4648.
        for (bytes, text) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(bytes.as_bytes()), text);
        }
        assert_eq!(base64(&[0xfb, 0xff, 0xfe]), "+//+");
    }

    #[test]
    fn the_work_folder_is_new_and_private() {
        let (one, two) = (Work::new().unwrap(), Work::new().unwrap());
        assert_ne!(one.0, two.0);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&one.0).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o700);
        }
        let dir = one.0.clone();
        drop(one);
        assert!(!dir.exists());
    }

    #[test]
    fn a_tool_writes_only_new_files_of_its_kind() {
        let work = Work::new().unwrap();
        let (new, taken) = (work.file("new.png"), work.file("taken.png"));
        std::fs::write(&taken, "a picture").unwrap();
        let none = json!({});
        assert!(may_write(std::slice::from_ref(&new), "png", &none).is_ok());
        let wrong = may_write(&[work.file("profile.sh")], "png", &none).unwrap_err();
        assert!(wrong.ends_with("does not end in .png"), "{wrong}");
        let there = may_write(&[new.clone(), taken.clone()], "png", &none).unwrap_err();
        assert!(there.contains("taken.png is there already"), "{there}");
        assert!(may_write(&[new, taken], "png", &json!({ "overwrite": true })).is_ok());
        // Before anything is grown or rendered.
        let error = call("export", &json!({ "out": "/etc/hosts" })).unwrap_err();
        assert!(error.ends_with("does not end in .glb"), "{error}");
        let error = call("render", &json!({ "save_to": "plant.jpg" })).unwrap_err();
        assert!(error.ends_with("does not end in .png"), "{error}");
    }

    #[test]
    fn a_notification_gets_no_answer() {
        let told = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
        assert_eq!(answer(&told), None);
    }

    #[test]
    fn a_client_is_met_at_its_version_or_the_last_known() {
        let hello = |version: &str| {
            let asked = json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": { "protocolVersion": version },
            });
            answer(&asked).unwrap()["result"]["protocolVersion"].clone()
        };
        assert_eq!(hello("2024-11-05"), "2024-11-05");
        assert_eq!(hello("2099-01-01"), "2025-06-18");
    }

    #[test]
    fn changes_are_made_by_path_and_checked() {
        let spec = plant(&json!({
            "kind": "tree",
            "preset": "oak",
            "seed": 7,
            "changes": { "params.Tree.wood.density": 410, "params.Tree.levels": 2 },
        }))
        .unwrap();
        let PlantParams::Tree(tree) = &spec.params else {
            panic!("a tree was asked for");
        };
        assert_eq!((spec.seed, tree.wood.density, tree.levels), (7, 410.0, 2));

        // A whole part of the file at once, read as a file is: what it leaves out is
        // the default.
        let recipe = plant(&json!({
            "kind": "recipe",
            "changes": { "params.Recipe.rules[0].grows": [{ "grows": { "Organ": { "kind": "Orb" } } }] },
        }))
        .unwrap();
        assert!(recipe.to_json().contains("\"Orb\""));

        let fails = |arguments: Value| plant(&arguments).unwrap_err();
        let unknown = fails(json!({ "changes": { "params.Tree.wood.densty": 410 } }));
        assert!(
            unknown.contains("no parameter 'params.Tree.wood.densty'"),
            "{unknown}"
        );
        let wrong = fails(json!({ "changes": { "params.Tree.levels": "many" } }));
        assert!(
            wrong.starts_with("params.Tree.levels cannot be \"many\""),
            "{wrong}"
        );
        let beyond =
            fails(json!({ "kind": "recipe", "changes": { "params.Recipe.rules[40].length": 1 } }));
        assert!(beyond.contains("no parameter"), "{beyond}");
        let both = fails(json!({ "kind": "tree", "params": {} }));
        assert!(both.contains("leave kind and preset out"), "{both}");
        let preset = fails(json!({ "kind": "palm", "preset": "oak" }));
        assert!(
            preset.contains("no palm preset matches 'oak': 0 "),
            "{preset}"
        );
    }

    #[test]
    fn a_misspelt_argument_is_refused() {
        let error = call("params", &json!({ "kid": "tree" })).unwrap_err();
        assert!(
            error.starts_with("params takes no 'kid'; it takes changes, detail, kind"),
            "{error}"
        );
        assert!(
            call("grow", &json!({}))
                .unwrap_err()
                .contains("no tool 'grow'")
        );
    }

    #[test]
    fn every_tool_is_listed_and_run() {
        let listed =
            answer(&json!({ "jsonrpc": "2.0", "id": "a", "method": "tools/list" })).unwrap();
        let tools = listed["result"]["tools"].as_array().unwrap();
        let names: Vec<_> = tools
            .iter()
            .map(|tool| tool["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "list_presets",
                "describe",
                "params",
                "random_recipe",
                "render",
                "export"
            ]
        );
        // The ones that run nothing else are run here; the rest in `tests/mcp.rs`.
        let presets = call("list_presets", &json!({})).unwrap();
        assert!(presets[0]["text"].as_str().unwrap().contains("\"conifer\""));
        let random = call("random_recipe", &json!({ "recipe": 50 })).unwrap();
        let file: Value = serde_json::from_str(random[0]["text"].as_str().unwrap()).unwrap();
        // What it gives is a plant the other tools take.
        assert!(plant(&json!({ "params": file })).is_ok());
    }
}
