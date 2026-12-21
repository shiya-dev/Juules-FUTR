use futr_proxy::{ProxyError,ProxyServer,DEFAULT_PORT};
use std::net::{IpAddr,Ipv4Addr,SocketAddr};

fn main(){
    if let Err(error)=run(){eprintln!("futr-proxy: {error}");std::process::exit(1);}
}
fn run()->Result<(),ProxyError>{
    let mut host=IpAddr::V4(Ipv4Addr::LOCALHOST);
    let mut port=DEFAULT_PORT;
    let args:Vec<String>=std::env::args().skip(1).collect();
    let mut i=0;
    while i<args.len(){
        match args[i].as_str(){
            "--host"=>{i+=1;let value=args.get(i).ok_or_else(||ProxyError::Protocol("--host requires an IP address".into()))?;host=value.parse().map_err(|_|ProxyError::Protocol("invalid --host IP address".into()))?;}
            "--port"=>{i+=1;let value=args.get(i).ok_or_else(||ProxyError::Protocol("--port requires a port".into()))?;port=value.parse().map_err(|_|ProxyError::Protocol("invalid --port value".into()))?;}
            "--help"|"-h"=>{println!("Usage: futr-proxy [--host 127.0.0.1] [--port 18765]\nRemote binding requires FUTR_ALLOW_REMOTE=true.");return Ok(());}
            other=>return Err(ProxyError::Protocol(format!("unknown argument: {other}"))),
        }
        i+=1;
    }
    ProxyServer::new(SocketAddr::new(host,port)).serve()
}
