//! Addons: small Lua programs that add widgets, panels, shortcuts, search results and
//! background work to the desktop. Each runs as a process of its own with little memory and
//! little time, and can only reach what its addon.conf names, so none can freeze the desktop.
//! The desktop (Addons.qml) and an addon talk in lines of JSON.

use anyhow::{Context, Result, bail, ensure};
use mlua::{Function, HookTriggers, Lua, LuaOptions, StdLib, Table, Value, VmState};
use serde_json::{Map, Value as Json, json};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::{BufRead, Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};
use std::{fs, thread};

const SHIPPED: &str = "/run/current-system/desktop/addons";
const DOCS: &str = include_str!("../../docs/addons.md");
const MEMORY: usize = 64 << 20;
/// How long one call into an addon may take.
const TIME: Duration = Duration::from_secs(2);
const NEEDS: [&str; 3] = ["web", "run", "files"];
const HELP: &str = "revive addon: add things to the desktop

  revive addon list          addons on this PC
  revive addon on NAME       turn one on
  revive addon off NAME      turn it off
  revive addon new NAME      start one of your own
  revive addon check NAME    run it once and show what it makes
  revive addon docs          how to write one";

fn home() -> Result<PathBuf> {
    Ok(PathBuf::from(
        std::env::var_os("HOME").context("no home folder")?,
    ))
}

fn own() -> Result<PathBuf> {
    Ok(home()?.join(".local/share/revive/addons"))
}

fn good_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 40
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// The user's own addon wins over a shipped one with the same name.
fn find(name: &str) -> Result<PathBuf> {
    ensure!(
        good_name(name),
        "addon names have only small letters, digits and -"
    );
    [own()?, PathBuf::from(SHIPPED)]
        .into_iter()
        .map(|d| d.join(name))
        .find(|d| d.join("main.lua").exists())
        .with_context(|| format!("there is no addon {name}. `revive addon list` shows them all"))
}

#[derive(Debug, Default, PartialEq)]
struct About {
    title: String,
    about: String,
    icon: String,
    needs: Vec<String>,
}

fn read_about(dir: &Path) -> Result<About> {
    let file = dir.join("addon.conf");
    parse_about(&fs::read_to_string(&file).with_context(|| format!("reading {}", file.display()))?)
}

fn parse_about(text: &str) -> Result<About> {
    let mut a = About::default();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line
            .split_once('=')
            .with_context(|| format!("addon.conf line {}: expected `key = value`", n + 1))?;
        let value = value.trim().to_owned();
        match key.trim() {
            "name" => a.title = value,
            "about" => a.about = value,
            "icon" => a.icon = value,
            "needs" => {
                a.needs = value
                    .split([',', ' '])
                    .filter(|w| !w.is_empty())
                    .map(str::to_owned)
                    .collect();
            }
            other => bail!(
                "addon.conf line {}: unknown key {other}. Known: name, about, icon, needs",
                n + 1
            ),
        }
    }
    ensure!(!a.title.is_empty(), "addon.conf has no `name = ...`");
    if let Some(n) = a.needs.iter().find(|n| !NEEDS.contains(&n.as_str())) {
        bail!("addon.conf: unknown need {n}. Known: {}", NEEDS.join(", "));
    }
    Ok(a)
}

fn all() -> Result<Vec<(String, PathBuf, bool)>> {
    let mut out: Vec<(String, PathBuf, bool)> = Vec::new();
    for (dir, mine) in [(own()?, true), (PathBuf::from(SHIPPED), false)] {
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if good_name(&name)
                && e.path().join("main.lua").exists()
                && !out.iter().any(|(n, ..)| *n == name)
            {
                out.push((name, e.path(), mine));
            }
        }
    }
    out.sort();
    Ok(out)
}

pub fn main(args: &[String]) -> Result<()> {
    let name = || args.get(1).context("which addon?");
    match args.first().map_or("", String::as_str) {
        "list" => {
            let json = args.iter().any(|a| a == "--json");
            let mut out = Vec::new();
            for (name, dir, mine) in all()? {
                let (about, wrong) = match read_about(&dir) {
                    Ok(a) => (a, String::new()),
                    Err(e) => (About::default(), format!("{e:#}")),
                };
                // Its settings are only known after main.lua ran. This does not start anything it asks for.
                let options = if json && wrong.is_empty() {
                    options_of(&name)
                } else {
                    Json::Null
                };
                if json {
                    out.push(json!({"id": name, "name": about.title, "about": about.about, "icon": about.icon,
                        "needs": about.needs, "dir": dir, "own": mine, "wrong": wrong, "options": options}));
                } else {
                    println!("{name:<16} {}{wrong}", about.about);
                }
            }
            if json {
                println!("{}", serde_json::to_string(&out)?);
            }
            Ok(())
        }
        "on" => {
            find(name()?)?;
            tell(&["set", name()?, "true"])?;
            crate::ui::good("It is on. Right-click the desktop or the taskbar to add its widget.");
            Ok(())
        }
        "off" => tell(&["set", name()?, "false"]),
        "key" => tell(&["key", name()?, args.get(2).context("which key?")?]),
        "keys" => keys(args.get(1).context("no keys given")?),
        "new" => new(name()?),
        "docs" => {
            print!("{DOCS}");
            Ok(())
        }
        "check" => check(name()?),
        "host" => host(name()?),
        "options" => {
            let a = Addon::load(name()?, &find(name()?)?, Map::new(), &channel().0)?;
            println!("{}", a.state.borrow().options);
            Ok(())
        }
        "" | "help" => {
            println!("{HELP}");
            Ok(())
        }
        other => bail!("unknown command {other}. Try `revive addon help`"),
    }
}

