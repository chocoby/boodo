# boodo

A compact terminal dashboard for macOS and Linux. It shows local time,
the 1-minute load average, available memory, the hostname, and network speeds
on the default interface. A sparkline below the load average shows recent
changes when the terminal is at least 9 rows tall and at least two valid
samples fit on screen.

The name "boodo" comes from ボード (bōdo), the Japanese word for "board".

<img src="docs/screenshot.png" width="336" alt="boodo showing the time, load average and its sparkline, available memory, and network speeds on demo.local">

## Install

Download the archive for your system from the [latest GitHub release](https://github.com/chocoby/boodo/releases/latest).

Extract the archive and move the `boodo` binary to a directory on your `PATH`,
such as `~/.local/bin`.

## Usage

```sh
boodo
```

Use `boodo --update-terminal-title` to show the time and load in the terminal
title (e.g. `22:10 1.23`).

Press `q` or `Ctrl+C` to quit.

## Development

Install [mise](https://mise.jdx.dev/), then run `mise install` from the
repository root to install the Rust toolchain specified in `mise.toml`.

```sh
mise install
```

### Run locally

Use `mise exec` to build and run boodo in debug mode.

```sh
mise exec -- cargo run
```

To enable terminal title updates, pass the option after `--`.

```sh
mise exec -- cargo run -- --update-terminal-title
```

### Tests

On macOS, `test:macos` runs the unit and terminal tests on the host.

```sh
mise run test:macos
```

With Docker running, you can test in a Linux container or run both suites in parallel.

```sh
mise run test:linux   # Linux container only
mise run test         # macOS host and Linux container
```

The Linux task builds a local image from Alpine 3.24 with Rust and Cargo
from Alpine's package repository. Docker caches the toolchain between runs.
The task mounts the repository read-only and caches build artifacts
and downloaded crates in the `boodo-linux-target` and `boodo-linux-registry`
Docker volumes.

## License

[MIT](LICENSE)
