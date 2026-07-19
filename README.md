# Aegis

## Overview

Aegis is a TLS-terminating TCP proxy built with the Rama framework. It binds a TLS listener, terminates incoming TLS connections, injects an HAProxy PROXY protocol header containing the original client address, and forwards the connection to an upstream HTTP server. Includes graceful shutdown with a configurable timeout.

## Prerequisites

- Rust toolchain (edition 2021)
- Cargo

## Installation & Setup

```bash
git clone <repo-url>
cd aegis
cargo build --release
```

## Usage

```bash
cargo run --release
```

The proxy binds two listeners:
- **TLS listener**: `127.0.0.1:63801` — accepts TLS connections, terminates, and proxies to upstream
- **HTTP upstream**: `127.0.0.1:62801` — receives proxied connections with PROXY protocol headers

Configure TLS certificates and upstream addresses by editing `src/main.rs`.

## Project Structure

```
aegis/
  Cargo.toml       — Rust dependencies (rama, tokio, tracing)
  src/
    main.rs        — TLS termination, PROXY header injection, upstream forwarding
```

## Contributing

Contributions, bug reports, and pull requests are welcome. This project is fully open-source.

## License

Open-source software. Available under the MIT License.
