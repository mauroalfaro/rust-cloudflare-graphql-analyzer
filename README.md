# rust-cloudflare-graphql-analyzer

CLI to query Cloudflare HTTP analytics through the GraphQL endpoint. It can pull time‑bucketed requests and bytes data and print NDJSON or TSV.

## Steps
- Install Rust (`rustup`)
- Have a Cloudflare API token with Analytics read
- Set `CLOUDFLARE_API_TOKEN` or pass `--token`

## Local Usage
```
# Past hour, 1m bins
yarn? no: cargo run -- analytics --account acct --zone zoneid --start -1h --json
```

## Docker
```
docker build -t rust-cloudflare-graphql-analyzer .
```
Run:
```
docker run --rm -it -e CLOUDFLARE_API_TOKEN rust-cloudflare-graphql-analyzer ^
  analytics --account acct --zone zoneid --start -30m --json
```

## Docker Compose
```
docker compose run --rm cli analytics --account acct --zone zoneid --start -30m --json
```

## JSON Example
```
{"dimensions":{"datetime":"2025-10-16T12:00:00Z","clientRequestHTTPHost":"example.com","clientRequestPath":"/"},"sum":{"requests":1200,"bytes":345678,"cachedRequests":800}}
```

## Logpull (Enterprise)
I also added support for the Logpull API to fetch raw HTTP request logs. This requires an account/zone with Logpull enabled.

Examples:
```
# Past 15 minutes, default fields, NDJSON
cargo run -- logpull --zone ZONE_ID --start -15m --json

# RFC3339 range and custom fields, TSV output
cargo run -- logpull --zone ZONE_ID \
  --start 2025-10-16T12:00:00Z --end 2025-10-16T12:05:00Z \
  --fields ClientIP,EdgeStartTimestamp,ClientRequestMethod,ClientRequestHost,ClientRequestURI,EdgeResponseStatus
```

Notes:
- `--start` accepts relative (e.g. `-15m`) or RFC3339; `--end` defaults to now
- `--fields` controls which fields the API returns; omit to use Cloudflare defaults
- `--sample` can be set (0..1) to downsample for high-volume zones
- Output is NDJSON with `--json`, otherwise TSV: `timestamp  method  host  uri  status`
