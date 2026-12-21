//! Local-first TCP JSON-lines proxy.
//!
//! The default listener is loopback-only. Remote binding requires the
//! explicit FUTR_ALLOW_REMOTE=true environment variable; the alpha protocol
//! intentionally does not claim authentication or transport encryption.

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use futr_engine::{FrameRenderer, TextureStore};
use futr_ir::Scene;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use rustls::pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, ServerConfig, ServerConnection, StreamOwned};
use subtle::ConstantTimeEq;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub const DEFAULT_PORT: u16 = 18_765;
pub const PROTOCOL_VERSION: u32 = 1;
const MIN_TOKEN_BYTES: usize = 32;
const MAX_TOKEN_BYTES: usize = 256;
pub const MAX_REQUEST_BYTES: usize = 24 * 1024 * 1024;
pub const MAX_RESPONSE_BYTES: usize = 24 * 1024 * 1024;
const MAX_CONNECTIONS: usize = 8;
const MAX_ASSETS: usize = 128;
const MAX_ASSET_BYTES: usize = 4 * 1024 * 1024;
const MAX_TOTAL_ASSET_BYTES: usize = 16 * 1024 * 1024;
const IO_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug)]
pub enum ProxyError {
    Io(io::Error),
    Protocol(String),
    Authentication(String),
    Tls(String),
    Render(String),
}
impl std::fmt::Display for ProxyError {
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result{
        match self{
            Self::Io(e)=>write!(f,"proxy I/O error: {e}"),
            Self::Protocol(e)=>write!(f,"proxy protocol error: {e}"),
            Self::Authentication(e)=>write!(f,"proxy authentication failed: {e}"),
            Self::Tls(e)=>write!(f,"proxy TLS error: {e}"),
            Self::Render(e)=>write!(f,"render error: {e}"),
        }
    }
}
impl std::error::Error for ProxyError{}
impl From<io::Error> for ProxyError{fn from(value:io::Error)->Self{Self::Io(value)}}

pub struct ProxyServer {
    address: SocketAddr,
    renderer: FrameRenderer,
}
impl ProxyServer {
    pub fn new(address: SocketAddr) -> Self {
        let mut renderer=FrameRenderer::new();
        let custom_font_loaded = std::env::var("FUTR_FONT_PATH")
            .ok()
            .and_then(|path| std::fs::read(path).ok())
            .is_some_and(|bytes| renderer.fonts_mut().insert("SansSerif", &bytes).is_ok());
        if !custom_font_loaded {
            let _ = renderer.fonts_mut().load_system_default();
        }
        Self{address,renderer}
    }
    pub fn local_default(port:u16)->Self{Self::new(SocketAddr::new(IpAddr::V4(std::net::Ipv4Addr::LOCALHOST),port))}
    pub fn address(&self)->SocketAddr{self.address}
    pub fn serve(self)->Result<(),ProxyError>{
        self.serve_with_shutdown(Arc::new(AtomicBool::new(false)))
    }
    pub fn serve_with_shutdown(self,shutdown:Arc<AtomicBool>)->Result<(),ProxyError>{
        let security=ServerSecurity::from_environment(self.address)?;
        let listener=TcpListener::bind(self.address)?;
        listener.set_nonblocking(true)?;
        eprintln!("FUTR Rust proxy listening on {}",listener.local_addr()?);
        let active=Arc::new(AtomicUsize::new(0));
        let renderer=Arc::new(self.renderer);
        while !shutdown.load(Ordering::Acquire) {
            match listener.accept(){
                Ok((stream,_peer))=>{
                    if active.fetch_add(1,Ordering::AcqRel)>=MAX_CONNECTIONS{
                        active.fetch_sub(1,Ordering::AcqRel);
                        drop(stream);
                        continue;
                    }
                    if stream.set_read_timeout(Some(IO_TIMEOUT)).is_err()
                        || stream.set_write_timeout(Some(IO_TIMEOUT)).is_err()
                    {
                        active.fetch_sub(1,Ordering::AcqRel);
                        drop(stream);
                        continue;
                    }
                    let active=Arc::clone(&active);
                    let renderer=Arc::clone(&renderer);
                    let token=security.token.clone();
                    let tls=security.tls.clone();
                    let _worker=std::thread::spawn(move||{
                        let _slot=ConnectionSlot(active);
                        if let Some(config)=tls {
                            match ServerConnection::new(config) {
                                Ok(connection)=> {
                                    let stream=StreamOwned::new(connection,stream);
                                    let _=handle_connection(stream,&renderer,token);
                                }
                                Err(error)=>eprintln!("FUTR TLS connection setup failed: {error}"),
                            }
                        } else {
                            let _=handle_connection(stream,&renderer,token);
                        }
                    });
                }
                Err(error) if error.kind()==io::ErrorKind::WouldBlock=>{
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(error)=>return Err(ProxyError::Io(error)),
            }
        }
        while active.load(Ordering::Acquire)>0 {
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }
}

struct ConnectionSlot(Arc<AtomicUsize>);
impl Drop for ConnectionSlot{fn drop(&mut self){self.0.fetch_sub(1,Ordering::AcqRel);}}

fn handle_connection(mut stream:TcpStream,renderer:&FrameRenderer)->Result<(),ProxyError>{
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))?;
    let mut reader=BufReader::new(stream.try_clone()?);
    loop{
        let Some(line)=read_bounded_line(&mut reader,MAX_REQUEST_BYTES)? else{return Ok(());};
        let response=match process_request(&line,renderer){
            Ok(value)=>value,
            Err(error)=>json!({"ok":false,"error":safe_error(&error)}),
        };
        let mut bytes=serde_json::to_vec(&response).map_err(|e|ProxyError::Protocol(e.to_string()))?;
        if bytes.len()>MAX_RESPONSE_BYTES{return Err(ProxyError::Protocol("response exceeds size limit".into()));}
        bytes.push(b'\n');
        stream.write_all(&bytes)?;
        stream.flush()?;
    }
}

