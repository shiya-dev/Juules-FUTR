use futr_compat::CaptureDocument;
use futr_engine::{FrameRenderer, TextureStore};
use futr_ir::Scene;
use futr_plugin::{PluginLimits, WasmTranslator};
use futr_proxy::{ProxyClient, ProxyServer};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::net::SocketAddr;
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

const MAX_SCENE_BYTES: usize = 16 * 1024 * 1024;
const MAX_REPLAY_BYTES: usize = 56 * 1024 * 1024;
const MAX_FONT_BYTES: usize = 32 * 1024 * 1024;
const MAX_WASM_BYTES: usize = 4 * 1024 * 1024;

fn main() -> ExitCode {
    match run(env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("futr: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Vec<String>) -> Result<(), String> {
    let Some(command) = args.first().map(String::as_str) else {
        print_help();
        return Ok(());
    };
    match command {
        "help" | "--help" | "-h" => {
            print_help();
            Ok(())
        }
        "version" | "--version" | "-V" => {
            println!("futr {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        "validate" => validate_scene(required(&args, 1, "scene.json")?),
        "inspect-replay" => inspect_replay(required(&args, 1, "capture.futr-replay.json")?),
        "render" => render_scene(&args[1..]),
        "plugin-check" => validate_plugin(
            required(&args, 1, "plugin.manifest.json")?,
            required(&args, 2, "plugin.wasm")?,
        ),
        "proxy-ping" => proxy_ping(required(&args, 1, "host:port")?),
        "proxy-serve" => proxy_serve(required(&args, 1, "bind-address:port")?),
        _ => Err(format!("unknown command {command:?}; run 'futr help'")),
    }
}

fn required(args: &[String], index: usize, description: &str) -> Result<&str, String> {
    args.get(index).map(String::as_str).ok_or_else(|| format!("missing {description}"))
}

fn read_bounded(path: &str, maximum: usize, description: &str) -> Result<Vec<u8>, String> {
    let metadata = fs::metadata(path).map_err(|error| format!("cannot inspect {path}: {error}"))?;
    let length = usize::try_from(metadata.len())
        .map_err(|_| format!("{description} is too large"))?;
    if length == 0 || length > maximum {
        return Err(format!("{description} must be 1..={maximum} bytes (got {length})"));
    }
    fs::read(path).map_err(|error| format!("cannot read {path}: {error}"))
}

fn validate_scene(path: &str) -> Result<(), String> {
    let bytes = read_bounded(path, MAX_SCENE_BYTES, "scene JSON")?;
    let json = std::str::from_utf8(&bytes).map_err(|error| format!("scene JSON is not UTF-8: {error}"))?;
    let scene = Scene::from_json(json).map_err(|error| format!("scene validation failed: {error}"))?;
    println!(
        "valid scene: schema={}, dimensions={}x{}, commands={}",
        scene.schema, scene.width, scene.height, scene.commands.len()
    );
    Ok(())
}

fn inspect_replay(path: &str) -> Result<(), String> {
    let bytes = read_bounded(path, MAX_REPLAY_BYTES, "capture replay")?;
    let json = std::str::from_utf8(&bytes).map_err(|error| format!("replay JSON is not UTF-8: {error}"))?;
    let document = CaptureDocument::from_replay_json(json)
        .map_err(|error| format!("capture replay is invalid: {error}"))?;
    println!("valid FUTR capture replay");
    println!("  source format : {}@{}", document.source.format_id, document.source.format_version);
    println!("  platform      : {}", document.source.platform_id);
    println!("  payload bytes : {}", document.payload().len());
    println!("  assets        : {}", document.assets().len());
    println!("  asset bytes   : {}", document.assets().values().map(Vec::len).sum::<usize>());
    Ok(())
}

fn render_scene(args: &[String]) -> Result<(), String> {
    let scene_path = required(args, 0, "scene.json")?;
    let output_path = required(args, 1, "output.png")?;
    let scene_bytes = read_bounded(scene_path, MAX_SCENE_BYTES, "scene JSON")?;
    let scene_json = std::str::from_utf8(&scene_bytes).map_err(|error| error.to_string())?;
    let scene = Scene::from_json(scene_json).map_err(|error| format!("scene validation failed: {error}"))?;

    let mut renderer = FrameRenderer::new();
    let mut textures = TextureStore::new();
    let mut index = 2;
    while index < args.len() {
        match args[index].as_str() {
            "--font" => {
                let path = args.get(index + 1).ok_or("--font requires a TTF/OTF path")?;
                let bytes = read_bounded(path, MAX_FONT_BYTES, "font file")?;
                renderer.fonts_mut().insert("SansSerif", &bytes)
                    .map_err(|error| format!("cannot register font: {error}"))?;
                index += 2;
            }
            "--asset" => {
                let spec = args.get(index + 1).ok_or("--asset requires ID=PATH")?;
                let (id, path) = parse_asset_spec(spec)?;
                let bytes = read_bounded(path, 4 * 1024 * 1024, "encoded asset")?;
                textures.insert_encoded(id.to_owned(), &bytes)
                    .map_err(|error| format!("cannot decode asset {id:?}: {error}"))?;
                index += 2;
            }
            option => return Err(format!("unknown render option {option:?}")),
        }
    }

    if !args.iter().any(|arg| arg == "--font") {
        let _ = renderer.fonts_mut().load_system_default();
    }
    let png = renderer.render_png(&scene, &textures)
        .map_err(|error| format!("render failed: {error}"))?;
    fs::write(output_path, &png).map_err(|error| format!("cannot write {output_path}: {error}"))?;
    println!("rendered {}x{} PNG ({} bytes) to {}", scene.width, scene.height, png.len(), output_path);
    Ok(())
}

fn parse_asset_spec(spec: &str) -> Result<(&str, &Path), String> {
    let (id, path) = spec.split_once('=')
        .ok_or("asset must use ID=PATH syntax")?;
    if id.trim().is_empty() || id.len() > 128 || path.trim().is_empty() {
        return Err("asset ID and path must be non-empty; asset ID is limited to 128 bytes".into());
    }
    Ok((id, Path::new(path)))
}

fn validate_plugin(manifest_path: &str, wasm_path: &str) -> Result<(), String> {
    let manifest = read_bounded(manifest_path, 16 * 1024, "plugin manifest")?;
    let wasm = read_bounded(wasm_path, MAX_WASM_BYTES, "Wasm module")?;
    let manifest = std::str::from_utf8(&manifest).map_err(|error| format!("manifest is not UTF-8: {error}"))?;
    let plugin = WasmTranslator::load(manifest, &wasm, PluginLimits::default())
        .map_err(|error| format!("plugin validation failed: {error}"))?;
    println!("valid FUTR Wasm translator");
    println!("  id      : {}", plugin.manifest().id);
    println!("  version : {}", plugin.manifest().version);
    println!("  sources : {}", plugin.manifest().supported_sources.len());
    Ok(())
}

fn proxy_ping(address: &str) -> Result<(), String> {
    let address: SocketAddr = address.parse()
        .map_err(|error| format!("invalid socket address: {error}"))?;
    let mut client = ProxyClient::new(address).with_timeout(Duration::from_secs(5));
    if let Ok(token) = env::var("FUTR_PROXY_TOKEN") {
        client = client.with_token(token);
    }
    if !address.ip().is_loopback() {
        let ca_path = env::var("FUTR_PROXY_CA")
            .map_err(|_| "remote proxy ping requires FUTR_PROXY_CA with a trusted PEM CA bundle".to_owned())?;
        let server_name = env::var("FUTR_PROXY_SERVER_NAME")
            .map_err(|_| "remote proxy ping requires FUTR_PROXY_SERVER_NAME matching the server certificate".to_owned())?;
        let ca = read_bounded(&ca_path, 4 * 1024 * 1024, "proxy CA bundle")?;
        client = client.with_tls_root_pem(server_name, &ca)
            .map_err(|error| format!("cannot configure proxy TLS: {error}"))?;
    }
    if client.ping().map_err(|error| format!("proxy ping failed: {error}"))? {
        println!("FUTR proxy {} is reachable (protocol v1)", address);
        Ok(())
    } else {
        Err("proxy returned an unsuccessful ping".into())
    }
}

fn proxy_serve(address: &str) -> Result<(), String> {
    let address: SocketAddr = address.parse()
        .map_err(|error| format!("invalid bind address: {error}"))?;
    eprintln!("starting FUTR proxy on {address}");
    ProxyServer::new(address).serve().map_err(|error| format!("proxy server stopped: {error}"))
}

fn print_help() {
    println!("FUTR — Universal Translator & Renderer");
    println!();
    println!("Usage:");
    println!("  futr help");
    println!("  futr version");
    println!("  futr validate <scene.json>");
    println!("  futr render <scene.json> <output.png> [--font <font.ttf>] [--asset <ID=PATH> ...]");
    println!("  futr inspect-replay <capture.futr-replay.json>");
    println!("  futr plugin-check <plugin.manifest.json> <plugin.wasm>");
    println!("  futr proxy-ping <host:port>");
    println!("  futr proxy-serve <bind-address:port>");
    println!();
    println!("Remote proxy ping reads FUTR_PROXY_CA, FUTR_PROXY_SERVER_NAME and FUTR_PROXY_TOKEN from the environment.");
    println!("Remote proxy serving requires FUTR_ALLOW_REMOTE=true, FUTR_PROXY_TLS_CERT, FUTR_PROXY_TLS_KEY and FUTR_PROXY_TOKEN.");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_asset_id_and_path_without_losing_equals_in_path() {
        let (id, path) = parse_asset_spec("background=./assets/landscape=wide.png").unwrap();
        assert_eq!(id, "background");
        assert_eq!(path, Path::new("./assets/landscape=wide.png"));
    }

    #[test]
    fn rejects_invalid_asset_specs() {
        assert!(parse_asset_spec("missing-separator").is_err());
        assert!(parse_asset_spec("=texture.png").is_err());
        assert!(parse_asset_spec("texture=").is_err());
        assert!(parse_asset_spec(&"x".repeat(129)).is_err());
    }
}
