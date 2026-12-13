use std::{
    io::{self, Read},
    time::Duration,
};

use smithay_client_toolkit::shell::wlr_layer::{Anchor, Layer};

pub(super) const HELP: &str = "Usage: mangonag [options]
  -m, --message TEXT                  Message to display
  -l, --detailed-message              Append lines from standard input
  -t, --type error|warning|info       Color preset (default: error)
  -e, --edge top|bottom               Output edge (default: top)
  -y, --layer overlay|top|bottom      Layer to display on (default: top)
  -o, --output NAME                   Output to display on
  -f, --font FONT                     Pango font description (default: monospace 13)
  -s, --dismiss-button TEXT           Dismiss button label (default: X)
  -b, --button TEXT [COMMAND]         Run a command in a terminal (or dismiss)
  -B, --button-no-terminal TEXT [COMMAND]
                                      Run a command directly (or dismiss)
  -z, --button-dismiss TEXT [COMMAND] Run in a terminal and dismiss
  -Z, --button-dismiss-no-terminal TEXT [COMMAND]
                                      Run directly and dismiss
  -T, --timeout MS                    Dismiss after MS (0 keeps the bar open)
  -h, --help                          Show this help message";

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Button {
    pub text: String,
    pub command: Option<String>,
    pub terminal: bool,
    pub dismiss: bool,
}

pub(super) struct Options {
    pub text: String,
    pub font: String,
    pub output: Option<String>,
    pub layer: Layer,
    pub anchor: Anchor,
    pub buttons: Vec<Button>,
    pub timeout: Option<Duration>,
    pub palette: [u32; 5],
}

impl Options {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Option<Self>, String> {
        Self::parse_with_stdin(args, io::stdin())
    }