fn read_bounded_line(reader:&mut impl BufRead,maximum:usize)->Result<Option<Vec<u8>>,ProxyError>{
    let mut line=Vec::new();
    loop{
        let (take,has_newline,chunk)={
            let available=reader.fill_buf()?;
            if available.is_empty(){
                return if line.is_empty(){Ok(None)}else{Ok(Some(line))};
            }
            let position=available.iter().position(|byte|*byte==b'\n');
            let take=position.unwrap_or(available.len());
            if line.len().saturating_add(take)>maximum{return Err(ProxyError::Protocol("request exceeds maximum line size".into()));}
            (take,position.is_some(),available[..take].to_vec())
        };
        line.extend_from_slice(&chunk);
        reader.consume(take+usize::from(has_newline));
        if has_newline{
            if line.last()==Some(&b'\r'){line.pop();}
            return Ok(Some(line));
        }
    }
}

fn process_request(bytes:&[u8],renderer:&FrameRenderer)->Result<Value,ProxyError>{
    let request:Value=serde_json::from_slice(bytes).map_err(|e|ProxyError::Protocol(format!("invalid JSON: {e}")))?;
    let object=request.as_object().ok_or_else(||ProxyError::Protocol("request must be a JSON object".into()))?;
    match object.get("op").and_then(Value::as_str){
        Some("ping")=>Ok(json!({"ok":true,"protocol":1,"engine":"futr-rust-render-proxy/0.3.0-alpha"})),
        Some("render")=>{
            let raw_scene=object.get("scene").ok_or_else(||ProxyError::Protocol("scene is required".into()))?;
            let scene_json=serde_json::to_string(raw_scene).map_err(|e|ProxyError::Protocol(e.to_string()))?;
            let scene=Scene::from_json(&scene_json).map_err(|e|ProxyError::Protocol(e.to_string()))?;
            let textures=decode_assets(object.get("assets"))?;
            let png=renderer.render_png(&scene,&textures).map_err(|e|ProxyError::Render(e.to_string()))?;
            if png.len()>16*1024*1024{return Err(ProxyError::Protocol("rendered PNG exceeds response limit".into()));}
            Ok(json!({
                "ok":true,"protocol":1,"width":scene.width,"height":scene.height,
                "format":"png","image":BASE64.encode(png)
            }))
        }
        Some(other)=>Err(ProxyError::Protocol(format!("unknown proxy operation: {other}"))),
        None=>Err(ProxyError::Protocol("op must be a string".into())),
    }
}