/// Asks in a process of its own, so a stuck addon cannot stop the list.
fn options_of(name: &str) -> Json {
    Command::new("/proc/self/exe")
        .args(["addon", "options", name])
        .stderr(Stdio::null())
        .output()
        .ok()
        .and_then(|o| {
            let text = String::from_utf8(o.stdout).ok()?;
            serde_json::from_str(text.lines().last()?).ok()
        })
        .unwrap_or_default()
}

/// Speaks to the running desktop.
fn tell(words: &[&str]) -> Result<()> {
    let shell = "/run/current-system/desktop/shell.qml";
    let done = Command::new("quickshell")
        .args(["-p", shell, "ipc", "call", "addons"])
        .args(words)
        .stdout(Stdio::null())
        .status()
        .context("reaching the desktop")?;
    ensure!(done.success(), "the desktop is not running");
    Ok(())
}

fn new(name: &str) -> Result<()> {
    ensure!(
        good_name(name),
        "addon names have only small letters, digits and -"
    );
    let dir = own()?.join(name);
    ensure!(!dir.exists(), "{} is already there", dir.display());
    fs::create_dir_all(&dir)?;
    fs::write(
        dir.join("addon.conf"),
        format!(
            "name = {name}\nabout = What it does, in a few words\nicon = applications-utilities\n# What it may use: web, run, files\nneeds =\n"
        ),
    )?;
    fs::write(
        dir.join("main.lua"),
        "-- `revive addon docs` explains everything. Saved changes show at once.\nlocal count = load(\"count\") or 0\n\nwidget {\n  name = \"Counter\",\n  view = function()\n    return row { icon \"list-add\", text(count) }\n  end,\n  press = function()\n    count = count + 1\n    save(\"count\", count)\n  end,\n}\n",
    )?;
    println!("Made {}", dir.display());
    println!("Next: revive addon on {name}, then add its widget with Edit taskbar.");
    Ok(())
}

/// Writes the desktop's key list again, with the shortcuts of addons: [[key, addon, number], ...].
fn keys(list: &str) -> Result<()> {
    let list: Vec<(String, String, u64)> =
        serde_json::from_str(list).context("reading the shortcuts")?;
    let dir = runtime_labwc()?;
    let rc = fs::read_to_string("/run/current-system/desktop/labwc/rc.xml")?;
    fs::write(dir.join("rc.xml"), with_keys(&rc, &list))?;
    Command::new("labwc").arg("--reconfigure").status()?;
    Ok(())
}

pub fn runtime_labwc() -> Result<PathBuf> {
    let run = std::env::var_os("XDG_RUNTIME_DIR").context("no session folder")?;
    Ok(PathBuf::from(run).join("revive-labwc"))
}

fn with_keys(rc: &str, list: &[(String, String, u64)]) -> String {
    let mut extra = String::new();
    for (key, addon, n) in list {
        // The desktop's own keys cannot be taken over.
        let Some(key) = labwc_key(key).filter(|k| !rc.contains(&format!("key=\"{k}\""))) else {
            continue;
        };
        if good_name(addon) {
            extra += &format!(
                "    <keybind key=\"{key}\"><action name=\"Execute\" command=\"revive addon key {addon} {n}\"/></keybind>\n"
            );
        }
    }
    rc.replacen("  </keyboard>", &format!("{extra}  </keyboard>"), 1)
}

/// "Super+Shift+W" as labwc writes it: "W-S-w".
fn labwc_key(key: &str) -> Option<String> {
    let mut parts: Vec<&str> = key.split('+').map(str::trim).collect();
    let last = parts.pop()?;
    ensure_word(last)?;
    let mut out = String::new();
    for p in parts {
        out += match p.to_lowercase().as_str() {
            "super" | "win" => "W-",
            "shift" => "S-",
            "ctrl" | "control" => "C-",
            "alt" => "A-",
            _ => return None,
        };
    }
    // A bare letter would be missing while typing.
    if out.is_empty() && last.len() == 1 {
        return None;
    }
    Some(
        out + &if last.len() == 1 {
            last.to_lowercase()
        } else {
            last.to_owned()
        },
    )
}

