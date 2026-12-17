# A self hosted web server that imitates FTP

Access your files from your phone or any device, anywhere. A lightweight
(~few MB) Rust binary serving a small web UI over your data directory.

Built with **axum** (async Rust web framework) and hardened against the
common web exploits: path traversal, auth bypass, session forgery, brute force
and header-based attacks.

## Env variables

| Variable | Default | What? |
| --- | --- | --- |
| `JWT_SECRET` | **required** | HS256 signing secret (e.g. `openssl rand -hex 32`) |
| `HOST` | `0.0.0.0` | interface binding |
| `PORT` | `80` | port binding |
| `AUTH_VERSION` | `1` | bump to invalidate all existing tokens |
| `PASS_FILE` | `./pass` | file containing the access keys |
| `COOKIE_DOMAIN` | _(unset)_ | `Domain` attribute of the session cookie |
| `COOKIE_SECURE` | `no` | `yes` to add the `Secure` attribute (use behind TLS) |
| `EXPLORER_DATA` | `./data` | root directory that is served |
| `LOGIN_BURST` | `3` | base burst for the login rate limiter (limit = 10x per minute) |

### PASS_FILE's file syntax

One key per line, 17 characters each including separators:

```
xxxxx-xxxxx-xxxxx
xxxxx-xxxxx-xxxxx
...
```

## Build & run

```sh
# frontend (outputs to ./dist)
cd web && bun install && bun run build && cd ..

# backend
cargo run --release
# or: HOST=127.0.0.1 PORT=8080 JWT_SECRET=$(openssl rand -hex 32) cargo run --release
```

## Docker

```sh
docker build -t ghcr.io/loshido/explorer .
docker run -d -p 80:80 \
  -e JWT_SECRET=??? \
  -v ./data:/app/data:ro \
  -v ./pass:/app/pass:ro \
  --name explorer ghcr.io/loshido/:latest
```

> Mount the data read-only (`:ro`) — the app only ever reads from it.
> Put the container behind a TLS-terminating reverse proxy and set
> `COOKIE_SECURE=yes`.

## API

| Route | Auth | Description |
| --- | --- | --- |
| `POST /login` | no | body = raw 17-char key; sets session cookie |
| `GET\|POST /logout` | no | clears the session cookie |
| `GET /_payload/{path}` | yes (unless `public/...`) | JSON directory listing |
| `GET /{path}` | yes (unless `public/...`) | serves a file, the folder UI for a dir, login page if unauthenticated, 404 page if missing |
