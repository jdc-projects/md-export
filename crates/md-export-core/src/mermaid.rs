//! The built-in Mermaid transform: Mermaid's own bundle, in an engine with no file or network access.

mod labels;
mod lines;

use std::time::{Duration, Instant};

use md_export_contract::{
    Asset, ImageFormat, Kind, Match, Matched, Node, Problem, Replacement, Request, Response,
};
use rquickjs::{
    Array, CatchResultExt, CaughtError, Context, Ctx, Function, Persistent, Promise, Runtime,
};
use serde::Deserialize;
use serde_json::Value;

use crate::{
    fonts::{self, Style},
    transform::Transform,
};

const BUNDLE: &str = include_str!("../../../node_modules/mermaid/dist/mermaid.min.js");
const UTC: &str = include_str!("mermaid/utc.js");
const HOST: &str = include_str!("mermaid/host.js");
pub(crate) const MANIFEST: &str = include_str!("mermaid.toml");

const STACK: usize = 4 << 20;
/// Longer messages may quote much of the diagram.
const LONGEST_MESSAGE: usize = 300;

pub(crate) struct Mermaid {
    matches: [Match; 1],
    timeout: Duration,
    memory: usize,
}

impl Mermaid {
    pub(crate) fn new(timeout: Duration) -> Self {
        Self {
            matches: [Match {
                kind: "code".into(),
                lang: Some("mermaid".into()),
            }],
            timeout,
            memory: 512 << 20,
        }
    }
}

impl Transform for Mermaid {
    fn name(&self) -> &'static str {
        "mermaid"
    }

    fn matches(&self) -> &[Match] {
        &self.matches
    }

    fn run(&self, request: &Request) -> Result<Response, String> {
        let engine = Engine::new(self.timeout, self.memory)?;
        let (checked, draw) = engine.start(UTC, &request.options, &request.date)?;
        let mut response = Response {
            errors: checked.errors.into_iter().map(Problem::from).collect(),
            warnings: checked.warnings.into_iter().map(Problem::from).collect(),
            ..Response::default()
        };
        if request.nodes.is_empty() {
            let possible = checked.possible.into_iter().map(Problem::from);
            response.warnings.extend(possible);
        }
        if !response.errors.is_empty() {
            return Ok(response);
        }
        for Matched { id, node } in &request.nodes {
            let Kind::Code { value, .. } = &node.kind else {
                return Err("was sent something other than code".into());
            };
            let first = node.position.map_or(1, |position| position.start.line);
            let drawing = engine
                .draw(&draw, value)
                .map_err(|cause| format!("{cause}, at the diagram on line {first}"))?;
            answer(&mut response, id, first, drawing)?;
        }
        Ok(response)
    }
}

/// What `host.js` makes of the options.
#[derive(Deserialize)]
struct Checked {
    errors: Vec<OptionMessage>,
    warnings: Vec<OptionMessage>,
    /// Only told when there is no diagram to show whether they apply.
    possible: Vec<OptionMessage>,
}

#[derive(Deserialize)]
struct OptionMessage {
    option: String,
    message: String,
}

impl From<OptionMessage> for Problem {
    fn from(OptionMessage { option, message }: OptionMessage) -> Self {
        Self {
            option: Some(option),
            message: shorten(&message),
            ..Self::default()
        }
    }
}

/// What `host.js` gives for a diagram. Lines count from the first inside the code block.
#[derive(Deserialize)]
#[serde(untagged)]
enum Drawing {
    Drawn { svg: String, warnings: Vec<Message> },
    Failed { error: Message },
}

#[derive(Deserialize)]
struct Message {
    message: String,
    line: Option<usize>,
}

fn answer(response: &mut Response, id: &str, first: usize, drawing: Drawing) -> Result<(), String> {
    let problem = |message: Message| Problem {
        id: Some(id.into()),
        message: shorten(&message.message),
        line: message.line.map(|line| first + line),
        ..Problem::default()
    };
    match drawing {
        Drawing::Failed { error } => response.errors.push(problem(error)),
        Drawing::Drawn { svg, warnings } => {
            let labelled = labels::label(&svg)?;
            response.assets.insert(
                id.into(),
                Asset {
                    format: ImageFormat::Svg,
                    data: labelled.svg,
                    inline: None,
                },
            );
            response.warnings.extend(warnings.into_iter().map(problem));
            response.replacements.push(Replacement {
                id: id.into(),
                nodes: vec![picture(id, labelled.alt)],
            });
        }
    }
    Ok(())
}

fn picture(id: &str, alt: String) -> Node {
    let node = |kind| Node {
        kind,
        position: None,
    };
    node(Kind::Paragraph {
        children: vec![node(Kind::Image {
            url: format!("asset:{id}"),
            title: None,
            alt: Some(alt),
        })],
    })
}

