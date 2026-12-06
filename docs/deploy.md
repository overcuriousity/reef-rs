# Deploying `reef serve`

`reef` is one binary. `reef serve` runs one tank in real time, shows it to browsers, and keeps
everything it needs in one data directory. It listens on loopback by default and does no
encryption: put a web server in front of it (below).

Every command here was run once on a Linux container. After each block the notes say how:
"run as shown" (the exact command), "run in this form" (the same command with other paths or
names, given there), or "not run:" and why.

## Install

On an x86-64 Linux server with systemd, one line installs the latest release and starts it as
the service `reef` on 127.0.0.1:8080; the same line updates it later:

```sh
curl -fsSL https://raw.githubusercontent.com/overcuriousity/reef-rs/master/install.sh | sudo sh
```

It makes the account `reef`, `/var/lib/reef` and an access key in `/etc/reef/key`, which it
shows once. On an update it touches neither the key nor the data, and it first asks the new
binary whether it can read the data (`reef check-data`): if the file format changed, it
changes nothing and points to "Moving to a new build" below. The web server in front, with
TLS, is yours to set up: "TLS in front: nginx" below. The aquarium itself is then made in the
browser, with the key: Controls, then Aquarium.

Run: `install.sh` in this form against a scratch root (`REEF_PREFIX`, `REEF_NO_SYSTEMD=1`,
`REEF_BINARY`), by the program's tests. Not run: the download of a release (none exists
until a tag `v*` is pushed and `.github/workflows/release.yml` has built it), nor the
workflow itself, nor a comparison of the static build's speed with a normal build.

The same by hand. Build and put the binary where the service will find it:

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

Run: the build in this form (`cargo build --release -p reef -j 2`); the `install` lines in
this form with a scratch directory in place of `/usr/local/bin`, `/var/lib` and `/etc`, and the
existing account `nobody`/group `nogroup` in place of `reef`; `useradd` in this form, with
`--prefix DIR` on copies of the system's account files, so the container got no new account.
In this document's runs `nobody` stands in for `reef` throughout.

## The data directory

Everything the tank is lives in the directory given with `--data`:

- `world.reef`, the live file, saved every `--save-every-s` seconds, after each batch of
  accepted commands (before they are answered) and after a rollback, and when the server
  stops;
- `copies/day-NNNNNN.reef`, one copy at the start of each tank day (`--keep-copies` of them,
  30 by default), which are what a rollback goes back to. **No copy exists until the tank first
  crosses a day boundary** (tank midnight, or the end of each day of a fast forward): until then
  a rollback has nothing to go back to and a lost live file cannot be replaced;