fn ensure_word(w: &str) -> Option<()> {
    (!w.is_empty() && w.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')).then_some(())
}

enum Msg {
    Line(String),
    /// An answer for the function with this number.
    Answer(u64, Json, Json),
    Changed,
    End,
}

/// What an addon registered while main.lua ran.
#[derive(Default)]
struct State {
    widgets: Vec<Table>,
    options: Json,
    set: Map<String, Json>,
    timers: Vec<(Instant, Duration, Function)>,
    keys: Vec<(String, Function)>,
    search: Option<Function>,
    waiting: HashMap<u64, Function>,
    /// Functions in what is shown now, and in what was shown before it.
    shown: HashMap<u64, Function>,
    before: HashMap<u64, Function>,
    next: u64,
    jobs: usize,
}

struct Addon {
    lua: Lua,
    state: Rc<RefCell<State>>,
    ends: Rc<Cell<Instant>>,
    out: String,
}

fn say(line: &Json) {
    // The desktop is gone when this fails, and then stdin ends as well.
    let mut o = std::io::stdout().lock();
    let _ = writeln!(o, "{line}");
    let _ = o.flush();
}

fn wrong(text: impl Into<String>) -> mlua::Error {
    mlua::Error::runtime(text.into())
}

/// Lua to JSON. Functions become numbers that the desktop sends back when pressed.
fn to_json(v: &Value, st: &mut State, depth: usize) -> mlua::Result<Json> {
    if depth > 24 {
        return Err(wrong("tables are nested too deeply"));
    }
    Ok(match v {
        Value::Nil => Json::Null,
        Value::Boolean(b) => json!(b),
        Value::Integer(i) => json!(i),
        Value::Number(n) => json!(n),
        Value::String(s) => json!(s.to_string_lossy()),
        Value::Function(f) => {
            st.next += 1;
            st.shown.insert(st.next, f.clone());
            json!(st.next)
        }
        Value::Table(t) => {
            let mut map = Map::new();
            let mut items = Vec::new();
            for i in 1..=t.raw_len() {
                // `cond and text "..."` leaves false behind when there is nothing to show.
                match t.raw_get::<Value>(i)? {
                    Value::Nil | Value::Boolean(false) if t.contains_key("kind")? => {}
                    x => items.push(to_json(&x, st, depth + 1)?),
                }
            }
            for pair in t.pairs::<Value, Value>() {
                let (k, x) = pair?;
                match k {
                    Value::Integer(i) if i >= 1 && i as usize <= t.raw_len() => {}
                    Value::Integer(_) | Value::Number(_) | Value::String(_) => {
                        let key = k.to_string()?;
                        map.insert(key, to_json(&x, st, depth + 1)?);
                    }
                    _ => return Err(wrong("only words and numbers can name a value")),
                }
            }
            if map.is_empty() && !items.is_empty() {
                Json::Array(items)
            } else {
                if !items.is_empty() {
                    map.insert("items".into(), Json::Array(items));
                }
                Json::Object(map)
            }
        }
        other => {
            return Err(wrong(format!(
                "a {} cannot be used here",
                other.type_name()
            )));
        }
    })
}

fn to_lua(lua: &Lua, v: &Json) -> mlua::Result<Value> {
    Ok(match v {
        Json::Null => Value::Nil,
        Json::Bool(b) => Value::Boolean(*b),
        Json::Number(n) => n.as_i64().map_or_else(
            || Value::Number(n.as_f64().unwrap_or_default()),
            Value::Integer,
        ),
        Json::String(s) => Value::String(lua.create_string(s)?),
        Json::Array(a) => {
            let t = lua.create_table()?;
            for (i, x) in a.iter().enumerate() {
                t.raw_set(i + 1, to_lua(lua, x)?)?;
            }
            Value::Table(t)
        }
        Json::Object(o) => {
            let t = lua.create_table()?;
            for (k, x) in o {
                t.raw_set(k.as_str(), to_lua(lua, x)?)?;
            }
            Value::Table(t)
        }
    })
}

/// Where an addon keeps what it saves.
fn store(name: &str) -> Result<PathBuf> {
    Ok(home()?
        .join(".local/share/revive/addon-data")
        .join(name)
        .with_extension("json"))
}

fn fetch(agent: &ureq::Agent, ask: &Json) -> Result<(String, u16)> {
    let url = ask["url"].as_str().context("no address given")?;
    ensure!(
        url.starts_with("https://") || url.starts_with("http://"),
        "addresses start with https://"
    );
    let mut r = ureq::http::Request::builder()
        .method(ask["method"].as_str().unwrap_or("GET"))
        .uri(url);
    for (k, v) in ask["headers"].as_object().into_iter().flatten() {
        r = r.header(k.as_str(), v.as_str().unwrap_or_default());
    }
    let mut got = agent.run(r.body(ask["body"].as_str().unwrap_or_default().to_owned())?)?;
    let code = got.status().as_u16();
    let mut text = Vec::new();
    got.body_mut()
        .as_reader()
        .take(4 << 20)
        .read_to_end(&mut text)?;
    Ok((String::from_utf8_lossy(&text).into_owned(), code))
}

fn program(words: &[String]) -> Result<(String, i32)> {
    let (first, rest) = words.split_first().context("run needs a program")?;
    let mut child = Command::new("timeout")
        .args(["60", first])
        .args(rest)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .with_context(|| format!("starting {first}"))?;
    let mut text = Vec::new();
    if let Some(out) = child.stdout.take() {
        out.take(1 << 20).read_to_end(&mut text)?;
    }
    let code = child.wait()?.code().unwrap_or(-1);
    Ok((String::from_utf8_lossy(&text).into_owned(), code))
}

impl Addon {
    fn load(name: &str, dir: &Path, set: Map<String, Json>, tx: &Sender<Msg>) -> Result<Self> {
        let about = read_about(dir)?;
        let has = |n: &str| about.needs.iter().any(|x| x == n);
        let libs = StdLib::TABLE
            | StdLib::STRING
            | StdLib::MATH
            | StdLib::UTF8
            | StdLib::COROUTINE
            | StdLib::OS;
        let lua = Lua::new_with(libs, LuaOptions::default()).map_err(plain)?;
        lua.set_memory_limit(MEMORY).map_err(plain)?;
        let ends = Rc::new(Cell::new(Instant::now() + TIME));
        let state = Rc::new(RefCell::new(State {
            set,
            ..State::default()
        }));
        let a = Self {
            lua,
            state,
            ends,
            out: String::new(),
        };
        a.words(name, dir, tx, has("web"), has("run"), has("files"))
            .map_err(plain)?;
        let e = a.ends.clone();
        a.lua
            .set_hook(
                HookTriggers::new().every_nth_instruction(10_000),
                move |_, _| {
                    if Instant::now() > e.get() {
                        return Err(wrong("this took longer than 2 seconds and was stopped"));
                    }
                    Ok(VmState::Continue)
                },
            )
            .map_err(plain)?;
        let code = fs::read_to_string(dir.join("main.lua")).context("reading main.lua")?;
        a.guarded(|| a.lua.load(code).set_name("@main.lua").exec())
            .map_err(plain)?;
        Ok(a)
    }

    /// Runs something of the addon with a time limit. If it is stuck where Lua cannot look at
    /// the clock, such as in a huge text search, the alarm ends the whole process.
    fn guarded<T>(&self, f: impl FnOnce() -> mlua::Result<T>) -> mlua::Result<T> {
        self.ends.set(Instant::now() + TIME);
        // SAFETY: alarm has no memory effects; its signal ends this process.
        unsafe { libc::alarm(5) };
        let r = f();
        // SAFETY: as above, this only cancels it.
        unsafe { libc::alarm(0) };
        r
    }

    /// Everything main.lua can call.
    fn words(
        &self,
        name: &str,
        dir: &Path,
        tx: &Sender<Msg>,
        web: bool,
        run: bool,
        files: bool,
    ) -> mlua::Result<()> {
        let lua = &self.lua;
        let g = lua.globals();
        lua.load(include_str!("addon.lua")).exec()?;
        // Nothing that reaches files, programs or raw bytecode.
        for n in ["dofile", "loadfile", "load", "collectgarbage"] {
            g.set(n, Value::Nil)?;
        }
        let os: Table = g.get("os")?;
        let safe = lua.create_table()?;
        for n in ["time", "date", "clock", "difftime"] {
            safe.set(n, os.get::<Value>(n)?)?;
        }
        g.set("os", safe)?;

        let st = self.state.clone();
        g.set(
            "widget",
            lua.create_function(move |_, t: Table| {
                if !matches!(t.get::<Value>("view")?, Value::Function(_)) {
                    return Err(wrong("widget needs `view = function() ... end`"));
                }
                let mut st = st.borrow_mut();
                if let Some(every) = t.get::<Option<f64>>("every")? {
                    let f: Function = t
                        .get("update")
                        .map_err(|_| wrong("`every` needs `update = function() ... end`"))?;
                    let gap = Duration::from_secs_f64(every.clamp(1.0, 86400.0));
                    st.timers.push((Instant::now(), gap, f));
                }
                st.widgets.push(t);
                Ok(())
            })?,
        )?;
        let st = self.state.clone();
        g.set(
            "settings",
            lua.create_function(move |_, t: Table| {
                let mut s = st.borrow_mut();
                let list = to_json(&Value::Table(t), &mut s, 0)?;
                for o in list.as_array().into_iter().flatten() {
                    let kind = o["kind"].as_str().unwrap_or_default();
                    if o["key"].as_str().is_none()
                        || !["text", "switch", "choice", "slider"].contains(&kind)
                    {
                        return Err(wrong(
                            "a setting needs key, name, usual and kind: text, switch, choice or slider",
                        ));
                    }
                }
                s.options = list;
                Ok(())
            })?,
        )?;
        let st = self.state.clone();
        g.set(
            "get",
            lua.create_function(move |lua, key: String| {
                let s = st.borrow();
                let usual = s
                    .options
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|o| o["key"] == json!(key));
                let v = s.set.get(&key).or(usual.map(|o| &o["usual"]));
                to_lua(lua, v.unwrap_or(&Json::Null))
            })?,
        )?;
        for (word, repeat) in [("every", true), ("after", false)] {
            let st = self.state.clone();
            g.set(
                word,
                lua.create_function(move |_, (secs, f): (f64, Function)| {
                    let mut s = st.borrow_mut();
                    if s.timers.len() >= 100 {
                        return Err(wrong("more than 100 timers"));
                    }
                    let gap = Duration::from_secs_f64(secs.clamp(0.1, 1e7));
                    let again = if repeat { gap } else { Duration::ZERO };
                    s.timers.push((Instant::now() + gap, again, f));
                    Ok(())
                })?,
            )?;
        }
        let st = self.state.clone();
        g.set(
            "shortcut",
            lua.create_function(move |_, (key, f): (String, Function)| {
                if labwc_key(&key).is_none() {
                    return Err(wrong(format!(
                        "{key} is not a shortcut. Write it like Super+Shift+W"
                    )));
                }
                st.borrow_mut().keys.push((key, f));
                Ok(())
            })?,
        )?;
        let st = self.state.clone();
        g.set(
            "search",
            lua.create_function(move |_, f: Function| {
                st.borrow_mut().search = Some(f);
                Ok(())
            })?,
        )?;
        g.set(
            "notify",
            lua.create_function(|_, (title, text): (String, Option<String>)| {
                say(&json!({"notify": [title, text.unwrap_or_default()]}));
                Ok(())
            })?,
        )?;
        g.set(
            "copy",
            lua.create_function(|_, text: String| {
                say(&json!({"copy": text}));
                Ok(())
            })?,
        )?;
        g.set(
            "open",
            lua.create_function(|_, url: String| {
                if !url.starts_with("https://") && !url.starts_with("http://") {
                    return Err(wrong("open is for web addresses"));
                }
                say(&json!({"open": url}));
                Ok(())
            })?,
        )?;
        g.set(
            "print",
            lua.create_function(|_, words: mlua::Variadic<Value>| {
                let w: Vec<String> = words
                    .iter()
                    .map(|v| v.to_string())
                    .collect::<mlua::Result<_>>()?;
                say(&json!({"log": w.join(" ")}));
                Ok(())
            })?,
        )?;
        let json = lua.create_table()?;
        let st = self.state.clone();
        json.set(
            "encode",
            lua.create_function(move |_, v: Value| {
                Ok(to_json(&v, &mut st.borrow_mut(), 0)?.to_string())
            })?,
        )?;
        json.set(
            "decode",
            lua.create_function(|lua, text: String| match serde_json::from_str(&text) {
                Ok(v) => Ok((to_lua(lua, &v)?, None)),
                Err(e) => Ok((Value::Nil, Some(e.to_string()))),
            })?,
        )?;
        g.set("json", json)?;

        let place = store(name).map_err(|e| wrong(format!("{e:#}")))?;
        let saved: Rc<RefCell<Map<String, Json>>> = Rc::new(RefCell::new(
            fs::read(&place)
                .ok()
                .and_then(|t| serde_json::from_slice(&t).ok())
                .unwrap_or_default(),
        ));
        let (all, st) = (saved.clone(), self.state.clone());
        g.set(
            "save",
            lua.create_function(move |_, (key, v): (String, Value)| {
                let v = to_json(&v, &mut st.borrow_mut(), 0)?;
                let mut all = all.borrow_mut();
                all.insert(key, v);
                let text = serde_json::to_vec(&*all).map_err(|e| wrong(e.to_string()))?;
                if text.len() > 8 << 20 {
                    return Err(wrong("an addon can save up to 8 MB"));
                }
                let new = place.with_extension("new");
                place
                    .parent()
                    .map_or(Ok(()), fs::create_dir_all)
                    .and_then(|()| fs::write(&new, text))
                    .and_then(|()| fs::rename(&new, &place))
                    .map_err(|e| wrong(format!("saving: {e}")))
            })?,
        )?;
        g.set(
            "load",
            lua.create_function(move |lua, key: String| {
                to_lua(lua, saved.borrow().get(&key).unwrap_or(&Json::Null))
            })?,
        )?;

        let denied = |word: &'static str, need: &'static str| {
            lua.create_function(move |_, _: mlua::MultiValue| -> mlua::Result<()> {
                Err(wrong(format!(
                    "{word} needs `needs = {need}` in addon.conf"
                )))
            })
        };
        // Both start something in the background and call the function with what came back.
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(20)))
            .http_status_as_error(false)
            .user_agent("revive-addon")
            .build()
            .into();
        let begin = |st: &Rc<RefCell<State>>, f: Function| -> mlua::Result<u64> {
            let mut s = st.borrow_mut();
            if s.jobs >= 8 {
                return Err(wrong("more than 8 things at once"));
            }
            s.jobs += 1;
            s.next += 1;
            let id = s.next;
            s.waiting.insert(id, f);
            Ok(id)
        };
        let (st, tx2) = (self.state.clone(), tx.clone());
        let f = lua.create_function(move |_, (ask, f): (Value, Function)| {
            let ask = match to_json(&ask, &mut st.borrow_mut(), 0)? {
                Json::String(s) => json!({"url": s}),
                o => o,
            };
            let id = begin(&st, f)?;
            let (tx, agent) = (tx2.clone(), agent.clone());
            thread::spawn(move || {
                let _ = tx.send(match fetch(&agent, &ask) {
                    Ok((text, code)) => Msg::Answer(id, json!(text), json!(code)),
                    Err(e) => Msg::Answer(id, Json::Null, json!(format!("{e:#}"))),
                });
            });
            Ok(())
        })?;
        g.set("web", if web { f } else { denied("web", "web")? })?;
        let (st, tx2) = (self.state.clone(), tx.clone());
        let f = lua.create_function(move |lua, (words, f): (Vec<String>, Option<Function>)| {
            let f = f.map_or_else(|| lua.create_function(|_, ()| Ok(())), Ok)?;
            let id = begin(&st, f)?;
            let tx = tx2.clone();
            thread::spawn(move || {
                let _ = tx.send(match program(&words) {
                    Ok((text, code)) => Msg::Answer(id, json!(text), json!(code)),
                    Err(e) => Msg::Answer(id, Json::Null, json!(format!("{e:#}"))),
                });
            });
            Ok(())
        })?;
        g.set("run", if run { f } else { denied("run", "run")? })?;

        let base = home().map_err(|e| wrong(format!("{e:#}")))?;
        let here = dir.to_owned();
        let full = move |p: &str| -> PathBuf {
            p.strip_prefix("~/")
                .map_or_else(|| here.join(p), |rest| base.join(rest))
        };
        let table = lua.create_table()?;
        let at = full.clone();
        table.set(
            "read",
            lua.create_function(move |_, p: String| {
                let mut text = Vec::new();
                match fs::File::open(at(&p)).and_then(|f| f.take(8 << 20).read_to_end(&mut text)) {
                    Ok(_) => Ok((Some(String::from_utf8_lossy(&text).into_owned()), None)),
                    Err(e) => Ok((None, Some(e.to_string()))),
                }
            })?,
        )?;
        let at = full.clone();
        table.set(
            "write",
            lua.create_function(move |_, (p, text): (String, String)| {
                match fs::write(at(&p), text) {
                    Ok(()) => Ok((true, None)),
                    Err(e) => Ok((false, Some(e.to_string()))),
                }
            })?,
        )?;
        table.set(
            "list",
            lua.create_function(move |_, p: String| {
                let mut names: Vec<String> = fs::read_dir(full(&p))
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect();
                names.sort();
                Ok(names)
            })?,
        )?;
        if files {
            g.set("files", table)?;
        } else {
            let t = lua.create_table()?;
            for w in ["read", "write", "list"] {
                t.set(w, denied("files", "files")?)?;
            }
            g.set("files", t)?;
        }
        Ok(())
    }

    /// Everything the desktop shows of this addon.
    fn picture(&self) -> mlua::Result<Json> {
        let widgets = self.state.borrow().widgets.clone();
        let mut list = Vec::new();
        {
            let mut s = self.state.borrow_mut();
            s.before = std::mem::take(&mut s.shown);
        }
        for (i, w) in widgets.iter().enumerate() {
            let mut shown = Map::new();
            for part in ["view", "panel"] {
                if let Some(f) = w.get::<Option<Function>>(part)? {
                    let v: Value = self.guarded(|| f.call(()))?;
                    let v = to_json(&v, &mut self.state.borrow_mut(), 0)?;
                    shown.insert(part.into(), v);
                }
            }
            for key in ["name", "about", "icon"] {
                if let Some(v) = w.get::<Option<String>>(key)? {
                    shown.insert(key.into(), json!(v));
                }
            }
            if let Some(f) = w.get::<Option<Function>>("press")? {
                let f = to_json(&Value::Function(f), &mut self.state.borrow_mut(), 0)?;
                shown.insert("press".into(), f);
            }
            let id = w.get::<Option<String>>("id")?;
            shown.insert(
                "id".into(),
                json!(id.unwrap_or_else(|| (i + 1).to_string())),
            );
            list.push(Json::Object(shown));
        }
        let s = self.state.borrow();
        let keys: Vec<&String> = s.keys.iter().map(|(k, _)| k).collect();
        Ok(
            json!({"widgets": list, "options": s.options, "keys": keys, "search": s.search.is_some()}),
        )
    }

    /// Sends the picture if anything in it is different. The numbers of functions change every
    /// time, so they do not count.
    fn show(&mut self) {
        match self.picture() {
            Ok(p) => {
                let text = without_numbers(&p).to_string();
                if text != self.out {
                    self.out = text;
                    say(&p);
                } else {
                    // The desktop still has the old numbers.
                    let mut s = self.state.borrow_mut();
                    s.shown = std::mem::take(&mut s.before);
                }
            }
            Err(e) => self.fail(&e),
        }
    }

    fn fail(&self, e: &mlua::Error) {
        say(&json!({"error": short(e)}));
    }

    fn call(&self, f: &Function, args: Vec<Json>) -> Option<Value> {
        let r = self.guarded(|| {
            let args: mlua::MultiValue = args
                .iter()
                .map(|a| to_lua(&self.lua, a))
                .collect::<mlua::Result<_>>()?;
            f.call::<Value>(args)
        });
        match r {
            Ok(v) => Some(v),
            Err(e) => {
                self.fail(&e);
                None
            }
        }
    }

    fn line(&mut self, text: &str) {
        let Ok(m) = serde_json::from_str::<Json>(text) else {
            return;
        };
        if let Some(n) = m["press"].as_u64() {
            let f = {
                let s = self.state.borrow();
                s.shown.get(&n).or_else(|| s.before.get(&n)).cloned()
            };
            if let Some(f) = f {
                self.call(&f, vec![m["value"].clone()]);
            }
        } else if let Some(n) = m["key"].as_u64() {
            let f = self
                .state
                .borrow()
                .keys
                .get(n as usize)
                .map(|(_, f)| f.clone());
            if let Some(f) = f {
                self.call(&f, vec![]);
            }
        } else if let Some(set) = m["set"].as_object() {
            let changed = self.state.borrow().set != *set;
            self.state.borrow_mut().set = set.clone();
            // New settings, such as another city, count at once.
            if changed {
                for t in &mut self.state.borrow_mut().timers {
                    if !t.1.is_zero() {
                        t.0 = Instant::now();
                    }
                }
            }
        } else if let Some(words) = m["search"].as_str() {
            let f = self.state.borrow().search.clone();
            if let Some(v) = f.and_then(|f| self.call(&f, vec![json!(words)])) {
                let list = to_json(&v, &mut self.state.borrow_mut(), 0);
                match list {
                    Ok(l) => say(&json!({"found": words, "results": l})),
                    Err(e) => self.fail(&e),
                }
            }
        }
    }

    /// Runs the timers that are due and says how long until the next one.
    fn timers(&self) -> Duration {
        let now = Instant::now();
        let mut due = Vec::new();
        self.state.borrow_mut().timers.retain_mut(|t| {
            if t.0 > now {
                return true;
            }
            due.push(t.2.clone());
            t.0 = now + t.1;
            !t.1.is_zero()
        });
        for f in due {
            self.call(&f, vec![]);
        }
        let s = self.state.borrow();
        s.timers
            .iter()
            .map(|t| t.0.saturating_duration_since(now))
            .min()
            .unwrap_or(Duration::from_secs(86400))
    }

    /// Works until the desktop goes away. True: the files changed, start again.
    fn work(&mut self, rx: &Receiver<Msg>) -> bool {
        loop {
            let wait = self.timers();
            self.show();
            let mut next = match rx.recv_timeout(wait) {
                Ok(m) => Some(m),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return false,
            };
            while let Some(m) = next {
                match m {
                    Msg::Line(l) => self.line(&l),
                    Msg::Answer(id, a, b) => {
                        let f = {
                            let mut s = self.state.borrow_mut();
                            s.jobs = s.jobs.saturating_sub(1);
                            s.waiting.remove(&id)
                        };
                        if let Some(f) = f {
                            self.call(&f, vec![a, b]);
                        }
                    }
                    Msg::Changed => return true,
                    Msg::End => return false,
                }
                next = rx.try_recv().ok();
            }
        }
    }
}