fn shorten(message: &str) -> String {
    let line = message.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= LONGEST_MESSAGE {
        return line;
    }
    line.chars().take(LONGEST_MESSAGE).chain(['…']).collect()
}

fn describe(cause: &CaughtError<'_>) -> String {
    let message = match cause {
        CaughtError::Exception(error) => error.message().unwrap_or_default(),
        CaughtError::Value(value) => match value.as_string() {
            Some(text) => text.to_string().unwrap_or_default(),
            None => String::new(),
        },
        CaughtError::Error(error) => error.to_string(),
    };
    // Without the memory for an error, the engine throws null, or an error that says nothing.
    if message.is_empty() || message.contains("out of memory") {
        return "ran out of memory".into();
    }
    shorten(&message)
}

/// Not usable again after it hits a limit.
struct Engine {
    context: Context,
    deadline: Instant,
    timeout: Duration,
}

type Draw = Persistent<Function<'static>>;

impl Engine {
    fn new(timeout: Duration, memory: usize) -> Result<Self, String> {
        let runtime = Runtime::new().map_err(|e| e.to_string())?;
        runtime.set_max_stack_size(STACK);
        runtime.set_memory_limit(memory);
        let deadline = Instant::now() + timeout;
        runtime.set_interrupt_handler(Some(Box::new(move || Instant::now() >= deadline)));
        let context = Context::full(&runtime).map_err(|e| e.to_string())?;
        Ok(Self {
            context,
            deadline,
            timeout,
        })
    }

    /// Loads Mermaid after `before`, and gives the function that draws a diagram.
    fn start(&self, before: &str, options: &Value, date: &str) -> Result<(Checked, Draw), String> {
        let (checked, draw) = self.run(|js| {
            js.eval::<(), _>("globalThis.self = globalThis")?;
            js.eval::<(), _>(before)?;
            js.eval::<(), _>(BUNDLE)?;
            let host: Function<'_> = js.eval(HOST)?;
            let options = js.json_parse(options.to_string())?;
            let started: Promise<'_> =
                host.call((options, date, Function::new(js.clone(), width)?))?;
            let started: Array<'_> = started.finish()?;
            let checked: String = started.get(0)?;
            let draw: Function<'_> = started.get(1)?;
            Ok((checked, Persistent::save(js, draw)))
        })?;
        let checked = serde_json::from_str(&checked).map_err(|e| e.to_string())?;
        Ok((checked, draw))
    }

    fn draw(&self, draw: &Draw, source: &str) -> Result<Drawing, String> {
        let json = self.run(|js| {
            let promise: Promise<'_> = draw.clone().restore(js)?.call((source,))?;
            promise.finish::<String>()
        })?;
        serde_json::from_str(&json).map_err(|e| e.to_string())
    }