    fn parse_with_stdin(
        args: impl IntoIterator<Item = String>,
        mut stdin: impl Read,
    ) -> Result<Option<Self>, String> {
        let mut options = Self {
            text: String::new(),
            font: "monospace 13".into(),
            output: None,
            layer: Layer::Top,
            anchor: Anchor::TOP | Anchor::LEFT | Anchor::RIGHT,
            buttons: Vec::new(),
            timeout: None,
            palette: [0x201b14, 0xe1d1b6, 0x3a332a, 0xef2929, 0xef2929],
        };
        let mut dismiss = "X".to_owned();
        let mut detailed = false;
        let mut args = args.into_iter().peekable();
        while let Some(arg) = args.next() {
            let (flag, inline_value) = if arg.starts_with("--") {
                arg.split_once('=')
                    .map_or((arg.as_str(), None), |(flag, value)| (flag, Some(value)))
            } else if arg.len() > 2
                && arg.starts_with('-')
                && arg.as_bytes()[1].is_ascii_alphabetic()
            {
                (&arg[..2], Some(&arg[2..]))
            } else {
                (arg.as_str(), None)
            };
            let reject_value = || {
                if inline_value.is_some() {
                    Err(format!("{flag} does not take a value"))
                } else {
                    Ok(())
                }
            };
            let mut value = || {
                inline_value
                    .map(str::to_owned)
                    .or_else(|| args.next())
                    .ok_or_else(|| format!("{flag} requires a value"))
            };
            match flag {
                "-h" | "--help" => {
                    reject_value()?;
                    return Ok(None);
                }
                "-m" | "--message" => options.text = value()?,
                "-l" | "--detailed-message" => {
                    reject_value()?;
                    detailed = true;
                }
                "-f" | "--font" => options.font = value()?,
                "-s" | "--dismiss-button" => dismiss = value()?,
                "-o" | "--output" => options.output = Some(value()?),
                "-e" | "--edge" => {
                    let edge = match value()?.as_str() {
                        "top" => Anchor::TOP,
                        "bottom" => Anchor::BOTTOM,
                        edge => return Err(format!("unknown edge {edge}")),
                    };
                    options.anchor = edge | Anchor::LEFT | Anchor::RIGHT;
                }
                "-y" | "--layer" => {
                    options.layer = match value()?.as_str() {
                        "overlay" => Layer::Overlay,
                        "top" => Layer::Top,
                        "bottom" => Layer::Bottom,
                        layer => return Err(format!("unknown layer {layer}")),
                    };
                }
                "-t" | "--type" => {
                    options.palette = match value()?.as_str() {
                        "warning" => [0xffa800, 0x000000, 0xffc100, 0xab7100, 0xab7100],
                        "info" => [0x323232, 0xffffff, 0x333333, 0x222222, 0x444444],
                        "error" => [0x201b14, 0xe1d1b6, 0x3a332a, 0xef2929, 0xef2929],
                        severity => return Err(format!("unknown notification type {severity}")),
                    };
                }
                "-T" | "--timeout" => {
                    let duration: u64 = value()?
                        .parse()
                        .map_err(|_| "invalid timeout in milliseconds")?;
                    options.timeout = (duration != 0).then(|| Duration::from_millis(duration));
                }
                "-b"
                | "--button"
                | "-B"
                | "--button-no-terminal"
                | "-z"
                | "--button-dismiss"
                | "-Z"
                | "--button-dismiss-no-terminal" => {
                    let text = value()?;
                    let command = args
                        .next_if(|arg| !arg.starts_with('-'))
                        .filter(|cmd| !cmd.is_empty());
                    let terminal = matches!(flag, "-b" | "--button" | "-z" | "--button-dismiss");
                    let dismiss = command.is_none()
                        || matches!(
                            flag,
                            "-z" | "--button-dismiss" | "-Z" | "--button-dismiss-no-terminal"
                        );
                    options.buttons.push(Button {
                        text,
                        command,
                        terminal,
                        dismiss,
                    });
                }
                "" => return Err("unexpected empty argument".into()),
                flag => return Err(format!("unknown option {flag}")),
            }
        }
        if detailed {
            let mut details = String::new();
            stdin
                .read_to_string(&mut details)
                .map_err(|err| err.to_string())?;
            let details = details.trim_end_matches(['\n', '\r', ' ', '\t']);
            if !details.is_empty() {
                if !options.text.is_empty() {
                    options.text.push('\n');
                }
                options.text.push_str(details);
            }
        }
        let trimmed_len = options.text.trim_end_matches(['\n', '\r', ' ', '\t']).len();
        options.text.truncate(trimmed_len);
        let line_count = options.text.split('\n').count();
        if line_count > 4 {
            options.text = options
                .text
                .split('\n')
                .take(3)
                .collect::<Vec<_>>()
                .join("\n");
            options
                .text
                .push_str(&format!("\n… (+{} more)", line_count - 3));
        }
        if !dismiss.is_empty() {
            options.buttons.push(Button {
                text: dismiss,
                command: None,
                terminal: false,
                dismiss: true,
            });
        }
        Ok(Some(options))
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn parse(args: &[&str]) -> Result<Option<Options>, String> {
        parse_with_stdin(args, "")
    }

    fn parse_with_stdin(args: &[&str], stdin: &str) -> Result<Option<Options>, String> {
        Options::parse_with_stdin(
            args.iter().map(|arg| (*arg).to_owned()),
            Cursor::new(stdin.as_bytes()),
        )
    }

    fn parse_some(args: &[&str]) -> Options {
        parse(args)
            .expect("expected valid options")
            .expect("expected parsed options rather than help")
    }

    fn parse_err(args: &[&str]) -> String {
        match parse(args) {
            Err(err) => err,
            Ok(_) => panic!("expected parse error for {args:?}"),
        }
    }

    #[test]
    fn defaults_and_help_forms_match_cli_spec() {
        let defaults = parse_some(&[]);
        assert_eq!(defaults.text, "");
        assert_eq!(defaults.font, "monospace 13");
        assert_eq!(defaults.output, None);
        assert!(matches!(defaults.layer, Layer::Top));
        assert_eq!(
            defaults.anchor.bits(),
            (Anchor::TOP | Anchor::LEFT | Anchor::RIGHT).bits()
        );
        assert_eq!(defaults.timeout, None);
        assert_eq!(
            defaults.palette,
            [0x201b14, 0xe1d1b6, 0x3a332a, 0xef2929, 0xef2929]
        );
        assert_eq!(
            defaults.buttons,
            vec![Button {
                text: "X".into(),
                command: None,
                terminal: false,
                dismiss: true,
            }]
        );

        assert!(parse(&["-h"]).unwrap().is_none());
        assert!(parse(&["--help"]).unwrap().is_none());
        assert!(parse(&["-l", "-h"]).unwrap().is_none());
        assert!(parse(&["-m", "hi", "--help"]).unwrap().is_none());
        for flag in [
            "--message",
            "--detailed-message",
            "--type",
            "--edge",
            "--layer",
            "--output",
            "--font",
            "--dismiss-button",
            "--button",
            "--button-no-terminal",
            "--button-dismiss",
            "--button-dismiss-no-terminal",
            "--timeout",
            "--help",
        ] {
            assert!(HELP.contains(flag), "HELP missing {flag}");
        }
    }

    #[test]
    fn short_long_and_inline_forms_parse_equivalently() {
        let short = parse_some(&[
            "-m",
            "Config error",
            "-t",
            "warning",
            "-e",
            "bottom",
            "-y",
            "overlay",
            "-o",
            "DP-1",
            "-f",
            "sans 11",
            "-s",
            "Close",
            "-T",
            "2500",
        ]);
        let short_attached = parse_some(&[
            "-mConfig error",
            "-twarning",
            "-ebottom",
            "-yoverlay",
            "-oDP-1",
            "-fsans 11",
            "-sClose",
            "-T2500",
        ]);
        let long_separate = parse_some(&[
            "--message",
            "Config error",
            "--type",
            "warning",
            "--edge",
            "bottom",
            "--layer",
            "overlay",
            "--output",
            "DP-1",
            "--font",
            "sans 11",
            "--dismiss-button",
            "Close",
            "--timeout",
            "2500",
        ]);
        let long_inline = parse_some(&[
            "--message=Config error",
            "--type=warning",
            "--edge=bottom",
            "--layer=overlay",
            "--output=DP-1",
            "--font=sans 11",
            "--dismiss-button=Close",
            "--timeout=2500",
        ]);

        for parsed in [&short, &short_attached, &long_separate, &long_inline] {
            assert_eq!(parsed.text, "Config error");
            assert_eq!(
                parsed.palette,
                [0xffa800, 0x000000, 0xffc100, 0xab7100, 0xab7100]
            );
            assert_eq!(
                parsed.anchor.bits(),
                (Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT).bits()
            );
            assert!(matches!(parsed.layer, Layer::Overlay));
            assert_eq!(parsed.output.as_deref(), Some("DP-1"));
            assert_eq!(parsed.font, "sans 11");
            assert_eq!(parsed.timeout, Some(Duration::from_millis(2500)));
            assert_eq!(
                parsed.buttons,
                vec![Button {
                    text: "Close".into(),
                    command: None,
                    terminal: false,
                    dismiss: true,
                }]
            );
        }
    }

    #[test]
    fn severity_edge_layer_and_timeout_overrides_work() {
        let info = parse_some(&[
            "-t",
            "warning",
            "--type=info",
            "-e",
            "bottom",
            "--edge=top",
            "-y",
            "overlay",
            "--layer=bottom",
            "-T",
            "500",
            "--timeout=0",
        ]);
        assert_eq!(
            info.palette,
            [0x323232, 0xffffff, 0x333333, 0x222222, 0x444444]
        );
        assert_eq!(
            info.anchor.bits(),
            (Anchor::TOP | Anchor::LEFT | Anchor::RIGHT).bits()
        );
        assert!(matches!(info.layer, Layer::Bottom));
        assert_eq!(info.timeout, None);

        let error = parse_some(&["-t", "info", "-t", "error", "-y", "bottom", "-y", "top"]);
        assert_eq!(
            error.palette,
            [0x201b14, 0xe1d1b6, 0x3a332a, 0xef2929, 0xef2929]
        );
        assert!(matches!(error.layer, Layer::Top));
    }

    #[test]
    fn buttons_preserve_cli_order_and_parse_optional_commands_without_running() {
        let parsed = parse_some(&[
            "-b",
            "Edit",
            "true --dry-run",
            "--button=Check",
            "false -x",
            "-B",
            "Direct",
            "echo -n never-run",
            "-BNoCmd",
            "-z",
            "TermDismiss",
            "true term",
            "--button-dismiss=TermDismissNoCmd",
            "-Z",
            "DirectDismiss",
            "true direct",
            "--button-dismiss-no-terminal",
            "EmptyCmd",
            "",
            "-s",
            "Dismiss",
        ]);
        assert_eq!(
            parsed.buttons,
            vec![
                Button {
                    text: "Edit".into(),
                    command: Some("true --dry-run".into()),
                    terminal: true,
                    dismiss: false,
                },
                Button {
                    text: "Check".into(),
                    command: Some("false -x".into()),
                    terminal: true,
                    dismiss: false,
                },
                Button {
                    text: "Direct".into(),
                    command: Some("echo -n never-run".into()),
                    terminal: false,
                    dismiss: false,
                },
                Button {
                    text: "NoCmd".into(),
                    command: None,
                    terminal: false,
                    dismiss: true,
                },
                Button {
                    text: "TermDismiss".into(),
                    command: Some("true term".into()),
                    terminal: true,
                    dismiss: true,
                },
                Button {
                    text: "TermDismissNoCmd".into(),
                    command: None,
                    terminal: true,
                    dismiss: true,
                },
                Button {
                    text: "DirectDismiss".into(),
                    command: Some("true direct".into()),
                    terminal: false,
                    dismiss: true,
                },
                Button {
                    text: "EmptyCmd".into(),
                    command: None,
                    terminal: false,
                    dismiss: true,
                },
                Button {
                    text: "Dismiss".into(),
                    command: None,
                    terminal: false,
                    dismiss: true,
                },
            ]
        );

        let no_dismiss = parse_some(&["-b", "Ack", "--dismiss-button="]);
        assert_eq!(
            no_dismiss.buttons,
            vec![Button {
                text: "Ack".into(),
                command: None,
                terminal: true,
                dismiss: true,
            }]
        );

        let before_flag = parse_some(&["-b", "Ack", "-s", ""]);
        assert_eq!(
            before_flag.buttons,
            vec![Button {
                text: "Ack".into(),
                command: None,
                terminal: true,
                dismiss: true,
            }]
        );
    }

    #[test]
    fn detailed_message_combines_stdin_trims_trailing_whitespace_and_caps_lines() {
        let four_lines = parse_some(&["-m", "one\ntwo\nthree\nfour\n \t\r"]);
        assert_eq!(four_lines.text, "one\ntwo\nthree\nfour");

        let from_stdin = parse_with_stdin(&["--detailed-message"], "a\nb\nc\nd\r\n")
            .unwrap()
            .unwrap();
        assert_eq!(from_stdin.text, "a\nb\nc\nd");

        let combined =
            parse_with_stdin(&["-m", "Summary", "-l"], "line 1\nline 2\nline 3\nline 4\n")
                .unwrap()
                .unwrap();
        assert_eq!(combined.text, "Summary\nline 1\nline 2\n… (+2 more)");

        let blank_stdin = parse_with_stdin(&["-m", "Only summary", "-l"], "\n  \r\n\t")
            .unwrap()
            .unwrap();
        assert_eq!(blank_stdin.text, "Only summary");
    }

    #[test]
    fn missing_values_and_malformed_arguments_fail_cleanly() {
        for flag in [
            "-m",
            "--message",
            "-t",
            "--type",
            "-e",
            "--edge",
            "-y",
            "--layer",
            "-o",
            "--output",
            "-f",
            "--font",
            "-s",
            "--dismiss-button",
            "-b",
            "--button",
            "-B",
            "--button-no-terminal",
            "-z",
            "--button-dismiss",
            "-Z",
            "--button-dismiss-no-terminal",
            "-T",
            "--timeout",
        ] {
            let err = parse_err(&[flag]);
            assert!(err.contains("requires a value"), "{flag}: {err}");
        }

        for flag in [
            "--help=1",
            "--help=",
            "-h1",
            "--detailed-message=1",
            "--detailed-message=",
            "-l1",
        ] {
            let err = parse_err(&[flag]);
            assert!(err.contains("does not take a value"), "{flag}: {err}");
        }

        assert!(parse_err(&["-t", "warn"]).contains("unknown notification type"));
        assert!(parse_err(&["--type="]).contains("unknown notification type"));
        assert!(parse_err(&["-e", "left"]).contains("unknown edge"));
        assert!(parse_err(&["--edge="]).contains("unknown edge"));
        assert!(parse_err(&["-y", "background"]).contains("unknown layer"));
        assert!(parse_err(&["--layer="]).contains("unknown layer"));
        assert!(parse_err(&["-T", "-1"]).contains("invalid timeout"));
        assert!(parse_err(&["-T", "abc"]).contains("invalid timeout"));
        assert!(parse_err(&["--timeout="]).contains("invalid timeout"));
        assert!(parse_err(&["-T", "99999999999999999999999"]).contains("invalid timeout"));
        assert!(parse_err(&["--unknown"]).contains("unknown option"));
        assert!(parse_err(&["--unknown=val"]).contains("unknown option"));
        assert!(parse_err(&["-x"]).contains("unknown option"));
        assert!(parse_err(&["-xval"]).contains("unknown option"));
        assert!(parse_err(&["-1"]).contains("unknown option"));
        assert!(parse_err(&["-"]).contains("unknown option"));
        assert!(parse_err(&["--"]).contains("unknown option"));
        assert!(parse_err(&["positional"]).contains("unknown option"));
        assert!(parse_err(&[""]).contains("empty argument"));
    }

    #[test]
    fn table_driven_quoting_equals_and_special_values_preserve_literal_args() {
        struct QuotingCase<'a> {
            args: &'a [&'a str],
            text: &'a str,
            output: Option<&'a str>,
            cmd: Option<&'a str>,
        }

