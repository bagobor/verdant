//! `verdant mcp` as a client meets it: the program itself, spoken to over its stdin
//! and stdout. The tools that run nothing else are tested beside them in `src/mcp.rs`;
//! `render` needs a graphics card and is left to a run by hand (see AGENTS.md).

use std::{
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
};

use serde_json::{Value, json};

#[test]
fn an_agent_describes_changes_and_exports_a_plant() {
    let mut server = Command::new(env!("CARGO_BIN_EXE_verdant"))
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        // Not from the repository, as a client starts it.
        .current_dir(std::env::temp_dir())
        .spawn()
        .unwrap();
    let mut to = server.stdin.take().unwrap();
    let mut from = BufReader::new(server.stdout.take().unwrap());
    let mut id = 0;
    let mut ask = |method: &str, params: Value| {
        id += 1;
        let message = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        writeln!(to, "{message}").unwrap();
        let mut line = String::new();
        from.read_line(&mut line).unwrap();
        let answer: Value = serde_json::from_str(&line).expect("one message to a line");
        assert_eq!(answer["id"], id, "{line}");
        answer["result"].clone()
    };
    let mut call = |name: &str, arguments: Value| {
        let result = ask(
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        );
        let text = result["content"][0]["text"].as_str().unwrap().to_string();
        (text, result["isError"] == true)
    };

    let (described, failed) = call(
        "describe",
        json!({
            "kind": "tree",
            "preset": "oak",
            "changes": { "params.Tree.organs.thorns.density": 8 },
            "under": "params.Tree.organs.thorns",
        }),
    );
    assert!(!failed, "{described}");
    let described: Value = serde_json::from_str(&described).unwrap();
    let fields = described["fields"].as_array().unwrap();
    let field = |path: &str| fields.iter().find(|f| f["path"] == path).unwrap();
    // The change is in, and the range is the one the panel's slider has.
    let density = field("params.Tree.organs.thorns.density");
    assert_eq!(density["value"], 8.0);
    assert_eq!(
        (&density["min"], &density["max"]),
        (&json!(0.0), &json!(40.0))
    );
    assert!(
        fields
            .iter()
            .all(|f| f["path"].as_str().unwrap().contains("thorns"))
    );
    assert!(described.get("spec").is_none());

    let out = std::env::temp_dir().join(format!("verdant-mcp-test-{}", std::process::id()));
    // A run that failed leaves the folder, and a later one may have its number.
    let _ = std::fs::remove_dir_all(&out);
    let glb = out.join("tulip.glb");
    let (report, failed) = call(
        "export",
        json!({ "kind": "flower", "preset": "tulip", "seed": 3, "lods": 2, "out": glb }),
    );
    assert!(!failed, "{report}");
    let report: Value = serde_json::from_str(&report).unwrap();
    assert_eq!(report[0]["seed"], 3);
    assert_eq!(report[0]["lods"].as_array().unwrap().len(), 2);
    assert!(std::fs::metadata(&glb).unwrap().len() > 10_000);
    // The wind goes into a file as a loop any viewer plays, and into texture coordinates
    // for an engine's shader; the report says how close the loop is to the wind.
    let swaying = out.join("tulip_wind.glb");
    let (report, failed) = call(
        "export",
        json!({
            "kind": "flower", "preset": "tulip", "seed": 3, "lods": 1, "texture_size": 32,
            "wind_seconds": 2, "wind_targets": 6, "wind_uvs": true, "out": swaying,
        }),
    );
    assert!(!failed, "{report}");
    let report: Value = serde_json::from_str(&report).unwrap();
    let baked = &report[0]["wind_bake"];
    assert_eq!(
        (&baked["animation"], &baked["frames"], &baked["targets"]),
        (&json!("wind"), &json!(60), &json!(6)),
        "{report}"
    );
    assert!(baked["error_rms_mm"].as_f64().unwrap() < 5.0, "{report}");
    let (error, failed) = call(
        "export",
        json!({ "kind": "flower", "out": out.join("no.glb"), "wind_fps": -3 }),
    );
    assert!(failed && error.contains("--wind-fps"), "{error}");
    // A second time it would take the place of the first.
    let again = json!({ "kind": "flower", "out": glb });
    let (error, failed) = call("export", again);
    assert!(failed && error.contains("is there already"), "{error}");
    std::fs::remove_dir_all(&out).unwrap();

    // What the command line refuses comes back in its words, as a failed call.
    let (error, failed) = call(
        "export",
        json!({ "kind": "flower", "out": glb, "lods": "two" }),
    );
    assert!(
        failed && error == "lods: \"two\" is not a number",
        "{error}"
    );
    let (error, failed) = call("describe", json!({ "params_file": "/no/such/file.json" }));
    assert!(
        failed && error.starts_with("/no/such/file.json: "),
        "{error}"
    );

    // A line that is not text is answered and the server goes on to the next, which
    // holds two messages and gets the one answer that is owed in a list.
    let lines: &[u8] = b"\xff\n[{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"},\
                         {\"jsonrpc\":\"2.0\",\"id\":\"p\",\"method\":\"ping\"}]\n";
    to.write_all(lines).unwrap();
    let mut line = String::new();
    from.read_line(&mut line).unwrap();
    let refused: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(refused["error"]["code"], -32700, "{line}");
    line.clear();
    from.read_line(&mut line).unwrap();
    let answers: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(
        answers,
        json!([{ "jsonrpc": "2.0", "id": "p", "result": {} }])
    );

    drop(to);
    assert!(server.wait().unwrap().success());
}