    fn run<T>(
        &self,
        work: impl for<'js> FnOnce(&Ctx<'js>) -> rquickjs::Result<T>,
    ) -> Result<T, String> {
        let result = self
            .context
            .with(|js| work(&js).catch(&js).map_err(|cause| describe(&cause)));
        if Instant::now() >= self.deadline {
            return Err(format!("took longer than {:?}", self.timeout));
        }
        result
    }
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "JavaScript gives its own copies"
)]
fn width(text: String, family: String, mono: bool, bold: bool, italic: bool) -> f64 {
    let main = labels::main_font(mono || labels::is_mono(&family));
    fonts::width(&text, main, Style { bold, italic })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const DATE: &str = "2026-01-31T09:00:00Z";
    const MINUTE: Duration = Duration::from_mins(1);

    fn request(source: &str) -> Request {
        let kind = Kind::Code {
            lang: Some("mermaid".into()),
            meta: None,
            value: source.into(),
        };
        Request {
            date: DATE.into(),
            options: json!({ "theme": "default", "config": {} }),
            nodes: vec![Matched {
                id: "n1".into(),
                node: Node {
                    kind,
                    position: None,
                },
            }],
        }
    }

    #[test]
    fn shadows_are_an_option() {
        let plain = "flowchart LR\n a --> b";
        let coloured = "---\nconfig:\n  theme: neo\n  themeVariables:\n    primaryColor: '#ff0000'\n---\nflowchart LR\n a --> b";
        for source in [plain, coloured] {
            for shadows in [false, true] {
                let mut request = request(source);
                request.options["shadows"] = shadows.into();
                request.options["config"] = json!({ "themeVariables": { "lineColor": "#123456" } });
                let response = Mermaid::new(MINUTE).run(&request).unwrap();
                let image = response.assets.values().next().unwrap();
                let svg = String::from_utf8_lossy(&image.data);
                assert_eq!(svg.contains("drop-shadow"), shadows, "{source}");
                assert!(svg.contains("#123456"), "{source}");
            }
        }
    }

    fn engine(timeout: u64, memory: usize) -> Engine {
        Engine::new(Duration::from_millis(timeout), memory << 20).unwrap()
    }

    #[test]
    fn stops_at_its_time_limit() {
        for script in [
            "while (true) {}",
            "try { while (true) {} } catch { while (true) {} }",
            "/^(a+)+$/.test('a'.repeat(34) + 'b')",
        ] {
            let error = engine(100, 64).run(|js| js.eval::<(), _>(script));
            assert_eq!(error, Err("took longer than 100ms".into()), "{script}");
        }
        let endless = "(async () => { while (true) await 0 })()";
        let error = engine(100, 64).run(|js| js.eval::<Promise<'_>, _>(endless)?.finish::<()>());
        assert_eq!(error, Err("took longer than 100ms".into()));
    }

    #[test]
    fn a_limit_fails_the_whole_request() {
        let slow = Mermaid {
            timeout: Duration::from_millis(1),
            ..Mermaid::new(MINUTE)
        };
        let error = slow.run(&request("pie\n \"a\": 1"));
        assert_eq!(error, Err("took longer than 1ms".into()));

        for megabytes in [8, 16, 24] {
            let small = Mermaid {
                memory: megabytes << 20,
                ..Mermaid::new(MINUTE)
            };
            let error = small.run(&request("pie\n \"a\": 1"));
            assert_eq!(error, Err("ran out of memory".into()), "{megabytes}");
        }
    }

    /// Threads of tests have less stack than the engine may use.
    #[test]
    fn deep_recursion_is_an_error_not_a_crash() {
        let test = || {
            let deep = "const f = () => f() + 1; f()";
            let error = engine(60_000, 64).run(|js| js.eval::<(), _>(deep));
            assert_eq!(error, Err("Maximum call stack size exceeded".into()));

            let open = "subgraph s\n".repeat(5000);
            let source = format!("flowchart TB\n{open}x\n{}", "end\n".repeat(5000));
            let response = Mermaid::new(MINUTE).run(&request(&source)).unwrap();
            assert_eq!(response.errors.len(), 1, "{:?}", response.errors);
        };
        let thread = std::thread::Builder::new().stack_size(crate::STACK);
        thread.spawn(test).unwrap().join().unwrap();
    }

    #[test]
    fn stops_at_its_memory_limit() {
        let grow = "const all = []; while (true) all.push(new Array(1e5).fill(1))";
        let error = engine(60_000, 64).run(|js| js.eval::<(), _>(grow));
        assert_eq!(error, Err("ran out of memory".into()));
    }

    /// Windows ignores `TZ` here, so this looks for any use of the computer's time zone instead.
    #[test]
    fn dates_never_use_the_time_zone() {
        const REFUSE: &str = r#"
            for (const name of Object.getOwnPropertyNames(Date.prototype)) {
                if (/^[gs]et(?!UTC|Time$)|^to(?!ISOString|UTCString|JSON)/.test(name))
                    Date.prototype[name] = () => { throw new Error("local time: " + name) };
            }
        "#;
        let engine = engine(60_000, 512);
        let options = json!({ "theme": "default", "config": {} });
        let (_, draw) = engine
            .start(&format!("{REFUSE}{UTC}"), &options, DATE)
            .unwrap();
        for source in [
            "gantt\n dateFormat YYYY-MM-DD\n axisFormat %a %d %b %Y %H:%M %j %U\n excludes weekends\n a :a, 2026-03-27, 5d\n b :after a, 1w",
            "gantt\n dateFormat D MMM YYYY\n tickInterval 1week\n a :a, 29 Mar 2026, 2M",
        ] {
            let drawing = engine.draw(&draw, source).unwrap();
            assert!(matches!(drawing, Drawing::Drawn { .. }), "{source}");
        }
        let instants = engine.run(|js| {
            js.eval::<Vec<f64>, _>(
                "[+new Date(2026, 2, 29, 2, 30), +new Date('2026-07-01T00:00'), +new Date('1 July 2026'),
                  Date.parse('2026-07-01T02:00+02:00'), +new Date('1-Jul-2026'), +new Date('07-01-2026'),
                  +new Date('Jul-01-2026'), new Date(0).getHours(), new Date().getTimezoneOffset()]",
            )
        });
        let july = 1_782_864_000_000.0;
        assert_eq!(
            instants,
            Ok(vec![
                1_774_751_400_000.0,
                july,
                july,
                july,
                july,
                july,
                july,
                0.0,
                0.0
            ])
        );
    }
}