fn decode_assets(raw:Option<&Value>)->Result<TextureStore,ProxyError>{
    let mut textures=TextureStore::new();
    let Some(raw)=raw else{return Ok(textures);};
    let assets=raw.as_object().ok_or_else(||ProxyError::Protocol("assets must be an object".into()))?;
    if assets.len()>MAX_ASSETS{return Err(ProxyError::Protocol("too many assets".into()));}
    let mut total=0usize;
    for (id,value) in assets{
        let encoded=value.as_str().ok_or_else(||ProxyError::Protocol("asset values must be base64 strings".into()))?;
        if id.trim().is_empty()||id.len()>128{return Err(ProxyError::Protocol("asset ID outside supported range".into()));}
        if encoded.len()>MAX_ASSET_BYTES.div_ceil(3) * 4{return Err(ProxyError::Protocol(format!("asset {id:?} exceeds size limit")));}
        let bytes=BASE64.decode(encoded).map_err(|_|ProxyError::Protocol(format!("asset {id:?} contains invalid base64")))?;
        if bytes.is_empty()||bytes.len()>MAX_ASSET_BYTES{return Err(ProxyError::Protocol(format!("asset {id:?} outside byte limit")));}
        total=total.checked_add(bytes.len()).ok_or_else(||ProxyError::Protocol("total asset size overflow".into()))?;
        if total>MAX_TOTAL_ASSET_BYTES{return Err(ProxyError::Protocol("combined assets exceed size limit".into()));}
        textures.insert_encoded(id.clone(),&bytes).map_err(|e|ProxyError::Protocol(e.to_string()))?;
    }
    Ok(textures)
}

fn safe_error(error:&ProxyError)->String{
    let message=error.to_string();
    message.chars().take(240).collect()
}

