#![forbid(unsafe_code)]

use std::{
    env,
    ffi::{OsStr, OsString},
    io::{self, BufRead, BufReader, Read, Write},
    os::unix::{ffi::OsStrExt, net::UnixStream},
    process::ExitCode,
};

use mango_core::ipc::MAX_REPLY_BYTES;

const USAGE: &str = "Usage: mmsg <command> [args...]";
const SHORT_USAGE: &str = "Usage: mmsg <command> [args...]\n  get <type> ...      one-shot request\n  dispatch <func> ... invoke a compositor function\n  watch <type> ...    persistent stream";
const HELP: &str = r#"
One-shot queries (get):
  get version                              Show compositor version
  get cursorpos                            Show pointer position + monitor
  get keymode                              Show current keymode
  get keyboardlayout                       Show current keyboard layout
  get last_open_surface [monitor]          Show last open surface (default focused monitor)
  get monitor <name>                       Show monitor details
  get focusing-client                      Show focused client details
  get client <id>                          Show client details by ID
  get tag <monitor> <index>                Show tag details (1-based index)
  get all-clients                          List all clients
  get all-monitors                         List all monitors
  get all-devices                          List physical input devices
  get all-layers                           List all open layer surfaces
  get all-tags                             List all tags (all monitors)
  get layouts                              List all available layouts
  get tags <monitor>                       List tags for a monitor
  dispatch <func>[,arg...] [client,<id>]   Call a compositor function
     <func> and arguments are separated by commas.
     Add 'client,<id>' at the end to target a specific client.
     Examples:
       dispatch togglefloating
       dispatch movewin,10,100
       dispatch movewin,10,100 client,4

Persistent streams (watch):
  watch monitor <name>                     Stream monitor changes
  watch focusing-client                    Stream focused client changes
  watch client <id>                        Stream client changes
  watch tags <monitor>                     Stream tag changes for a monitor
  watch all-monitors                       Stream all monitors changes
  watch all-tags                           Stream all tags changes
  watch all-clients                        Stream all clients changes
  watch all-devices                        Stream the last input device that triggered an event
  watch keymode                            Stream keymode changes
  watch keyboardlayout                     Stream keyboard layout changes
  watch last_open_surface [monitor]        Stream last open surface changes

Environment:
  MANGO_INSTANCE_SIGNATURE  IPC socket path (set by the compositor)

Run 'mmsg --help', '-h' or 'help' to see this message."#;

// Mango's C client allows 4096 bytes including the final NUL in its buffer.
const MAX_REQUEST_BYTES: usize = 4095;

fn request_bytes(first: &OsStr, args: impl IntoIterator<Item = OsString>) -> io::Result<Vec<u8>> {
    let mut request = Vec::new();
    for (index, argument) in std::iter::once(first.to_owned()).chain(args).enumerate() {
        let argument = argument.as_bytes();
        if argument.contains(&b'\n') {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "an argument contains a newline",
            ));
        }
        let separator = usize::from(index != 0);
        let remaining = MAX_REQUEST_BYTES - 1 - request.len();
        if separator > remaining || argument.len() > remaining - separator {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "command too long",
            ));
        }
        if separator != 0 {
            request.push(b' ');
        }
        request.extend_from_slice(argument);
    }
    request.push(b'\n');
    Ok(request)
}

fn exchange(mut socket: UnixStream, request: &[u8], output: impl Write) -> io::Result<()> {
    socket.write_all(request)?;
    copy_replies(BufReader::new(socket), output)
}

/// Writes `bytes` and flushes `output`, returning `Ok(false)` when the reader closed the pipe.
fn write_flushed(output: &mut impl Write, bytes: &[u8]) -> io::Result<bool> {
    match output.write_all(bytes).and_then(|()| output.flush()) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(false),
        Err(error) => Err(error),
    }
}

/// Writes the full CLI usage summary to `output`, ignoring closed-pipe readers.
fn write_help(mut output: impl Write) -> io::Result<()> {
    let text = format!("{USAGE}\n{HELP}\n");
    let _ = write_flushed(&mut output, text.as_bytes())?;
    Ok(())
}

fn copy_replies(mut input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    let mut line = Vec::new();
    loop {
        line.clear();
        match input
            .by_ref()
            .take(MAX_REPLY_BYTES as u64 + 1)
            .read_until(b'\n', &mut line)?
        {
            0 => return Ok(()),
            len if len > MAX_REPLY_BYTES => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "IPC reply too long",
                ));
            }
            _ => {}
        }
        if !write_flushed(&mut output, &line)? {
            return Ok(());
        }
    }
}

