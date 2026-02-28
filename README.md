# Burrow

A Rust-based background daemon that acts as an **HTTP-to-AMQP bridge**, letting you use Postman (or any HTTP client) to publish messages to RabbitMQ.

**Flow:** Postman → `POST /publish` → Burrow (HTTP server) → AMQP → RabbitMQ

## Quick start

### Build

```bash
cargo build --release
```

The binary is at `target/release/burrow`. Single artifact, no runtime dependencies.

### Install the daemon

```bash
./target/release/burrow install
```

- **macOS:** Installs a launchd agent at `~/Library/LaunchAgents/sh.burrow.plist` and loads it.
- **Linux:** Installs a systemd user unit at `~/.config/systemd/user/burrow.service` and enables it.

The daemon starts the HTTP server (see **Config** for port and AMQP URL).

### Run manually (no daemon)

```bash
./target/release/burrow serve
```

Server listens on `0.0.0.0:3672` by default.

## Example Postman request

**POST** `http://localhost:3672/publish`

**Headers:** `Content-Type: application/json`

**Body (raw JSON):**

```json
{
  "exchange": "user.exchange",
  "routingKey": "user.created",
  "payload": {
    "id": "usr_123",
    "email": "alice@example.com"
  },
  "persistent": true,
  "headers": { "x-source": "postman" }
}
```

**Response (200):** `{ "ok": true }`

### Publish directly to a queue

**POST** `http://localhost:3672/queue`

```json
{
  "queue": "user.queue",
  "payload": "hello",
  "persistent": true
}
```

### Health check

**GET** `http://localhost:3672/health`

- **200:** `{ "ok": true, "amqp": true }`
- **502:** `{ "error": "AMQP unavailable" }` when RabbitMQ is unreachable

## Config (environment)

| Variable           | Default                          |
|--------------------|----------------------------------|
| `BURROW_AMQP_URL`  | `amqp://guest:guest@localhost:5672/%2f` |
| `BURROW_PORT`      | `3672`                           |
| `BURROW_LOG`       | `~/.burrow/burrow.log`           |

## CLI

| Command            | Description                                      |
|--------------------|--------------------------------------------------|
| `burrow install`   | Install daemon (plist/systemd) and load/enable   |
| `burrow uninstall` | Unload/disable and remove daemon file            |
| `burrow status`    | Print running status, port, server reachability  |
| `burrow logs`      | Tail `~/.burrow/burrow.log`                      |
| `burrow serve`     | Start the HTTP server (used by the daemon)       |

## Tests

```bash
cargo test
```

Integration tests use an invalid AMQP URL so no RabbitMQ is required. For tests that require a live broker, run with RabbitMQ and use the default `BURROW_AMQP_URL`.

## License

MIT
