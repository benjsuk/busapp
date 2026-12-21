# Carbon fallback

`busmap-failover` runs on the `busapp.benjs.uk/*` route in front of the existing
`benjsuk-busapp` Custom Domain Worker. Its first fetch reaches that Worker.
Only a returned HTTP 500–599 for a GET causes a single retry to
`https://bus-fallback.benjs.uk`. All other statuses pass through. A thrown
transport error does not contact Carbon. There is no normal-traffic balancing,
sticky failover or periodic origin health polling.

Carbon runs the unchanged application gateway and packed web assets through a
Node HTTP adapter. Both native shells and the PWA continue using the same URLs.
The Carbon tunnel forwards the fallback hostname to `127.0.0.1:18762`.
Requests require an internal bearer token, stored only in the router's
`FALLBACK_TOKEN` secret and Carbon's mode-600 configuration file.

The user service `busmap-fallback.service` starts at boot (user lingering is
enabled) and restarts after a process failure. It has a 256 MB memory limit,
one CPU of quota, eight concurrent requests, and an 8 MB / 32-entry response
cache. It does not use Kingfisher. Carbon and the Cloudflare edge remain shared
failure domains: this protects against primary application Worker errors, not
a Cloudflare network or home-internet outage.

## Deploy and operate

Normal `scripts/deploy-web.sh --bump` builds the web assets, snapshots them with
the gateway into `~/.local/share/busmap-fallback/releases/`, restarts and checks
the fallback, and then deploys the primary Worker. An unhealthy fallback stops
the deployment and restores the previous snapshot. CI without Carbon's local
configuration skips the local sync; run `scripts/sync-fallback.sh` on Carbon
after pulling CI-only changes. Never commit the local configuration file.

Carbon configuration: `~/.config/busmap-fallback/env.json`, containing `SC_KEY`,
`GAPI`, and `FALLBACK_TOKEN`. The service unit is versioned here; install it in
`~/.config/systemd/user/`, reload the user daemon, and enable it. Use Node 24+.

Router changes deploy separately with:

```sh
wrangler deploy --config wrangler-router.jsonc
```

Existing secrets are retained. For first installation, supply `FALLBACK_TOKEN`
using Wrangler's protected secret-file input. Never pass secret values in CLI
arguments. The fallback strips its authorization header before invoking the
application gateway. Successful fallback responses carry
`X-Busmap-Origin: carbon-fallback` and `Cache-Control: no-store`.

```sh
systemctl --user status busmap-fallback.service
journalctl --user -u busmap-fallback.service
node checks/failover.mjs
```

The authenticated `/__health` endpoint reports active requests, processed
requests and cached bytes. Anonymous requests return 401. A failing fallback
returns the original primary 5xx response. To bypass failover immediately,
remove only the `busapp.benjs.uk/*` route from `busmap-failover` in Cloudflare;
the original Custom Domain Worker remains attached and resumes direct service.
Do not remove the Custom Domain or change the app's DNS.