        let cases = [
            QuotingCase {
                args: &["-m", "'single' \"double\" \\backslash = keep"],
                text: "'single' \"double\" \\backslash = keep",
                output: None,
                cmd: None,
            },
            QuotingCase {
                args: &["--message=key=val=2"],
                text: "key=val=2",
                output: None,
                cmd: None,
            },
            QuotingCase {
                args: &["-mkey=val=2"],
                text: "key=val=2",
                output: None,
                cmd: None,
            },
            QuotingCase {
                args: &["-m", "-leading-dash"],
                text: "-leading-dash",
                output: None,
                cmd: None,
            },
            QuotingCase {
                args: &["--message=-leading-dash"],
                text: "-leading-dash",
                output: None,
                cmd: None,
            },
            QuotingCase {
                args: &["-m… UTF-8"],
                text: "… UTF-8",
                output: None,
                cmd: None,
            },
            QuotingCase {
                args: &["-o", "HDMI-A=1", "-f", "JetBrains Mono 11"],
                text: "",
                output: Some("HDMI-A=1"),
                cmd: None,
            },
            QuotingCase {
                args: &["-b", "-Edit=", "nvim +12 '/tmp/my \"file\".conf'"],
                text: "",
                output: None,
                cmd: Some("nvim +12 '/tmp/my \"file\".conf'"),
            },
            QuotingCase {
                args: &["--button=Check=1", "sh -c 'echo \"ok\" --flag'"],
                text: "",
                output: None,
                cmd: Some("sh -c 'echo \"ok\" --flag'"),
            },
        ];

