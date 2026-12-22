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

Install the latest stable [Rust toolchain](https://rustup.rs/) with Cargo.
From the repository root, build and run boodo in debug mode:

```sh
cargo run
```

To enable terminal title updates, pass the option after `--`:

```sh
cargo run -- --update-terminal-title
```

## License

[MIT](LICENSE)
