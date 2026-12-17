# boodo

A compact terminal dashboard for macOS and Linux. It shows local time,
the 1-minute load average, the hostname, and receive (↓) and transmit (↑)
speeds on the default network interface.

<img src="docs/screenshot.png" width="336" alt="boodo showing the time, load average, and network speeds on demo.local">

## Usage

Build and run from the repository root with Rust and Cargo installed.

```sh
cargo build --release --locked
./target/release/boodo
```

Use `./target/release/boodo --update-terminal-title` to show the time and load in the
terminal title (e.g. `22:10 1.23`).

Press `q` or `Ctrl+C` to quit.

## License

[MIT](LICENSE)