        for case in &cases {
            let parsed = parse_some(case.args);
            assert_eq!(parsed.text, case.text, "args={:?}", case.args);
            assert_eq!(
                parsed.output.as_deref(),
                case.output,
                "args={:?}",
                case.args
            );
            assert_eq!(
                parsed.buttons[0].command.as_deref(),
                case.cmd,
                "args={:?}",
                case.args
            );
        }

        // Button followed by a flag does not steal the flag as a command; `-h` short-circuits.
        let flagged_btn = parse_some(&["-b", "Edit", "-m", "Next"]);
        assert_eq!(flagged_btn.text, "Next");
        assert_eq!(
            flagged_btn.buttons[0],
            Button {
                text: "Edit".into(),
                command: None,
                terminal: true,
                dismiss: true,
            }
        );
        assert!(parse(&["-h", "--not-evaluated"]).unwrap().is_none());
    }

    #[test]
    fn table_driven_repeated_switches_keep_last_scalar_and_single_stdin_read() {
        struct RepeatedCase<'a> {
            args: &'a [&'a str],
            text: &'a str,
            output: &'a str,
            font: &'a str,
            second_cmd: Option<&'a str>,
            button_count: usize,
        }

        let cases = [
            RepeatedCase {
                args: &[
                    "-m",
                    "first",
                    "--message=second",
                    "-o",
                    "DP-1",
                    "-o",
                    "eDP-1",
                    "-f",
                    "sans 9",
                    "--font=mono 12",
                ],
                text: "second",
                output: "eDP-1",
                font: "mono 12",
                second_cmd: None,
                button_count: 1,
            },
            RepeatedCase {
                args: &[
                    "-m",
                    "stale",
                    "-m",
                    "",
                    "-o",
                    "DP-1",
                    "--output=HDMI-A-2",
                    "-s",
                    "Hide",
                    "-s",
                    "",
                ],
                text: "",
                output: "HDMI-A-2",
                font: "monospace 13",
                second_cmd: None,
                button_count: 0,
            },
            RepeatedCase {
                args: &[
                    "-s",
                    "",
                    "--dismiss-button=Done",
                    "-T",
                    "1000",
                    "-T",
                    "0",
                    "-T",
                    "250",
                    "-b",
                    "One",
                    "-B",
                    "Two",
                    "cmd2",
                ],
                text: "",
                output: "",
                font: "monospace 13",
                second_cmd: Some("cmd2"),
                button_count: 3,
            },
        ];

        for case in &cases {
            let parsed = parse_some(case.args);
            assert_eq!(parsed.text, case.text, "args={:?}", case.args);
            assert_eq!(
                parsed.output.as_deref().unwrap_or(""),
                case.output,
                "args={:?}",
                case.args
            );
            assert_eq!(parsed.font, case.font, "args={:?}", case.args);
            assert_eq!(
                parsed.buttons.len(),
                case.button_count,
                "args={:?}",
                case.args
            );
            if let Some(cmd) = case.second_cmd {
                assert_eq!(parsed.buttons[1].command.as_deref(), Some(cmd));
            }
        }

        // Repeated `-l` reads stdin once regardless of position relative to `-m`, matching single `-l`.
        let stdin = "line 1\nline 2\n";
        let single_l = parse_with_stdin(&["-m", "Header", "-l"], stdin)
            .unwrap()
            .unwrap();
        let repeated_l = parse_with_stdin(&["-l", "-m", "Header", "--detailed-message"], stdin)
            .unwrap()
            .unwrap();
        assert_eq!(single_l.text, "Header\nline 1\nline 2");
        assert_eq!(repeated_l.text, single_l.text);

        // Clearing message with `-m ""` before `-l` avoids a leading blank line.
        let cleared_before_l =
            parse_with_stdin(&["-m", "old", "--message=", "-l"], "only details\n")
                .unwrap()
                .unwrap();
        assert_eq!(cleared_before_l.text, "only details");
    }

    #[test]
    fn table_driven_invalid_inputs_report_explicit_diagnostics() {
        let cases: &[(&[&str], &str)] = &[
            (&["--=foo"], "unknown option --"),
            (&["--unknown="], "unknown option --unknown"),
            (&["-é"], "unknown option -é"),
            (&["-="], "unknown option -="),
            (&["-m", "ok", ""], "unexpected empty argument"),
            (&["-m", "ok", "extra"], "unknown option extra"),
            (&["-b", "Btn", "cmd", "stray"], "unknown option stray"),
            (&["-T", " 100 "], "invalid timeout"),
            (&["-T", "100ms"], "invalid timeout"),
            (&["-T", "-0"], "invalid timeout"),
            (&["-e", "TOP"], "unknown edge TOP"),
            (&["-t", "ERROR"], "unknown notification type ERROR"),
            (&["-y", "TOP"], "unknown layer TOP"),
            (&["--help=anything"], "--help does not take a value"),
            (&["-lno"], "-l does not take a value"),
        ];

        for (args, expected_substr) in cases {
            let err = parse_err(args);
            assert!(
                err.contains(expected_substr),
                "args={args:?}: expected {expected_substr:?} in {err:?}"
            );
        }
    }
}