/// Executes one CLI invocation against `args`, `MANGO_INSTANCE_SIGNATURE`, and `output`.
fn run_with(
    args: impl IntoIterator<Item = OsString>,
    socket_path: Option<OsString>,
    output: impl Write,
) -> io::Result<()> {
    let mut args = args.into_iter();
    let Some(first) = args.next() else {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, SHORT_USAGE));
    };
    if matches!(first.to_str(), Some("--help" | "-h" | "help")) {
        return write_help(output);
    }

    let socket_path = socket_path.filter(|path| !path.is_empty()).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "MANGO_INSTANCE_SIGNATURE is not set. Did you run 'mmsg' in mango?",
        )
    })?;
    let request = request_bytes(&first, args)?;
    let socket = UnixStream::connect(&socket_path).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("connecting to {socket_path:?}: {error}"),
        )
    })?;
    exchange(socket, &request, output)
}

fn run() -> io::Result<()> {
    run_with(
        env::args_os().skip(1),
        env::var_os("MANGO_INSTANCE_SIGNATURE"),
        io::stdout().lock(),
    )
}

/// Maps a CLI result to its process exit status, reporting errors to stderr.
fn exit_code(result: io::Result<()>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("mmsg: {error}");
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    exit_code(run())
}

#[cfg(test)]
mod tests {
    use std::{
        ffi::{OsStr, OsString},
        io::{self, BufRead, BufReader, Cursor, Read, Write},
        os::unix::{
            ffi::OsStrExt,
            net::{UnixListener, UnixStream},
        },
        process::ExitCode,
        sync::mpsc,
        thread,
        time::Duration,
    };

    use super::{
        MAX_REPLY_BYTES, MAX_REQUEST_BYTES, USAGE, copy_replies, exchange, exit_code,
        request_bytes, run_with, write_help,
    };

    fn os_args(items: &[&str]) -> Vec<OsString> {
        items.iter().map(OsString::from).collect()
    }

    struct ChannelWriter {
        buf: Vec<u8>,
        tx: mpsc::Sender<Vec<u8>>,
    }

