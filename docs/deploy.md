# Deploying `reef serve`

`reef` is one binary. `reef serve` runs one tank in real time, shows it to browsers, and keeps
everything it needs in one data directory. It listens on loopback by default and does no
encryption: put a web server in front of it (below).

Commands here were run on a Linux container with the paths and names shown. Where a step could
not be run there, the text says "not run:" and why.

## Install

Build and put the binary where the service will find it:

```sh
cargo build --release -p reef
install -m 755 target/release/reef /usr/local/bin/reef
```

The service's own account, its data directory, and a place for the key:

```sh
useradd --system --home-dir /var/lib/reef --shell /usr/sbin/nologin reef
install -d -m 750 -o reef -g reef /var/lib/reef
install -d -m 755 -o root -g root /etc/reef
```

## The data directory

Everything the tank is lives in the directory given with `--data`:

- `world.reef`, the live file, saved every `--save-every-s` seconds and when the server stops;
- `copies/day-NNNNNN.reef`, one copy at the start of each tank day (`--keep-copies` of them,
  30 by default), which are what a rollback goes back to;
- `log/`, the measurement log that `/api/history` reads;
- `server.json`, a small marker the server keeps for itself.

If the live file is missing or cannot be read, the server starts from the newest daily copy
instead and says so on standard error (`reef: live file unusable (...); loaded the copy of day
N`); the same note is the first line of that start in the log.

## First start

The first start gives a world file with `--world`, into a data directory that holds no tank. Any
tank made with `reef new` or finished by `reef run` will do. This one makes a small tank to try
things on; use your own world file for the real one:

```sh
reef new --seed 3 --length-cells 150 --depth-m 0.3 --out small.reef
```

Start it by hand once, as the service's account, so that a mistake shows on the screen:

```sh
runuser -u reef -- /usr/local/bin/reef serve --data /var/lib/reef --world small.reef \
    --key-file /etc/reef/key --listen 127.0.0.1:8080 --behind-proxy
```

(The account must be able to read the world file.) The server prints one line to standard output
once it is listening:

```
listening on http://127.0.0.1:8080, tank day 0, step 0, controls on
```

`controls` is `off` when there is no `--key-file`. Other notes, such as the use of a daily copy,
go to standard error as lines that begin `reef: `.

`--world` is only for the first start. Given with a data directory that already holds a tank
(a live file or any daily copy), the server refuses with an error and exit status 1, and
touches nothing. Without `--world` it refuses a data directory that holds no tank.

Stop it with Ctrl-C or SIGTERM. It then saves the tank and exits with status 0. If that last
save fails it prints `reef: the exit save failed: ...` on standard error and exits with a
non-zero status, which `Restart=on-failure` below treats as a failure; the last good copy on
disk is then the one the next start uses.

From the second start on, leave `--world` out.

## The key file (optional)

The key holder's controls (commands, fast forward, rollback, the list of copies) are off unless
the server is started with `--key-file`. Without it every control request is answered 401 and
everything else (the page, the stream, the public questions) works as usual.

Make a key and keep it readable by the service's account alone:

```sh
(umask 077; head -c 32 /dev/urandom | base64 > /etc/reef/key)
chown reef:reef /etc/reef/key
```

The server wants at least 24 visible characters; this gives 44. A key file that cannot be read
or is too short stops the start with an error, so that the server does not run with controls off
by mistake.

The key is sent as `Authorization: Bearer KEY`. The right key always passes. A wrong or missing
key is answered 401, and five wrong or missing ones within a minute close the controls to
wrong keys for a while: further wrong keys are answered 429 (with `Retry-After`) and are not
counted, while the right key still passes.

## `--behind-proxy`

The public questions (`/api/cell`, `/api/strain/ID`, `/api/history`) are limited per client
address. Behind a web server every connection comes from the proxy, so by default all viewers
would share one allowance. With `--behind-proxy` the client is named by the **last** entry of
the `X-Forwarded-For` header, the one the proxy appended itself. Earlier entries are whatever
the client sent and are ignored.

Only set it when the server can be reached through the proxy alone (it listens on loopback, and
nothing else forwards to it): otherwise anyone could put an address of their choosing in the
header. The proxy must append the client's address to the header and not replace it or leave it
alone: Caddy's `reverse_proxy` does this by default; nginx needs
`proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;`, which the example below has.

## systemd

`/etc/systemd/system/reef.service`:

```ini
[Unit]
Description=Reef tank simulation
After=network.target

[Service]
User=reef
Group=reef
ExecStart=/usr/local/bin/reef serve --data /var/lib/reef --key-file /etc/reef/key --listen 127.0.0.1:8080 --behind-proxy
Restart=on-failure
RestartSec=5
KillSignal=SIGTERM
TimeoutStopSec=120

[Install]
WantedBy=multi-user.target
```

`SIGTERM` makes the server save before it exits, and `TimeoutStopSec=120` leaves it time to do
so before systemd gives up on it. Leave `--key-file` out to run with the controls off.

```sh
systemd-analyze verify /etc/systemd/system/reef.service
systemctl daemon-reload
systemctl enable --now reef
```

Run: `systemd-analyze verify` on this unit, which printed nothing and exited 0. Not run:
`systemctl daemon-reload`, `systemctl enable --now reef`, and a stop through systemd, because
the container the notes were written in has no systemd running; the commands are the standard
ones. The same start and SIGTERM stop were run by hand as in "First start".