pub struct ProxyClient {
    address:SocketAddr,
    timeout:Duration,
}
impl ProxyClient{
    pub fn new(address:SocketAddr)->Self{Self{address,timeout:IO_TIMEOUT}}
    pub fn with_timeout(mut self,timeout:Duration)->Self{self.timeout=timeout;self}
    pub fn ping(&self)->Result<bool,ProxyError>{
        let response=self.exchange(&json!({"op":"ping"}))?;
        Ok(response.get("ok").and_then(Value::as_bool)==Some(true))
    }
    pub fn render_png(&self,scene:&Scene,assets:&BTreeMap<String,Vec<u8>>)->Result<Vec<u8>,ProxyError>{
        let scene_value:Value=serde_json::from_str(&scene.to_json().map_err(|e|ProxyError::Protocol(e.to_string()))?)
            .map_err(|e|ProxyError::Protocol(e.to_string()))?;
        if assets.len() > MAX_ASSETS {
            return Err(ProxyError::Protocol("too many assets".into()));
        }
        let mut encoded=Map::new();
        let mut total=0usize;
        for (id,bytes) in assets{
            if id.trim().is_empty() || id.len()>128 || bytes.is_empty() || bytes.len()>MAX_ASSET_BYTES {
                return Err(ProxyError::Protocol(format!("asset {id:?} outside size limit")));
            }
            total=total.checked_add(bytes.len()).ok_or_else(||ProxyError::Protocol("asset byte count overflow".into()))?;
            if total>MAX_TOTAL_ASSET_BYTES {
                return Err(ProxyError::Protocol("combined assets exceed size limit".into()));
            }
            encoded.insert(id.clone(),Value::String(BASE64.encode(bytes)));
        }
        let request=json!({"op":"render","scene":scene_value,"assets":encoded});
        let response=self.exchange(&request)?;
        if response.get("ok").and_then(Value::as_bool)!=Some(true){
            return Err(ProxyError::Protocol(response.get("error").and_then(Value::as_str).unwrap_or("render request failed").to_owned()));
        }
        if response.get("format").and_then(Value::as_str)!=Some("png"){return Err(ProxyError::Protocol("proxy returned an unexpected image format".into()));}
        if response.get("width").and_then(Value::as_u64)!=Some(u64::from(scene.width))
            || response.get("height").and_then(Value::as_u64)!=Some(u64::from(scene.height)) {
            return Err(ProxyError::Protocol("proxy returned unexpected image dimensions".into()));
        }
        let encoded=response.get("image").and_then(Value::as_str).ok_or_else(||ProxyError::Protocol("proxy response is missing image data".into()))?;
        let png=BASE64.decode(encoded).map_err(|_|ProxyError::Protocol("proxy returned invalid base64 image data".into()))?;
        if png.len()>16*1024*1024 {
            return Err(ProxyError::Protocol("proxy image exceeds 16 MiB limit".into()));
        }
        if png.get(..8)!=Some(&[0x89,80,78,71,13,10,26,10]) {
            return Err(ProxyError::Protocol("proxy response does not contain a PNG image".into()));
        }
        Ok(png)
    }
    fn exchange(&self,request:&Value)->Result<Value,ProxyError>{
        let mut stream=TcpStream::connect_timeout(&self.address,self.timeout)?;
        stream.set_read_timeout(Some(self.timeout))?;
        stream.set_write_timeout(Some(self.timeout))?;
        let mut bytes=serde_json::to_vec(request).map_err(|e|ProxyError::Protocol(e.to_string()))?;
        if bytes.len()>MAX_REQUEST_BYTES{return Err(ProxyError::Protocol("request exceeds size limit".into()));}
        bytes.push(b'\n');
        stream.write_all(&bytes)?;stream.flush()?;
        let mut reader=BufReader::new(stream);
        let line=read_bounded_line(&mut reader,MAX_RESPONSE_BYTES)?.ok_or_else(||ProxyError::Protocol("proxy closed without a response".into()))?;
        serde_json::from_slice(&line).map_err(|e|ProxyError::Protocol(format!("proxy returned malformed JSON: {e}")))
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn supports_ping_and_rejects_bad_requests(){
        let renderer=FrameRenderer::new();
        assert_eq!(process_request(br#"{"op":"ping"}"#,&renderer).unwrap()["protocol"],1);
        assert!(process_request(br#"{"op":"runCode"}"#,&renderer).is_err());
        assert!(process_request(b"{bad",&renderer).is_err());
    }
    #[test]
    fn bounded_reader_rejects_oversized_line(){
        let mut reader=BufReader::new(&b"abcdef\n"[..]);
        assert!(read_bounded_line(&mut reader,3).is_err());
    }
    #[test]
    fn tcp_client_can_ping_and_render_a_png(){
        let probe=TcpListener::bind((std::net::Ipv4Addr::LOCALHOST,0)).unwrap();
        let address=probe.local_addr().unwrap();
        drop(probe);
        let shutdown=Arc::new(AtomicBool::new(false));
        let signal=Arc::clone(&shutdown);
        let server=ProxyServer::new(address);
        let worker=std::thread::spawn(move||server.serve_with_shutdown(signal));
        let client=ProxyClient::new(address).with_timeout(Duration::from_secs(2));
        let mut ready=false;
        for _ in 0..100{
            if client.ping().unwrap_or(false){ready=true;break;}
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(ready,"proxy did not start accepting connections");
        let scene=Scene::new(3,2,vec![futr_ir::RenderCommand::FillRect{x:0.0,y:0.0,width:3.0,height:2.0,argb:-1}]).unwrap();
        let png=client.render_png(&scene,&BTreeMap::new()).unwrap();
        assert_eq!(&png[..8], &[0x89, 80, 78, 71, 13, 10, 26, 10]);
        shutdown.store(true,Ordering::Release);
        worker.join().unwrap().unwrap();
    }
}