- `copies/abandoned/`, the copies of the days after the day of the last rollback (see "Rolling
  back"); never listed and never used by the server;
- `log/`, the measurement log, one file per tank day, that `/api/history` reads;
- `server.json`, a small marker that says the equipment was set for live running (automatic
  water changes and feeder meal times off) once; without it the next start does that again.

If the live file is missing, damaged, or holds a world the simulation cannot run on, the
server starts from the newest loadable daily copy instead and says so on standard error
(`reef: live file unusable (...); loaded the copy of day N`); the same note is the first line
of that start in the log. A live file of another file format is refused instead, so that it is
not replaced by an older copy: an older format names `reef migrate` (see "Moving to a new
build").

### The log keeps 30 tank days

The server deletes the measurement log's day files older than 30 tank days
(`--keep-log-days`, 30) whenever it writes a daily copy. A tank day writes about 1.2 MB with 8
strains and about 4.7 MB with 200, so the log stays under about 150 MB. To keep more, raise
the number or copy day files elsewhere before they go.

### The archive

`archive/<UTC time>-day<N>/` holds an aquarium that was replaced in the browser (by a new
one, an import or a restore) or whose run-in was abandoned: its `world.reef`, its `log/` and
a `note.json`. Its daily copies are deleted when it is archived. **The server never prunes
the archive.** An entry leaves it when it is restored; to delete one by hand, remove its
directory while the server is stopped or running, it is not read except on request.

## First start

Started on a data directory that holds no tank, the server serves the page all the same and
says "No aquarium yet."; a key holder makes one in the browser (Aquarium, New aquarium), and
it runs in there. `--world` is the other way: it gives the first start a world file, into a
data directory that holds no tank. This makes a small tank to try things on:

```sh
reef new --seed 3 --length-cells 150 --depth-m 0.3 --out small.reef
```

Run as shown.

The tank's clock decides what happens at the start, by how far the tank's time (the time of
its current step) is from real time:

- **Behind** (a tank made with `reef new` a while ago, or a data directory that was stopped):
  up to `--catch-up-hours` (48) behind, it is caught up step by step. Further behind, its clock
  moves on by whole days and the rest, less than a day, is caught up. The time of day of the
  tank never jumps.
- **At most 10 minutes ahead**: it waits for real time to reach it.
- **Further ahead**, as a tank finished by `reef run` usually is (`reef run` runs days in
  minutes, and its clock goes on from the time the tank was made): the tank was run ahead
  offline. Its clock moves back by the fewest whole days that bring it to at most 10 minutes
  ahead. If it is then still ahead, it waits (2 days and 5 minutes ahead: moved back 2 days,
  waits 5 minutes); otherwise what it is behind, less than a day, is caught up step by step.
  The tank therefore ages by up to one tank day at the start (the reference tank, about
  three weeks ahead, was moved back 22 days on 2026-12-04 and caught up 12.8 hours; the
  hours left depend on the time of day it is started at).

When the clock moves, the server says so on standard error before it listens, for example

```
reef: the tank's clock is 21.47 days ahead of real time (it was run ahead offline); it is moved back 22 whole days and catches up the 12.8 hours left
```

(from a start of the reference tank, `worlds/reference-seed7-run-in-day22.reef`, into a
scratch data directory), and the log has a note `... clock moved by -22 days`. A catch-up
runs as fast as the machine steps, at the step time `reef bench WORLD --threads 2` reports:
after a move of the clock it is less than a day (8640 steps); without one, a tank behind by
up to `--catch-up-hours` is caught up whole, up to 17280 steps with the default 48 hours (as
after a stop of a day and a half, or a rollback to yesterday's copy). That is a few minutes
for a small tank, and for a large one at 400 ms a step about an hour per day behind. The
page and the stream work meanwhile; frames say `behind_s` (the seconds still to catch up) and come
at most twice a second, with new pictures at most every 5 s. Controls work meanwhile too.

Start it by hand once, as the service's account, so that a mistake shows on the screen:

```sh
runuser -u reef -- /usr/local/bin/reef serve --data /var/lib/reef --world small.reef \
    --key-file /etc/reef/key --listen 127.0.0.1:8080 --behind-proxy
```

Run in this form: as `nobody`, with a scratch data directory and key file readable by it.
(The account must be able to read the world file.) The server prints one line to standard
output once it is listening:

```
listening on http://127.0.0.1:8080, tank day 0, step 0, controls on
```

`controls` is `off` when there is no `--key-file`. Other notes, such as a moved clock or the
use of a daily copy, go to standard error as lines that begin `reef: `.

`--world` is only for the first start. Given with a data directory that already holds a tank
(a live file or any daily copy), the server refuses with an error and exit status 1, and
touches nothing. Without `--world` it refuses a data directory that holds no tank.

Stop it with Ctrl-C or SIGTERM. It then saves the tank and exits with status 0. If that last
save fails it prints `reef: the exit save failed: ...` on standard error and exits with a
non-zero status, which `Restart=on-failure` below treats as a failure; the last good copy on
disk is then the one the next start uses. If the simulation itself stops (a fault in the
program), the server does not go on serving a frozen tank: it prints `reef: the simulation
stopped unexpectedly: ...` and exits with status 1, and systemd starts it again from the live
file.

From the second start on, leave `--world` out.

## The key file (optional)

The key holder's controls (commands, fast forward, rollback, the list of copies) are off unless
the server is started with `--key-file`. Without it every control request is answered 401 and
everything else (the page, the stream, the public questions) works as usual.

Make a key that the service can read but not change:

```sh
(umask 077; head -c 32 /dev/urandom | base64 > /etc/reef/key)
chown root:reef /etc/reef/key
chmod 640 /etc/reef/key
```

Run in this form: in a scratch directory, with `root:nogroup`; `runuser -u nobody -- cat`
then read the key and `runuser -u nobody -- sh -c 'echo x >> key'` was refused.

The server wants at least 24 visible characters; this gives 44. A key file that cannot be read
or is too short stops the start with an error, so that the server does not run with controls off
by mistake.

The key is sent as `Authorization: Bearer KEY`. The right key always passes. A wrong or missing
key is answered 401, and five wrong or missing ones within a minute close the controls to
wrong keys for a while: further wrong keys are answered 429 with `Retry-After` (the seconds
until it opens) and are not counted, while the right key still passes.

The control routes (`/api/command`, `/api/fast-forward`, `/api/rollback`, `/api/copies`) are
reachable through the proxy like the public ones; the key is what protects them. To allow them
only from some addresses as well, add this to the nginx site below, before `location /` (Caddy:
see "TLS in front: Caddy"):

```nginx
location ~ ^/api/(command|fast-forward|rollback|copies|layout|tank/new|export|import|restore|run-in/abandon|run-in/go-live)$ {
    allow 192.0.2.10;      # the key holder's address
    deny all;
    proxy_pass http://127.0.0.1:8080;
    proxy_set_header Host $host;
    proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
}
```

Run in this form: `nginx -t` on the site below with this block (ok), and through it
`/api/copies` from an address not allowed was answered 403 while the public routes answered.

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

With two proxies in a row (a CDN or a load balancer in front of nginx), the last entry is the
address of the first proxy, not of the viewer: every viewer behind it shares one allowance of
questions. The viewer cap (`--max-viewers`) and the server-wide limits on questions are shared
by everyone in any case.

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
# one file descriptor per viewer, plus the data files; raise with --max-viewers
LimitNOFILE=4096
# hardening: the service writes its data directory and nothing else
NoNewPrivileges=yes
ProtectSystem=strict
ReadWritePaths=/var/lib/reef
ProtectHome=yes
PrivateTmp=yes
ProtectKernelTunables=yes
RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX
UMask=0077
CapabilityBoundingSet=

[Install]
WantedBy=multi-user.target
```

`SIGTERM` makes the server save before it exits, and `TimeoutStopSec=120` leaves it time to do
so before systemd gives up on it. `LimitNOFILE`: each viewer holds one connection; 4096 leaves
room for well over the default 300 viewers. Leave `--key-file` out to run with the controls off.

```sh
systemd-analyze verify /etc/systemd/system/reef.service
systemctl daemon-reload
systemctl enable --now reef
```

Run: `systemd-analyze verify` in this form, on this unit written to a scratch directory with
the binary, data and key paths in `ExecStart` and `ReadWritePaths` pointing at the scratch
install: it printed nothing and exited 0. Not run: `systemctl daemon-reload`, `systemctl enable --now reef`, and a stop
through systemd, because the container has no systemd running; the commands are the standard
ones. The same start and SIGTERM stop were run by hand as in "First start".

## What the page needs from the web server in front

The page (`/`, with its files under `/js/` and `style.css`) is served by `reef serve` itself,
from files built into the executable. A web server in front has to do three things:

- Forward the websocket upgrade on `/stream` (the tank's picture and readings come over it),
  and keep an idle stream open for at least 60 s: a frame comes every 10 s on live pace.
- Not cache `/` (the server sends `Cache-Control: no-cache` with every file; leave it as it
  is), so that a new build's page is fetched after an update.
- Pass `/api/` through, with the `Authorization` header: the controls send the key in it and
  nowhere else.

Compression of `.js` and `.css` may be left to the web server in front; `reef serve` sends
them as they are. The stream's pictures are compressed already.

The page fetches nothing from another host. It asks `/api/` at most twice a second per tab
(the server allows a client four).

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

To allow the control routes only from some addresses as well (see "The key file"), put this
inside the site block, before `reverse_proxy`:

```
	@controls {
		path /api/command /api/fast-forward /api/rollback /api/copies /api/layout /api/tank/new /api/export /api/import /api/restore /api/run-in/*
		not remote_ip 192.0.2.10
	}
	respond @controls 403
```

Run in this form (Caddy 2.6): `caddy validate --config Caddyfile --adapter caddyfile` on this
site with the `@controls` block (valid); and with the same site on a local port plus `tls CERT
KEY` of a self-signed certificate, against a running `reef serve --behind-proxy`: a proxied page
request (200), proxied websocket upgrades to `/stream` (101), the per-client limit (the fifth
question within a second answered 429) and `/api/copies` answered 403. Not run: obtaining a
certificate automatically, which needs the name to be reachable from the internet.

Connections to the stream per address: the standard Caddy build has no per-client connection
limit (that needs a plugin). The server's own cap, `--max-viewers`, still holds: a viewer above
it is told the server is full. If one address taking many seats is a concern, use nginx's
`limit_conn` (below).

## TLS in front: nginx

A file in `/etc/nginx/conf.d/`, with your own name and certificate paths (for example those
that certbot writes):

```nginx
map $http_upgrade $connection_upgrade {
    default upgrade;
    ''      close;
}

# connections to the stream, counted per client address
limit_conn_zone $binary_remote_addr zone=reef_stream:1m;

server {
    listen 80;
    server_name reef.example.org;
    return 301 https://$host$request_uri;
}

server {
    listen 443 ssl;
    server_name reef.example.org;

    # an aquarium loaded from a file may be up to 64 MB
    client_max_body_size 64m;

    ssl_certificate     /etc/ssl/reef/cert.pem;
    ssl_certificate_key /etc/ssl/reef/key.pem;

    location = /stream {
        limit_conn reef_stream 4;
        proxy_pass http://127.0.0.1:8080;
        proxy_http_version 1.1;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection $connection_upgrade;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_read_timeout 120s;
        proxy_send_timeout 120s;
    }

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
that long would be cut. `limit_conn reef_stream 4` lets one address hold at most four stream
connections (a household with a few screens); a fifth is answered 503 by nginx. Check it with
`nginx -t` and load it with `nginx -s reload`.

Run in this form (nginx 1.24): `nginx -t` on this file with local ports, a self-signed
certificate in a scratch directory and a scratch main configuration (ok); then, through that
nginx against a running `reef serve --behind-proxy`: four stream upgrades answered 101 and the
fifth from the same address 503; a proxied page request (200); the per-client limit on
questions (the fifth within a second answered 429); the plain-http server's 301. `nginx -s
reload` with that main configuration (`-c`). Not run: certbot.

## What to back up

The data directory, all of it (the archive included). Stop the server (or take the copy from a filesystem snapshot)
so that the live file is not caught half way through a save; the daily copies and the log are
written the same way and a copy of the directory taken while the server runs is usable but
may be a few minutes behind. To restore, put the directory back and start the server: it
continues from the live file, or from the newest daily copy if that is unusable. The tank is
then behind real time by the time it was stopped, which the start rule catches up (above).

```sh
systemctl stop reef
cp -a /var/lib/reef /var/backups/reef-$(date +%F)
systemctl start reef
```

Run in this form on a small tank: the `cp -a` of a scratch data directory, with the server
stopped by SIGTERM by hand, and a start from the copy. Not run: the `systemctl` lines, as above.

## Rolling back

The key holder can return the tank to the start of an earlier tank day, as long as a daily copy
of it is kept. Keep the key off the command line (where `ps` would show it): put the header in
a file only you can read, once, then list the copies and roll back to one of them:

```sh
(umask 077; printf 'Authorization: Bearer %s\n' "$(cat /etc/reef/key)" > ~/reef-auth.header)
curl -s -H @"$HOME/reef-auth.header" http://127.0.0.1:8080/api/copies
curl -s -X POST -H @"$HOME/reef-auth.header" -d '{"day": 1}' http://127.0.0.1:8080/api/rollback
```

(`printf` is built into the shell, so the key is never a process argument either.) The first
answers, for example, `[{"bytes":3633685,"day":1},{"bytes":3633684,"day":2}]`; the second
`{"step":8650}`, the step the tank is at now (a copy is made when the tank crosses into its
day, so its step can be a few steps past the day's first). Asking for a day that has no
copy is answered 422 with the reason. The tank saves at once, so a restart does not bring the old tank back, and it is tied to the clock again
as at any start: the time since the copy's day began is caught up. Everything after that day is
gone from the live file; the log keeps a note of the rollback, and `/api/history` shows the
timeline that holds.

Once the rolled-back tank is saved, the copies of days after the day rolled back to are moved
into `copies/abandoned/`, which is emptied first, so it holds the timeline of the last such
rollback only; if that save fails they stay where they are. They are no longer listed, never
rolled back to and never used when the live file is lost. To go back to one of them all
the same, stop the server and move the file back into `copies/` by hand.

Run in this form: these three commands with a scratch key and header file and port, on the
small tank after a fast forward of two days made copies of days 1 and 2
(`curl -X POST -H @"$HOME/reef-auth.header" -d '{"days": 2}' .../api/fast-forward`); the
rollback to day 1 moved the copy of day 2 to `copies/abandoned/` and the list then held day 1
only. A fast forward of 30 days was answered 422.

A fast forward makes one copy per tank day run, and the oldest copies are pruned to
`--keep-copies`. So that the copy of the day it starts from is still kept afterwards, a fast
forward may be at most `--keep-copies` less one days (29 by default); a longer one is answered
422 with the reason.

To go back to a state older than the copies kept, or after the data directory itself is lost,
restore a backup of the data directory (above).

## Moving to a new build

For the step from the previous release (format 7) to this one (format 8) on a server set up as
this document says, follow "Updating a server from the previous release to this one" below
instead: it migrates the tank in its own data directory and keeps the log, the marker and the
archive where they are.

1. Build the new binary and note whether the world file format changed (`save::VERSION` in
   `crates/reef-core/src/save/mod.rs`).
2. Stop the server and back up the data directory (above).
3. If the format did not change, install the new binary over the old one
   (`install -m 755 target/release/reef /usr/local/bin/reef`) and start the service.
4. If it changed, the new binary refuses the old live file and its copies (it names
   `reef migrate`; the server never converts a file itself). Carry the tank over with
   `reef migrate`, which brings it to the current rules and format, runs it for `--settle-days`
   (14 by default) under them, and says whether it recovered. It writes to a new file and
   never changes its input:

   ```sh
   reef migrate /var/lib/reef/world.reef --out /var/backups/migrated.reef
   ```

   It prints readings before and after and then `saved FILE`. Exit status 0 means the tank
   settled; 2 means it is lost or still unsettled (the file is saved all the same, and you
   decide whether to use it). The settle days are not in the log, and the clock is moved back
   by them, as after a fast forward, so the migrated tank stands at the tank time of the old
   one. Then start the new build on a new data directory from that file, keeping the old one
   as the backup, and carry over the log and the marker:

   ```sh
   mv /var/lib/reef /var/lib/reef.old
   install -d -m 750 -o reef -g reef /var/lib/reef
   cp -a /var/lib/reef.old/log /var/lib/reef.old/server.json /var/lib/reef/
   runuser -u reef -- /usr/local/bin/reef serve --data /var/lib/reef \
       --world /var/backups/migrated.reef --key-file /etc/reef/key --listen 127.0.0.1:8080
   ```

   The log keeps the history charts going; `server.json` keeps the server from setting the
   equipment for live running a second time (which would turn off an automatic water change
   the key holder turned on). Stop it (Ctrl-C) once it prints its first line, then
   `systemctl start reef`. Daily copies do not carry over: the new directory has none until
   the tank crosses its next day boundary.

Run in this form on a small tank: `reef migrate` (with `--settle-days 1`, which exited 2 as the
small tank did not settle in a day), the `mv`, `install -d` and `cp -a` with scratch
directories, and the `serve --world` of its output into the new directory, which kept the old
log and did not set the equipment again. A migration between two real format versions was not
run, because only one format exists so far.

## Updating a server from the previous release to this one (format 7 to format 8)

This release writes world file format 8; the previous release (master at commit e361680) wrote
format 7. The new binary refuses a format 7 data directory until the tank in it is carried over
with `reef migrate`, so `install.sh` changes nothing on such a server (it says the new version
cannot read the data) and the update is made by hand, with the commands below, in this order.
They are run on the server as a user with `sudo`.

**A tank file of formats 2 to 6 can no longer be read** by this release: `reef migrate` answers
`no upgrade from format N to format 8`. Carry such a file to format 7 first with `reef migrate`
of the program at commit e361680, then follow this section.

**Placeholder** (not recorded in this repository; put in the real value):

- `<NEW_BINARY>`: the path on the server of the new `reef` binary, copied there from a release
  build (the release asset `reef-x86_64-linux`, or `target/release/reef` of a desktop build).

The other paths are those of this document and of `install.sh`: the binary
`/usr/local/bin/reef`, the data directory `/var/lib/reef`, the key `/etc/reef/key`, the
service `reef` (`/etc/systemd/system/reef.service`). The copies are put in `/var/backups`. Step 0
checks the data directory on the server; if the service names another one, use that one in
every command below.

0. Set the date used in the names of the copies, and look at the service's command line:

   ```sh
   D=$(date +%F)
   systemctl cat reef
   ```

   The first line keeps today's date in `$D` for the commands below (in this shell only; in a
   new shell set it again to the same date, which `ls /var/backups` shows). The second prints
   the unit; its `ExecStart` line should read `/usr/local/bin/reef serve --data /var/lib/reef
   --key-file /etc/reef/key ...`.

1. Stop the service:

   ```sh
   sudo systemctl stop reef
   ```

   The server saves the tank and exits; the command prints nothing. `systemctl is-active reef`
   then prints `inactive`.

2. Copy the whole data directory aside, and the old binary beside it, before anything else:

   ```sh
   sudo cp -a /var/lib/reef /var/backups/reef-$D
   sudo cp -a /usr/local/bin/reef /var/backups/reef-$D.bin
   ```

   This keeps the format 7 tank with its daily copies, log, marker and archive, and the program
   that reads it, for the way back (step 9). Both print nothing; `sudo du -sh /var/backups/reef-$D`
   then shows about the size of `/var/lib/reef`.

3. Install the new binary and ask it about the data directory:

   ```sh
   sudo install -m 755 <NEW_BINARY> /usr/local/bin/reef
   sudo /usr/local/bin/reef check-data /var/lib/reef
   ```

   The first puts the new program in the old one's place and prints nothing. The second is
   expected to fail here, with exit status 1 and a line that says `world file format 7 is older
   than this program's format 8` and names `reef migrate`. If it names
   a format below 7, stop and go back (step 9): that file must first be migrated with the
   program at commit e361680.

4. Carry the tank to format 8, into a new file (the input is never changed):

   ```sh
   sudo /usr/local/bin/reef migrate /var/lib/reef/world.reef --out /var/backups/reef-$D-format8.reef
   ```

   It upgrades the file, computes the aquarium's current in three dimensions once, replaces the
   parameters by this program's, lets the tank settle for 14 tank days under the new rules
   (`--settle-days`, 14 by default) and saves the result. This takes minutes to an hour,
   depending on the tank and the server's cores; in `docs/gates-stage2.md` a migration of the
   reference tank over 14 days took 13.9 minutes on 6 threads of a desktop. If the connection to
   the server drops, the migration stops with it; nothing is lost, and it can be run again. It
   prints a table of ammonia, nitrite, nitrate (µmol/L), pH, strains and colonies before and
   after, then lines beginning `note:`, among them `file format 7 upgraded to 8`, `format 7
   upgraded to 8: the current computed in three dimensions, once; ...`, `parameters replaced by
   the current defaults`, and `14 settle days run under the fast-forward rules, not logged;
   clock moved back 14 days`; then the verdict, and last `saved
   /var/backups/reef-<date>-format8.reef`.

   - `settled: the tank recovered under the current rules`, exit status 0: go on.
   - `NOT SETTLED: the tank is lost or still unsettled`, exit status 2: the file is saved all
     the same, and the `note:` lines before it say why. It is expected when the daily mean of
     ammonia (limit 3 µmol/L) or of nitrite (limit 1 µmol/L) in either of the last two settle
     days was at or over its limit: a tank with corals fed at this release's feeding share can
     come close to the nitrite limit (`docs/gates-stage2.md`: a day's mean of 0.92 µmol/L at the
     share of 0.3). With only such a note, and strains and colonies after about as before, the
     file may be used. With a note `not finite`, `matter drifted` or `no strain is alive`, do
     not use it: go back (step 9). It is always the verdict with `--settle-days 0`, as no day
     was run.

   **Without `--keep-params`, which is what this section uses.** Without it, `reef migrate`
   replaces the tank's parameters and its species' values by this program's; with it, it keeps
   the file's own. Neither touches the equipment: the lamp, its schedule, caps and moonlight,
   the heater, the doser, the pumps, the feeder's meal times and the automatic water changes
   are kept as saved (the settling runs under the fast-forward rules and the key holder's own
   settings are put back after it). The one exception is a lamp that is still the default lamp of the tank's
   old parameters, which gets the new default lamp; the lamp's default did not change between
   the previous release and this one. The keeper's page offers no way to change the parameters,
   so a production tank holds the parameters of the build it was made with. Without
   `--keep-params` every settled change of this release reaches the tank whatever those were:
   the feeding share 0.3, the plumes' spreading, the corals' threefold reach for phosphate,
   xenia's uptake of dissolved organic carbon, its stalk and drifting values, and any change
   to the parameters or species made since the tank's build. With `--keep-params`, the
   format 7 upgrade still sets the values format 8 added, but the feeding share becomes 0.3
   only when the file holds exactly 0.02, and older parameter and species values stay as the
   tank's build had them. The settled tank lives 14 tank days further (its corals grow in
   them) while its clock is moved back, so it stands at the tank time at which it was stopped.

5. Put the migrated tank in place of the old live file:

   ```sh
   sudo rm -r /var/lib/reef/copies
   sudo install -m 600 -o reef -g reef /var/backups/reef-$D-format8.reef /var/lib/reef/world.reef
   ```

   The daily copies are format 7 and could not be rolled back to (the copy of step 2 keeps
   them); the server makes the folder again at its start, and the first copy at the next tank
   day boundary. The second line replaces `world.reef` with the migrated file, owned by the
   service's account. Both print nothing. The log, `server.json` (so the equipment is not set
   for live running a second time) and the archive stay; an archived aquarium of format 7 is
   carried over when it is restored, as an import is.

6. Ask the new binary again:

   ```sh
   sudo /usr/local/bin/reef check-data /var/lib/reef
   ```

   It prints `readable: /var/lib/reef/world.reef is of this program's file format` and exits 0.

7. Start the service:

   ```sh
   sudo systemctl start reef
   ```

   It prints nothing. The tank is behind real time by the time it was stopped, which the start
   catches up step by step (see "First start").

8. Check that it runs:

   ```sh
   sudo journalctl -u reef -n 20 --no-pager
   curl -s -o /dev/null -w '%{http_code}\n' http://127.0.0.1:8080/
   sudo /usr/local/bin/reef info /var/lib/reef/world.reef
   ```

   The log of the start ends with `listening on http://127.0.0.1:8080, tank day N, step S,
   controls on`, with the tank's day and step; lines beginning `reef: ` before it are notes (a
   moved clock, a copy used), and one that says the service stopped is a failure: go back. The
   `curl` line prints `200`. `reef info` shows the tank as saved: its size, `time` with the step
   and tank day of the journal's line or a little later, the water and nutrients near the
   `after` column of step 4, the strains and the species. Then open the site in a browser, and
   reload any tab that was open before the update: the page of the previous release does not
   understand the new server's stream.

9. To go back if something is wrong, at any step:

   ```sh
   sudo systemctl stop reef
   sudo install -m 755 /var/backups/reef-$D.bin /usr/local/bin/reef
   sudo mv /var/lib/reef /var/backups/reef-$D-failed
   sudo cp -a /var/backups/reef-$D /var/lib/reef
   sudo systemctl start reef
   ```

   This stops the service, puts the old binary back, moves the changed data directory aside
   (to look at later), puts the copy of step 2 back with its owner and modes, and starts the old
   program on the old tank. Only the third line prints anything if it fails; the journal then
   shows the old start line `listening on ...` with the day and step before the update. The
   tank catches up the time it was stopped.

Not run: none of these commands has been run on a server, nor a migration between the two
releases with settle days (the normal suite runs `reef migrate` on a format 7 file of the
previous release with `--settle-days 0 --keep-params`, `crates/reef/tests/migrate.rs`). The
release asset `reef-x86_64-linux` of this release did not exist when this was written.
