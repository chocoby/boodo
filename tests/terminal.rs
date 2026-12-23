use std::{
    fs::File,
    io::{self, Read},
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::process::CommandExt,
    },
    process::Command,
    ptr::null_mut,
    time::{Duration, Instant},
};

const BINARY: &str = env!("CARGO_BIN_EXE_boodo");

#[test]
fn redirected_output() -> io::Result<()> {
    let result = Command::new(BINARY).output()?;
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    for option in ["--help", "--version"] {
        let result = Command::new(BINARY).arg(option).output()?;
        assert!(result.status.success());
        assert!(!result.stdout.is_empty());
    }
    Ok(())
}

fn terminal_flags(tty: &File) -> libc::tcflag_t {
    // SAFETY: tcgetattr fills the termios buffer for this open terminal.
    unsafe {
        let mut settings = std::mem::zeroed();
        assert_eq!(libc::tcgetattr(tty.as_raw_fd(), &mut settings), 0);
        settings.c_lflag & (libc::ECHO | libc::ICANON | libc::ISIG)
    }
}

#[test]
fn sigterm_restores_terminal() -> io::Result<()> {
    let (mut master, mut slave) = (-1, -1);
    let mut size = libc::winsize {
        ws_row: 12,
        ws_col: 50,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: openpty returns two new descriptors, each owned by one File.
    let (mut master, slave) = unsafe {
        if libc::openpty(
            &mut master,
            &mut slave,
            null_mut(),
            null_mut(),
            &raw mut size,
        ) != 0
        {
            return Err(io::Error::last_os_error());
        }
        (File::from_raw_fd(master), File::from_raw_fd(slave))
    };
    let original = terminal_flags(&slave);
    let mut command = Command::new(BINARY);
    command.stdin(slave.try_clone()?).stdout(slave.try_clone()?);
    // SAFETY: master is open. The child calls only async-signal-safe setsid before exec.
    unsafe {
        assert_eq!(
            libc::fcntl(master.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK),
            0
        );
        command.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let mut child = command.spawn()?;
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut output = Vec::new();
    let mut sent = false;
    loop {
        let status = child.try_wait()?;
        if let Err(e) = master.read_to_end(&mut output)
            && e.kind() != io::ErrorKind::WouldBlock
        {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e);
        }
        if let Some(status) = status {
            assert!(status.success() && sent);
            break;
        }
        if !sent && output.windows(8).any(|w| w == b"\x1b[?1049h") {
            // SAFETY: the child has not been reaped, so its PID cannot be reused.
            assert_eq!(unsafe { libc::kill(child.id() as _, libc::SIGTERM) }, 0);
            sent = true;
        }
        if Instant::now() >= deadline {
            child.kill()?;
            child.wait()?;
            panic!("timed out waiting for terminal shutdown");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(terminal_flags(&slave), original);
    assert!(output.windows(8).any(|w| w == b"\x1b[?1049l"));
    Ok(())
}
