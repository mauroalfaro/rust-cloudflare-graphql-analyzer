use anyhow::{anyhow, Result};
use clap::{Parser, Subcommand, ValueEnum};
use chrono::{DateTime, Duration, Utc};
use reqwest::Client;
use serde_json::{json, Value};
use std::str::FromStr;

#[derive(Parser)]
#[command(name = "rust-cloudflare-graphql-analyzer")]
#[command(about = "Query Cloudflare GraphQL analytics and Logpull", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
    #[arg(long)]
    token: Option<String>,
    #[arg(long, value_enum, default_value_t = Format::Text)]
    format: Format,
}

#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, ValueEnum)]
enum Format { Text, Json }

#[derive(Subcommand)]
enum Commands {
    Analytics { #[arg(long)] account: String, #[arg(long)] zone: String, #[arg(long)] start: Option<String>, #[arg(long)] end: Option<String>, #[arg(long, default_value_t = "1m".to_string())] bin: String, #[arg(long, default_value_t = false)] json: bool },
    Logpull { #[arg(long)] zone: String, #[arg(long)] start: String, #[arg(long)] end: Option<String>, #[arg(long)] fields: Option<String>, #[arg(long)] sample: Option<f64>, #[arg(long, default_value_t=false)] json: bool },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let token = cli.token.or_else(|| std::env::var("CLOUDFLARE_API_TOKEN").ok()).ok_or_else(|| anyhow!("token required via --token or CLOUDFLARE_API_TOKEN"))?;
    let client = Client::builder().build()?;
    match cli.command {
        Commands::Analytics { account, zone, start, end, bin, json } => {
            let jsonl = matches!(cli.format, Format::Json) || json;
            analytics(&client, &token, &account, &zone, start.as_deref(), end.as_deref(), &bin, jsonl).await?
        }
        Commands::Logpull { zone, start, end, fields, sample, json } => {
            let jsonl = matches!(cli.format, Format::Json) || json;
            logpull(&client, &token, &zone, &start, end.as_deref(), fields.as_deref(), sample, jsonl).await?
        }
    }
    Ok(())
}

fn parse_time(s: Option<&str>) -> Result<Option<DateTime<Utc>>> { match s { None => Ok(None), Some(v) => { if v.starts_with('-') { let t = Utc::now() + rel(v)?; Ok(Some(t)) } else { Ok(Some(DateTime::parse_from_rfc3339(v)?.with_timezone(&Utc))) } } } }

fn rel(s: &str) -> Result<Duration> { let n = i64::from_str(&s[1..s.len()-1])?; let u = &s[s.len()-1..]; Ok(match u { "s"=>Duration::seconds(-n),"m"=>Duration::minutes(-n),"h"=>Duration::hours(-n),"d"=>Duration::days(-n), _=>Duration::minutes(-n) }) }

async fn analytics(client: &Client, token: &str, _account: &str, zone: &str, start: Option<&str>, end: Option<&str>, bin: &str, jsonl: bool) -> Result<()> {
    let s = parse_time(start)?.unwrap_or_else(|| Utc::now() + Duration::hours(-1));
    let e = parse_time(end)?.unwrap_or_else(|| Utc::now());
    let q = format!("query($zoneTag: string, $from: Time, $to: Time, $interval: AnalyticsInterval) {{ viewer {{ zones(filter: {{zoneTag: $zoneTag}}) {{ httpRequests1mGroups(limit: 9999, filter: {{datetime_geq: $from, datetime_leq: $to}}, orderBy: [datetime_ASC], interval: $interval) {{ sum {{ requests, bytes, cachedRequests }} dimensions {{ datetime, clientRequestHTTPHost, clientRequestPath }} }} }} }} }} ");
    let vars = json!({"zoneTag": zone, "from": s.to_rfc3339(), "to": e.to_rfc3339(), "interval": bin});
    let body = json!({"query": q, "variables": vars});
    let url = "https://api.cloudflare.com/client/v4/graphql";
    let res = client.post(url).bearer_auth(token).json(&body).send().await?;
    let val: serde_json::Value = res.json().await?;
    if jsonl { if let Some(arr) = val.pointer("/data/viewer/zones/0/httpRequests1mGroups").and_then(|v| v.as_array()) { for g in arr { println!("{}", g); } } } else { println!("{}", val); }
    Ok(())
}

async fn logpull(client: &Client, token: &str, zone: &str, start: &str, end: Option<&str>, fields: Option<&str>, sample: Option<f64>, jsonl: bool) -> Result<()> {
    let s = parse_time(Some(start))?.ok_or_else(|| anyhow!("start required"))?;
    let e = parse_time(end)?.unwrap_or_else(|| Utc::now());
    let mut req = client
        .get(format!("https://api.cloudflare.com/client/v4/zones/{}/logs/received", zone))
        .bearer_auth(token)
        .query(&[("start", s.to_rfc3339()), ("end", e.to_rfc3339())]);
    if let Some(f) = fields { req = req.query(&[("fields", f)]); }
    if let Some(p) = sample { req = req.query(&[("sample", p.to_string())]); }
    let res = req.send().await?;
    let text = res.text().await?;
    for line in text.lines() {
        if line.trim().is_empty() { continue; }
        if jsonl { println!("{}", line); } else {
            match serde_json::from_str::<Value>(line) {
                Ok(v) => {
                    let ts = v.get("EdgeStartTimestamp").and_then(|x| x.as_i64()).map(|n| n.to_string()).unwrap_or_default();
                    let m = v.get("ClientRequestMethod").and_then(|x| x.as_str()).unwrap_or("");
                    let host = v.get("ClientRequestHost").and_then(|x| x.as_str()).unwrap_or("");
                    let uri = v.get("ClientRequestURI").and_then(|x| x.as_str()).unwrap_or("");
                    let status = v.get("EdgeResponseStatus").and_then(|x| x.as_i64()).map(|n| n.to_string()).unwrap_or_default();
                    println!("{}\t{}\t{}\t{}\t{}", ts, m, host, uri, status);
                }
                Err(_) => println!("{}", line),
            }
        }
    }
    Ok(())
}