## TLS in front: Caddy

`/etc/caddy/Caddyfile`, with your own name for `reef.example.org`. Caddy gets the certificate
itself and forwards websockets without further setting:

```
reef.example.org {
	reverse_proxy 127.0.0.1:8080 {
		transport http {
			read_timeout 120s
		}
	}
}
```

Run: `caddy validate --config Caddyfile --adapter caddyfile` (valid), and a proxied page request,
a proxied websocket upgrade to `/stream` (answered 101) and the per-client limit (the fifth
question within a second answered 429) against a running `reef serve --behind-proxy`, with the
same site plus `tls CERT KEY` of a self-signed certificate. Not run: obtaining a certificate
automatically, which needs the name to be reachable from the internet.

## TLS in front: nginx

A file in `/etc/nginx/conf.d/`, with your own name and certificate paths (for example those
that certbot writes):

```nginx
map $http_upgrade $connection_upgrade {
    default upgrade;
    ''      close;
}

server {
    listen 80;
    server_name reef.example.org;
    return 301 https://$host$request_uri;
}

server {
    listen 443 ssl;
    server_name reef.example.org;

    ssl_certificate     /etc/ssl/reef/cert.pem;
    ssl_certificate_key /etc/ssl/reef/key.pem;

    location / {
        proxy_pass http://127.0.0.1:8080;
        proxy_http_version 1.1;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection $connection_upgrade;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_read_timeout 120s;
        proxy_send_timeout 120s;
    }
}
```

The read timeout is above 60 s because nginx's default is 60 s, and a stream that is quiet for
that long would be cut. Check it with `nginx -t` and load it with `nginx -s reload`.

Run: `nginx -t` (ok, with the distribution's default site removed, as it listens on an IPv6
address this container lacks), a proxied page request, a proxied websocket upgrade to `/stream`
(answered 101) and the per-client limit (the fifth question within a second answered 429)
against a running `reef serve --behind-proxy`, with a self-signed certificate. Not run:
`nginx -s reload`, and certbot.

## What to back up

The data directory, all of it. Stop the server (or take the copy from a filesystem snapshot)
so that the live file is not caught half way through a save; the daily copies and the log are
written the same way and a copy of the directory taken while the server runs is usable but
may be a few minutes behind. To restore, put the directory back and start the server: it
continues from the live file, or from the newest daily copy if that is unusable.

```sh
systemctl stop reef
cp -a /var/lib/reef /var/backups/reef-$(date +%F)
systemctl start reef
```

Run: the `cp -a` of a data directory (with the server stopped by SIGTERM by hand). Not run: the
`systemctl` lines, as above.

## Rolling back

The key holder can return the tank to the start of an earlier tank day, as long as a daily copy
of it is kept. List the copies, then roll back to one of them:

```sh
KEY=$(cat /etc/reef/key)
curl -s -H "Authorization: Bearer $KEY" http://127.0.0.1:8080/api/copies
curl -s -X POST -H "Authorization: Bearer $KEY" -d '{"day": 1}' http://127.0.0.1:8080/api/rollback
```

The first answers, for example, `[{"bytes":3633685,"day":1}]`; the second `{"step":8641}`, the
step the tank is at now. Asking for a day that has no copy is answered 422 with the reason.
The tank saves at once, so a restart does not bring the old tank back, and the time of day
is tied to the clock again as at any start. Everything after that day is gone from the live
file; the log keeps a note of the rollback.

Run: both commands, on a small tank after one fast forward of a day made a copy of day 1
(`curl -X POST -H "Authorization: Bearer $KEY" -d '{"days": 1}' .../api/fast-forward`).

To go back to a state older than the copies kept, or after the data directory itself is lost,
restore a backup of the data directory (above).

## Moving to a new build

1. Build the new binary and note whether the world file format changed (`save::VERSION` in
   `crates/reef-core/src/save.rs`).
2. Stop the server and back up the data directory (above).
3. If the format did not change, install the new binary over the old one
   (`install -m 755 target/release/reef /usr/local/bin/reef`) and start the service.
4. If it changed, the new binary cannot read the old live file. Carry the tank over with
   `reef migrate`, which brings it to the current rules and format, runs it for `--settle-days`
   (14 by default) under them, and says whether it recovered. It writes to a new file and
   never changes its input:

   ```sh
   reef migrate /var/lib/reef/world.reef --out /var/backups/migrated.reef
   ```

   It prints readings before and after and then `saved FILE`. Exit status 0 means the tank
   settled; 2 means it is lost or still unsettled (the file is saved all the same, and you
   decide whether to use it). Then start the new build on a new data directory from that file,
   keeping the old one as the backup:

   ```sh
   mv /var/lib/reef /var/lib/reef.old
   install -d -m 750 -o reef -g reef /var/lib/reef
   runuser -u reef -- /usr/local/bin/reef serve --data /var/lib/reef \
       --world /var/backups/migrated.reef --key-file /etc/reef/key --listen 127.0.0.1:8080
   ```

   Stop it (Ctrl-C) once it prints its first line, then `systemctl start reef`. Daily copies
   do not carry over: the new directory begins with the migrated tank.

Run: `reef migrate` on a small tank (with `--settle-days 1`, which exited 2 as the small tank
did not settle in a day) and the `serve --world` of its output into a fresh data directory. A
migration between two real format versions was not run, because only one format exists so far.