/// An error of Lua without its call list, as the author needs only the place and the reason.
fn short(e: &mlua::Error) -> String {
    let text = match e {
        mlua::Error::CallbackError { cause, traceback } => {
            // The place is only in the call list when our own function complained.
            let place = traceback
                .lines()
                .map(str::trim)
                .find(|l| l.starts_with("main.lua:"))
                .and_then(|l| l.split(": ").next())
                .unwrap_or("main.lua");
            return format!("{place}: {}", short(cause));
        }
        other => other.to_string(),
    };
    let text = text
        .trim_start_matches("runtime error: ")
        .trim_start_matches("syntax error: ");
    text.split("\nstack traceback")
        .next()
        .unwrap_or(text)
        .to_owned()
}

fn plain(e: mlua::Error) -> anyhow::Error {
    anyhow::anyhow!("{}", short(&e))
}

fn without_numbers(v: &Json) -> Json {
    match v {
        Json::Array(a) => a.iter().map(without_numbers).collect(),
        Json::Object(o) => o
            .iter()
            .filter(|(k, _)| !["press", "change", "enter"].contains(&k.as_str()))
            .map(|(k, v)| (k.clone(), without_numbers(v)))
            .collect::<Map<_, _>>()
            .into(),
        other => other.clone(),
    }
}

