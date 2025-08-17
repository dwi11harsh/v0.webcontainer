#![allow(private_interfaces)]
#![allow(unused)]

use crate::types::{PortEvent, PortEventType, WebContainerError};

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use tokio::net::TcpSocket;
use tokio::sync::broadcast;
use wasm_bindgen::prelude::*;

pub struct PortMonitor {
    active_ports: Arc<Mutex<HashMap<u16, PortInfo>>>,
    event_sender: broadcast::Sender<PortEvent>,
    port_checker: Option<tokio::task::JoinHandle<()>>,
}

#[derive(Debug, Clone)]
struct PortInfo {
    port: u16,
    url: Option<String>,
    is_open: bool,
}

impl PortMonitor {
    pub fn new() -> Self {
        let (event_sender, _) = broadcast::channel(100);
        
        Self {
            active_ports: Arc::new(Mutex::new(HashMap::new())),
            event_sender,
            port_checker: None,
        }
    }

    pub fn start_monitoring(&mut self) -> Result<(), WebContainerError> {
        let active_ports = self.active_ports.clone();
        let event_sender = self.event_sender.clone();

        let handle = tokio::spawn(async move {
            let mut interval = tokio::time::interval(tokio::time::Duration::from_secs(1));
            
            loop {
                interval.tick().await;
                
                // Collect ports to check
                let ports_to_check: Vec<(u16, PortInfo)> = {
                    let ports = active_ports.lock().unwrap();
                    ports.iter().map(|(port, info)| (*port, info.clone())).collect()
                };
                
                let mut updated_ports = Vec::new();

                for (port, mut port_info) in ports_to_check {
                    let is_open = Self::check_port_open(port).await;
                    
                    if is_open != port_info.is_open {
                        port_info.is_open = is_open;
                        updated_ports.push((port, port_info.clone()));
                        
                        // Update the stored port info
                        let mut ports = active_ports.lock().unwrap();
                        if let Some(stored_info) = ports.get_mut(&port) {
                            stored_info.is_open = is_open;
                        }
                    }
                }

                // Send events for updated ports
                for (port, port_info) in updated_ports {
                    let event_type = if port_info.is_open {
                        PortEventType::Open
                    } else {
                        PortEventType::Close
                    };

                    let event = PortEvent {
                        port,
                        event_type,
                        url: port_info.url.clone(),
                    };

                    let _ = event_sender.send(event);
                }
            }
        });

        self.port_checker = Some(handle);
        Ok(())
    }

    pub async fn check_port_open(port: u16) -> bool {
        // Try to bind to the port to see if it's in use
        match TcpSocket::new_v4() {
            Ok(socket) => {
                match socket.bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port)) {
                    Ok(_) => {
                        // Port is available (not in use)
                        false
                    }
                    Err(_) => {
                        // Port is in use (open)
                        true
                    }
                }
            }
            Err(_) => false,
        }
    }

    pub fn register_port(&self, port: u16, url: Option<String>) -> Result<(), WebContainerError> {
        let mut ports = self.active_ports.lock().unwrap();
        
        if !ports.contains_key(&port) {
            ports.insert(port, PortInfo {
                port,
                url,
                is_open: false,
            });
        }

        Ok(())
    }

    pub fn unregister_port(&self, port: u16) -> Result<(), WebContainerError> {
        let mut ports = self.active_ports.lock().unwrap();
        ports.remove(&port);
        Ok(())
    }

    pub fn subscribe(&self) -> broadcast::Receiver<PortEvent> {
        self.event_sender.subscribe()
    }

    pub fn get_active_ports(&self) -> Vec<PortInfo> {
        let ports = self.active_ports.lock().unwrap();
        ports.values().cloned().collect()
    }
}

// JavaScript bindings for port monitoring
#[wasm_bindgen]
pub struct PortMonitorJS {
    inner: PortMonitor,
    event_target: web_sys::EventTarget,
}

#[wasm_bindgen]
impl PortMonitorJS {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        let inner = PortMonitor::new();
        let event_target = web_sys::EventTarget::new().unwrap();
        
        Self {
            inner,
            event_target,
        }
    }

    #[wasm_bindgen]
    pub fn start_monitoring(&mut self) -> Result<(), JsValue> {
        self.inner.start_monitoring()
            .map_err(|e| JsValue::from(e))
    }

    #[wasm_bindgen]
    pub fn register_port(&self, port: u16, url: Option<String>) -> Result<(), JsValue> {
        self.inner.register_port(port, url)
            .map_err(|e| JsValue::from(e))
    }

    #[wasm_bindgen]
    pub fn unregister_port(&self, port: u16) -> Result<(), JsValue> {
        self.inner.unregister_port(port)
            .map_err(|e| JsValue::from(e))
    }

    #[wasm_bindgen]
    pub fn on(&self, event_type: &str, callback: js_sys::Function) {
        if event_type == "port" {
            let callback = callback.clone();
            let mut receiver = self.inner.subscribe();
            
            wasm_bindgen_futures::spawn_local(async move {
                while let Ok(event) = receiver.recv().await {
                    let event_type_str = match event.event_type {
                        PortEventType::Open => "open",
                        PortEventType::Close => "close",
                    };
                    
                    // Call the JavaScript callback with port, type, and url
                    let _ = callback.call3(
                        &JsValue::undefined(),
                        &(event.port as f64).into(),
                        &event_type_str.into(),
                        &event.url.unwrap_or_default().into(),
                    );
                }
            });
        }
    }

    #[wasm_bindgen]
    pub fn get_active_ports(&self) -> js_sys::Array {
        let ports = self.inner.get_active_ports();
        let array = js_sys::Array::new();
        
        for port_info in ports {
            let obj = js_sys::Object::new();
            js_sys::Reflect::set(&obj, &"port".into(), &(port_info.port as f64).into()).unwrap();
            js_sys::Reflect::set(&obj, &"isOpen".into(), &port_info.is_open.into()).unwrap();
            if let Some(url) = port_info.url {
                js_sys::Reflect::set(&obj, &"url".into(), &url.into()).unwrap();
            }
            array.push(&obj);
        }
        
        array
    }
}