    impl Write for ChannelWriter {
        fn write(&mut self, data: &[u8]) -> io::Result<usize> {
            self.buf.extend_from_slice(data);
            Ok(data.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            if !self.buf.is_empty() {
                let frame = std::mem::take(&mut self.buf);
                self.tx
                    .send(frame)
                    .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "reader closed"))?;
            }
            Ok(())
        }
    }

    struct BrokenPipeWriter;

    impl Write for BrokenPipeWriter {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::new(io::ErrorKind::BrokenPipe, "pipe closed"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    struct FailingReader {
        initial: Cursor<Vec<u8>>,
    }

    impl Read for FailingReader {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let read = self.initial.read(buf)?;
            if read == 0 {
                return Err(io::Error::new(
                    io::ErrorKind::ConnectionReset,
                    "peer reset connection",
                ));
            }
            Ok(read)
        }
    }

    #[test]
    fn keeps_mango_dispatch_arguments_on_one_line() {
        let command = request_bytes(
            OsStr::new("dispatch"),
            ["movewin,10,100".into(), "client,4".into()],
        )
        .unwrap();

        assert_eq!(command, b"dispatch movewin,10,100 client,4\n");
    }

    #[test]
    fn rejects_multiline_and_oversized_commands() {
        assert!(request_bytes(OsStr::new("get"), ["version\nget layouts".into()]).is_err());
        let limit = "x".repeat(MAX_REQUEST_BYTES - 1);
        assert_eq!(
            request_bytes(OsStr::new(&limit), []).unwrap().len(),
            MAX_REQUEST_BYTES
        );
        assert!(request_bytes(OsStr::new(&limit), ["next".into()]).is_err());
    }

    #[test]
    fn reply_limit_applies_to_each_frame_and_rejects_an_oversized_reply() {
        let mut frame = vec![b'a'; MAX_REPLY_BYTES];
        *frame.last_mut().unwrap() = b'\n';
        let mut output = Vec::new();
        copy_replies(Cursor::new([&frame[..], &frame[..]].concat()), &mut output).unwrap();
        assert_eq!(output.len(), 2 * MAX_REPLY_BYTES);

        let oversized = vec![b'a'; MAX_REPLY_BYTES + 1];
        output.clear();
        let error = copy_replies(Cursor::new(oversized), &mut output).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
        assert!(output.is_empty());
    }

    #[test]
    fn returns_each_watch_frame_and_keeps_the_final_reply() {
        let (client, server) = UnixStream::pair().unwrap();
        let worker = thread::spawn(move || {
            let mut server = BufReader::new(server);
            let mut command = String::new();
            server.read_line(&mut command).unwrap();
            assert_eq!(command, "watch all-tags\n");
            server.get_mut().write_all(b"{\"update\":1}\n").unwrap();
            server
                .get_mut()
                .write_all(b"{\"update\":2}\n{\"end\":true}")
                .unwrap();
        });

        let mut output = Vec::new();
        exchange(client, b"watch all-tags\n", &mut output).unwrap();
        worker.join().unwrap();
        assert_eq!(output, b"{\"update\":1}\n{\"update\":2}\n{\"end\":true}");
    }

    #[test]
    fn help_flags_print_usage_without_socket_and_succeed() {
        for args in [
            vec!["--help"],
            vec!["-h"],
            vec!["help"],
            vec!["--help", "ignored"],
        ] {
            let mut output = Vec::new();
            let result = run_with(os_args(&args), None, &mut output);
            assert!(result.is_ok(), "unexpected error for {args:?}: {result:?}");
            assert_eq!(exit_code(result), ExitCode::SUCCESS);
            let text = String::from_utf8(output).unwrap();
            assert!(text.starts_with(USAGE), "{text}");
            assert!(text.contains("get version"), "{text}");
            assert!(
                text.contains("dispatch <func>[,arg...] [client,<id>]"),
                "{text}"
            );
            assert!(text.contains("watch all-tags"), "{text}");
            assert!(text.contains("MANGO_INSTANCE_SIGNATURE"), "{text}");
            assert!(!text.contains("beginning or end"), "{text}");
        }

        assert!(write_help(BrokenPipeWriter).is_ok());
    }

    #[test]
    fn missing_args_and_invalid_env_or_socket_fail_with_expected_errors() {
        let mut output = Vec::new();
        let missing = run_with(Vec::new(), Some(OsString::from("/tmp/unused")), &mut output);
        let missing_args = missing.unwrap_err();
        assert_eq!(missing_args.kind(), io::ErrorKind::InvalidInput);
        assert!(missing_args.to_string().contains(USAGE));
        assert!(missing_args.to_string().contains("get <type>"));
        assert_eq!(exit_code(Err(missing_args)), ExitCode::FAILURE);
        assert!(output.is_empty());

        let unset_env = run_with(os_args(&["get", "version"]), None, &mut output).unwrap_err();
        assert_eq!(unset_env.kind(), io::ErrorKind::NotFound);
        assert_eq!(exit_code(Err(unset_env)), ExitCode::FAILURE);

        let empty = run_with(
            os_args(&["get", "version"]),
            Some(OsString::from("")),
            &mut output,
        );
        let empty_env = empty.unwrap_err();
        assert_eq!(empty_env.kind(), io::ErrorKind::NotFound);

        let dir = tempfile::tempdir().unwrap();
        let missing_socket = dir.path().join("missing.sock").into_os_string();
        let bad = run_with(
            os_args(&["get", "bad\ncmd"]),
            Some(missing_socket.clone()),
            &mut output,
        );
        let bad_cmd = bad.unwrap_err();
        assert_eq!(bad_cmd.kind(), io::ErrorKind::InvalidInput);

        let missing = run_with(
            os_args(&["get", "version"]),
            Some(missing_socket),
            &mut output,
        );
        let no_socket = missing.unwrap_err();
        assert_eq!(no_socket.kind(), io::ErrorKind::NotFound);
        assert_eq!(exit_code(Err(no_socket)), ExitCode::FAILURE);
    }

    #[test]
    fn joins_multi_arg_commands_and_preserves_request_bound_and_raw_bytes() {
        assert_eq!(
            request_bytes(OsStr::new("get"), os_args(&["tag", "DP-1", "1"])).unwrap(),
            b"get tag DP-1 1\n"
        );
        assert_eq!(
            request_bytes(
                OsStr::new("dispatch"),
                os_args(&["spawn,foot", "-e", "htop"])
            )
            .unwrap(),
            b"dispatch spawn,foot -e htop\n"
        );
        assert_eq!(
            request_bytes(
                OsStr::new("get"),
                vec![
                    OsStr::new("monitor").to_owned(),
                    OsStr::from_bytes(b"DP-\xff").to_owned()
                ],
            )
            .unwrap(),
            b"get monitor DP-\xff\n"
        );

        let exact_pad = "x".repeat(MAX_REQUEST_BYTES - 5);
        let at_limit = request_bytes(OsStr::new("get"), vec![OsString::from(&exact_pad)]).unwrap();
        assert_eq!(at_limit.len(), MAX_REQUEST_BYTES);
        assert!(
            request_bytes(
                OsStr::new("get"),
                vec![OsString::from(&exact_pad), OsString::from("")],
            )
            .is_err()
        );
        assert!(request_bytes(OsStr::new("bad\nfirst"), []).is_err());
    }

    #[test]
    fn unix_stream_success_forwards_one_shot_and_server_error_replies() {
        for (request, reply) in [
            (
                &b"get version\n"[..],
                &b"{\"version\":\"0.1.0-alpha.1\"}\n"[..],
            ),
            (
                &b"dispatch not_a_command\n"[..],
                &b"{\"error\":\"unknown function\"}\n"[..],
            ),
        ] {
            let (client, server) = UnixStream::pair().unwrap();
            let expected_request = request.to_vec();
            let worker = thread::spawn(move || {
                let mut server = BufReader::new(server);
                let mut line = Vec::new();
                server.read_until(b'\n', &mut line).unwrap();
                assert_eq!(line, expected_request);
                server.get_mut().write_all(reply).unwrap();
                server.get_mut().flush().unwrap();
            });

            let mut output = Vec::new();
            let result = exchange(client, request, &mut output);
            worker.join().unwrap();
            assert!(result.is_ok(), "{result:?}");
            assert_eq!(exit_code(result), ExitCode::SUCCESS);
            assert_eq!(output, reply);
        }
    }

    #[test]
    fn unix_stream_delayed_watch_flushes_immediately_and_handles_broken_pipe() {
        let (client, server) = UnixStream::pair().unwrap();
        let (tx, rx) = mpsc::channel();
        let client_thread = thread::spawn(move || {
            let writer = ChannelWriter {
                buf: Vec::new(),
                tx,
            };
            exchange(client, b"watch all-tags\n", writer)
        });

        let mut server = BufReader::new(server);
        let mut command = String::new();
        server.read_line(&mut command).unwrap();
        assert_eq!(command, "watch all-tags\n");

        server.get_mut().write_all(b"{\"update\":1}\n").unwrap();
        server.get_mut().flush().unwrap();
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            b"{\"update\":1}\n"
        );

        thread::sleep(Duration::from_millis(20));
        server.get_mut().write_all(b"{\"update\":2}\n").unwrap();
        server.get_mut().flush().unwrap();
        drop(server);

        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            b"{\"update\":2}\n"
        );
        assert_eq!(exit_code(client_thread.join().unwrap()), ExitCode::SUCCESS);

        let (client, server) = UnixStream::pair().unwrap();
        let (tx, rx) = mpsc::channel();
        let client_thread = thread::spawn(move || {
            let writer = ChannelWriter {
                buf: Vec::new(),
                tx,
            };
            exchange(client, b"watch keymode\n", writer)
        });

        let mut server = BufReader::new(server);
        let mut command = String::new();
        server.read_line(&mut command).unwrap();
        assert_eq!(command, "watch keymode\n");
        server
            .get_mut()
            .write_all(b"{\"keymode\":\"default\"}\n")
            .unwrap();
        server.get_mut().flush().unwrap();
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            b"{\"keymode\":\"default\"}\n"
        );
        drop(rx);

        let _ = server.get_mut().write_all(b"{\"keymode\":\"resize\"}\n");
        drop(server);
        assert_eq!(exit_code(client_thread.join().unwrap()), ExitCode::SUCCESS);
    }

    #[test]
    fn unix_stream_disconnect_handles_clean_eof_and_read_error() {
        let (client, server) = UnixStream::pair().unwrap();
        let worker = thread::spawn(move || {
            let mut server = BufReader::new(server);
            let mut command = String::new();
            server.read_line(&mut command).unwrap();
            assert_eq!(command, "watch monitor DP-9\n");
        });

        let mut output = Vec::new();
        let result = exchange(client, b"watch monitor DP-9\n", &mut output);
        worker.join().unwrap();
        assert_eq!(exit_code(result), ExitCode::SUCCESS);
        assert!(output.is_empty());

        let mut partial_output = Vec::new();
        let failing = FailingReader {
            initial: Cursor::new(b"{\"update\":1}\n".to_vec()),
        };
        let error = copy_replies(BufReader::new(failing), &mut partial_output).unwrap_err();
        assert_eq!(partial_output, b"{\"update\":1}\n");
        assert_eq!(error.kind(), io::ErrorKind::ConnectionReset);
        assert_eq!(exit_code(Err(error)), ExitCode::FAILURE);
    }

    #[test]
    fn unix_stream_rejects_malformed_oversized_frames_and_keeps_prior_frames() {
        let (client, server) = UnixStream::pair().unwrap();
        let worker = thread::spawn(move || {
            let mut server = BufReader::new(server);
            let mut command = String::new();
            server.read_line(&mut command).unwrap();
            let mut oversized = vec![b'x'; MAX_REPLY_BYTES + 1];
            *oversized.last_mut().unwrap() = b'\n';
            let _ = server.get_mut().write_all(&oversized);
        });
        let mut output = Vec::new();
        let error = exchange(client, b"get all-clients\n", &mut output).unwrap_err();
        worker.join().unwrap();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert_eq!(exit_code(Err(error)), ExitCode::FAILURE);
        assert!(output.is_empty());

        let (client, server) = UnixStream::pair().unwrap();
        let worker = thread::spawn(move || {
            let mut server = BufReader::new(server);
            let mut command = String::new();
            server.read_line(&mut command).unwrap();
            let _ = server.get_mut().write_all(b"{\"ok\":true}\n");
            let oversized = vec![b'y'; MAX_REPLY_BYTES + 1];
            let _ = server.get_mut().write_all(&oversized);
        });
        let mut output = Vec::new();
        let error = exchange(client, b"watch all-clients\n", &mut output).unwrap_err();
        worker.join().unwrap();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert_eq!(output, b"{\"ok\":true}\n");

        let (client, server) = UnixStream::pair().unwrap();
        let worker = thread::spawn(move || {
            let mut server = BufReader::new(server);
            let mut command = String::new();
            server.read_line(&mut command).unwrap();
            let exact = vec![b'z'; MAX_REPLY_BYTES];
            server.get_mut().write_all(&exact).unwrap();
        });
        let mut output = Vec::new();
        let result = exchange(client, b"get version\n", &mut output);
        worker.join().unwrap();
        assert_eq!(exit_code(result), ExitCode::SUCCESS);
        assert_eq!(output.len(), MAX_REPLY_BYTES);
    }

    #[test]
    fn request_joining_preserves_malformed_selectors_missing_args_commas_and_empty_values() {
        let cases: &[(&[&str], &[u8])] = &[
            (&[""], b"\n"),
            (&["get"], b"get\n"),
            (&["watch"], b"watch\n"),
            (&["dispatch"], b"dispatch\n"),
            (&["get", ""], b"get \n"),
            (&["get", "monitor"], b"get monitor\n"),
            (&["get", "monitor", ""], b"get monitor \n"),
            (
                &["get", "monitor", "DP-1", "extra"],
                b"get monitor DP-1 extra\n",
            ),
            (&["get", "client", "notanumber"], b"get client notanumber\n"),
            (&["get", "tag", "DP-1"], b"get tag DP-1\n"),
            (&["get", "tag", "DP-1", "0"], b"get tag DP-1 0\n"),
            (&["get", "tag", "", "1"], b"get tag  1\n"),
            (&["watch", "version"], b"watch version\n"),
            (&["dispatch", ""], b"dispatch \n"),
            (&["dispatch", "", ""], b"dispatch  \n"),
            (&["dispatch", ","], b"dispatch ,\n"),
            (&["dispatch", "foo,,bar,"], b"dispatch foo,,bar,\n"),
            (&["dispatch", "movewin,+10,"], b"dispatch movewin,+10,\n"),
            (
                &["dispatch", "setoption,key,"],
                b"dispatch setoption,key,\n",
            ),
            (
                &["dispatch", "setoption,circle_layout,tile,scroller,monocle"],
                b"dispatch setoption,circle_layout,tile,scroller,monocle\n",
            ),
            (
                &["dispatch", "movewin,10,100", "client,"],
                b"dispatch movewin,10,100 client,\n",
            ),
            (
                &["dispatch", "movewin,10,100", "client,abc"],
                b"dispatch movewin,10,100 client,abc\n",
            ),
            (&["--unknown", "-v"], b"--unknown -v\n"),
            (&["get", "--help"], b"get --help\n"),
            (&["dispatch", "-h"], b"dispatch -h\n"),
        ];

        for (args, expected) in cases {
            let mut iter = args.iter().map(OsString::from);
            let first = iter.next().unwrap();
            let actual = request_bytes(&first, iter).unwrap();
            assert_eq!(actual, *expected, "mismatch for {args:?}");
        }

        // Exact multi-arg wire bound (MAX_REQUEST_BYTES = 4095 including space and '\n').
        let tail = "y".repeat(MAX_REQUEST_BYTES - "dispatch ".len() - 1);
        let at_limit = request_bytes(OsStr::new("dispatch"), vec![OsString::from(&tail)]).unwrap();
        assert_eq!(at_limit.len(), MAX_REQUEST_BYTES);
        assert!(
            request_bytes(
                OsStr::new("dispatch"),
                vec![OsString::from(&tail), OsString::from("")],
            )
            .is_err()
        );
    }

    #[test]
    fn run_with_forwards_non_initial_help_and_malformed_requests_preserving_response_status() {
        let dir = tempfile::tempdir().unwrap();
        let sock_path = dir.path().join("mango-ipc.sock");
        let listener = UnixListener::bind(&sock_path).unwrap();

        let cases: &[(&[&str], &[u8], &[u8])] = &[
            (
                &["--version"],
                b"--version\n",
                b"{\"error\":\"unknown command\"}\n",
            ),
            (
                &["get", "--help"],
                b"get --help\n",
                b"{\"error\":\"unknown command\"}\n",
            ),
            (
                &["get", "monitor"],
                b"get monitor\n",
                b"{\"error\":\"unknown command\"}\n",
            ),
            (
                &["get", "client", "abc"],
                b"get client abc\n",
                b"{\"error\":\"client not found\"}\n",
            ),
            (
                &["get", "tag", "", "0"],
                b"get tag  0\n",
                b"{\"error\":\"invalid monitor or tag index\"}\n",
            ),
            (
                &["dispatch", ","],
                b"dispatch ,\n",
                b"{\"error\":\"unknown function\"}\n",
            ),
            (
                &["dispatch", "foo,,bar,"],
                b"dispatch foo,,bar,\n",
                b"{\"error\":\"unknown function\"}\n",
            ),
            (
                &["dispatch", ""],
                b"dispatch \n",
                b"{\"error\":\"unknown function\"}\n",
            ),
            (
                &["dispatch", "movewin,10,100", "client,4"],
                b"dispatch movewin,10,100 client,4\n",
                b"{\"success\":true}\n",
            ),
        ];

        let expected_requests: Vec<(Vec<u8>, Vec<u8>)> = cases
            .iter()
            .map(|(_, req, resp)| (req.to_vec(), resp.to_vec()))
            .collect();
        let server = thread::spawn(move || {
            for (expected_req, resp) in expected_requests {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = Vec::new();
                reader.read_until(b'\n', &mut line).unwrap();
                assert_eq!(line, expected_req);
                stream.write_all(&resp).unwrap();
                stream.flush().unwrap();
            }
        });

        for (args, _, expected_resp) in cases {
            let mut output = Vec::new();
            let result = run_with(
                os_args(args),
                Some(sock_path.as_os_str().to_owned()),
                &mut output,
            );
            assert_eq!(exit_code(result), ExitCode::SUCCESS, "failed for {args:?}");
            assert_eq!(output, *expected_resp, "response mismatch for {args:?}");
        }
        server.join().unwrap();

        let non_socket = dir.path().join("not-a-socket");
        std::fs::write(&non_socket, b"x").unwrap();
        let mut output = Vec::new();
        let err = run_with(
            os_args(&["get", "version"]),
            Some(non_socket.into_os_string()),
            &mut output,
        );
        assert_eq!(exit_code(err), ExitCode::FAILURE);
        assert!(output.is_empty());
    }
}