/// Waits for a change in the addon's folder.
fn watch(dir: &Path, tx: Sender<Msg>) {
    use std::os::unix::ffi::OsStrExt;
    let Ok(path) = std::ffi::CString::new(dir.as_os_str().as_bytes()) else {
        return;
    };
    thread::spawn(move || {
        // SAFETY: plain calls with a valid path and buffer; the descriptor lives as long as the process.
        unsafe {
            let fd = libc::inotify_init1(libc::IN_CLOEXEC);
            if fd < 0
                || libc::inotify_add_watch(
                    fd,
                    path.as_ptr(),
                    libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO,
                ) < 0
            {
                return;
            }
            let mut buf = [0u8; 4096];
            if libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) <= 0 {
                return;
            }
        }
        // Editors write in several steps.
        thread::sleep(Duration::from_millis(200));
        let _ = tx.send(Msg::Changed);
    });
}

fn host(name: &str) -> Result<()> {
    let dir = find(name)?;
    let (tx, rx) = channel();
    watch(&dir, tx.clone());
    let set = std::env::var("REVIVE_SET")
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let lines = tx.clone();
    thread::spawn(move || {
        for l in std::io::stdin().lock().lines().map_while(Result::ok) {
            if lines.send(Msg::Line(l)).is_err() {
                return;
            }
        }
        let _ = lines.send(Msg::End);
    });
    let again = match Addon::load(name, &dir, set, &tx) {
        Ok(mut a) => a.work(&rx),
        Err(e) => {
            say(&json!({"error": format!("{e:#}")}));
            // Nothing to run until the author saves a repaired file.
            loop {
                match rx.recv() {
                    Ok(Msg::Changed) => break true,
                    Ok(Msg::End) | Err(_) => break false,
                    Ok(_) => {}
                }
            }
        }
    };
    if again {
        let e = Command::new("/proc/self/exe")
            .args(["addon", "host", name])
            .exec();
        return Err(e).context("starting the addon again");
    }
    Ok(())
}

fn check(name: &str) -> Result<()> {
    let dir = find(name)?;
    let (tx, rx) = channel();
    let mut a = Addon::load(name, &dir, Map::new(), &tx)?;
    // Long enough for the first answers from the web.
    let end = Instant::now() + Duration::from_secs(10);
    a.timers();
    while a.state.borrow().jobs > 0 && Instant::now() < end {
        if let Ok(Msg::Answer(id, x, y)) = rx.recv_timeout(Duration::from_millis(200)) {
            let f = {
                let mut s = a.state.borrow_mut();
                s.jobs -= 1;
                s.waiting.remove(&id)
            };
            if let Some(f) = f {
                a.guarded(|| f.call::<()>((to_lua(&a.lua, &x)?, to_lua(&a.lua, &y)?)))
                    .map_err(plain)?;
            }
        }
    }
    let p = a.picture().map_err(plain)?;
    a.out.clear();
    println!("{}", serde_json::to_string_pretty(&without_numbers(&p))?);
    println!("{name}: no errors found");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addon(needs: &str, code: &str) -> Result<Addon> {
        let dir = std::env::temp_dir().join(format!(
            "revive-addon-{}-{:?}",
            std::process::id(),
            thread::current().id()
        ));
        fs::create_dir_all(&dir)?;
        fs::write(
            dir.join("addon.conf"),
            format!("name = Test\nneeds = {needs}"),
        )?;
        fs::write(dir.join("main.lua"), code)?;
        let r = Addon::load("test-addon", &dir, Map::new(), &channel().0);
        fs::remove_dir_all(&dir)?;
        r
    }

    #[test]
    fn a_widget_and_its_button() {
        let mut a = addon(
            "",
            "local n = 1\nwidget { name = 'N', view = function() return row { text(n), false, button { '+', press = function(v) n = n + (v or 1) end } } end }",
        )
        .unwrap();
        let p = a.picture().unwrap();
        let row = &p["widgets"][0]["view"];
        assert_eq!(row["kind"], "row");
        assert_eq!(row["items"][0]["items"][0], 1);
        assert_eq!(row["items"].as_array().unwrap().len(), 2);
        a.line(&json!({"press": row["items"][1]["press"], "value": 4}).to_string());
        let p = a.picture().unwrap();
        assert_eq!(p["widgets"][0]["view"]["items"][0]["items"][0], 5);
    }

    #[test]
    fn stays_inside() {
        for code in [
            "os.execute('true')",
            "io.open('/etc/passwd')",
            "require 'os'",
            "dofile('/etc/passwd')",
            "debug.getinfo(1)",
            "web('https://example.com', function() end)",
            "run({'true'})",
            "files.read('/etc/passwd')",
        ] {
            assert!(addon("", code).is_err(), "{code} was allowed");
        }
        assert!(addon("files", "assert(files.read('main.lua'))").is_ok());
    }

    #[test]
    fn endless_and_greedy_addons_are_stopped() {
        let e = addon("", "while true do end").err().unwrap().to_string();
        assert!(e.contains("2 seconds"), "{e}");
        assert!(
            addon(
                "",
                "local t = {} for i = 1, 1e9 do t[i] = ('x'):rep(1000) .. i end"
            )
            .is_err()
        );
    }

    /// One that catches the error and goes on is ended by the alarm, with its whole process.
    #[test]
    fn stubborn_addons_are_ended() {
        if std::env::var_os("REVIVE_STUBBORN").is_some() {
            let _ = addon(
                "",
                "while true do pcall(function() while true do end end) end",
            );
            return;
        }
        let done = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "addon::tests::stubborn_addons_are_ended"])
            .env("REVIVE_STUBBORN", "1")
            .stdout(Stdio::null())
            .status()
            .unwrap();
        assert_eq!(
            std::os::unix::process::ExitStatusExt::signal(&done),
            Some(libc::SIGALRM)
        );
    }

    #[test]
    fn errors_name_the_line() {
        let e = addon("", "\n\nwidget { name = 'x' }").err().unwrap();
        assert!(e.to_string().starts_with("main.lua:3: widget needs"), "{e}");
        let e = addon("", "local x = = 1").err().unwrap();
        assert!(e.to_string().contains("main.lua:1"), "{e}");
    }

    #[test]
    fn shortcuts() {
        assert_eq!(labwc_key("Super+Shift+W").as_deref(), Some("W-S-w"));
        assert_eq!(labwc_key("ctrl+F5").as_deref(), Some("C-F5"));
        assert_eq!(labwc_key("w"), None);
        assert_eq!(labwc_key("Super+\"/>"), None);
        let rc = "<keyboard>\n<keybind key=\"W-l\"/>\n  </keyboard>";
        let list = [
            ("Super+L".to_owned(), "a".to_owned(), 0),
            ("Super+K".to_owned(), "a".to_owned(), 1),
        ];
        let new = with_keys(rc, &list);
        assert!(new.contains("key a 1") && !new.contains("key a 0"), "{new}");
    }

    #[test]
    fn shipped_addons_work() {
        for e in fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/desktop/addons")).unwrap() {
            let dir = e.unwrap().path();
            let a = Addon::load("test-shipped", &dir, Map::new(), &channel().0).unwrap();
            a.picture().unwrap();
        }
    }
}
