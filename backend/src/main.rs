use axum::{
    body::Body,
    extract::State,
    http::{HeaderValue, Method, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use axum_extra::TypedHeader;
use axum_extra::sse::{Event, Sse};
use futures_util::stream::{Stream, StreamExt};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::fs::File;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio_stream::wrappers::LinesStream;
use tower_http::cors::CorsLayer;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct GatewayConfig {
    pub network: NetworkConfig,
    pub mqtt: MqttConfig,
    pub modbus: ModbusConfig,
    pub logging: LoggingConfig,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct NetworkConfig {
    pub ip_address: String,
    pub subnet_mask: String,
    pub gateway: String,
    pub dns: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MqttConfig {
    pub broker: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub client_id: String,
    pub topic_prefix: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ModbusConfig {
    pub enabled: bool,
    pub slave_id: u8,
    pub baud_rate: u32,
    pub parity: String,
    pub stop_bits: u8,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LoggingConfig {
    pub level: String,
    pub file_path: String,
    pub max_size: u64,
}

struct AppState {
    config_path: PathBuf,
    static_dir: PathBuf,
}

async fn serve_static(uri: Uri, State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let path = uri.path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    let file_path = state.static_dir.join(path);

    if !file_path.exists() || !file_path.is_file() {
        let index_path = state.static_dir.join("index.html");
        if index_path.exists() {
            return serve_file(&index_path).await;
        }
        return (StatusCode::NOT_FOUND, "Not Found").into_response();
    }

    serve_file(&file_path).await
}

async fn serve_file(path: &PathBuf) -> Response {
    match tokio::fs::read(path).await {
        Ok(contents) => {
            let mime = match path.extension().and_then(|ext| ext.to_str()) {
                Some("wasm") => "application/wasm",
                Some("js") => "text/javascript",
                Some("css") => "text/css",
                Some("html") => "text/html",
                Some("json") => "application/json",
                Some("png") => "image/png",
                Some("jpg") | Some("jpeg") => "image/jpeg",
                Some("svg") => "image/svg+xml",
                Some("ico") => "image/x-icon",
                _ => "application/octet-stream",
            };
            Response::builder()
                .header("Content-Type", mime)
                .body(Body::from(contents))
                .unwrap_or_else(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error").into_response())
        }
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error").into_response(),
    }
}

async fn log_stream(
    TypedHeader(user_agent): TypedHeader<headers::UserAgent>,
) -> Sse<impl Stream<Item = Result<Event, axum::Error>>> {
    println!("SSE connection from: {}", user_agent.as_str());

    let log_path = "/var/log/syslog";
    let fallback_path = "../gateway.log";

    let path = if PathBuf::from(log_path).exists() {
        log_path
    } else {
        if !PathBuf::from(fallback_path).exists() {
            let _ = tokio::fs::write(fallback_path, "=== 模拟系统日志 ===\n").await;
        }
        fallback_path
    };

    let stream = async_stream::stream! {
        let file = match File::open(path).await {
            Ok(f) => f,
            Err(e) => {
                yield Ok(Event::default().data(format!("无法打开日志文件: {}", e)));
                return;
            }
        };

        let reader = BufReader::new(file);
        let mut lines = LinesStream::new(reader.lines()).skip(0);

        while let Some(line) = lines.next().await {
            match line {
                Ok(line) => {
                    yield Ok(Event::default().data(line));
                }
                Err(e) => {
                    yield Ok(Event::default().data(format!("读取错误: {}", e)));
                }
            }
        }

        let mut interval = tokio::time::interval(Duration::from_secs(1));
        loop {
            interval.tick().await;
            let timestamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
            yield Ok(Event::default().data(format!("[{}] 心跳 - 日志监控中...", timestamp)));
        }
    };

    Sse::new(stream).keep_alive(
        axum_extra::sse::KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text("keep-alive"),
    )
}

async fn get_config(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    match fs::read_to_string(&state.config_path) {
        Ok(content) => match toml::from_str::<GatewayConfig>(&content) {
            Ok(config) => Json(config).into_response(),
            Err(e) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to parse config: {}", e),
            )
                .into_response(),
        },
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to read config: {}", e),
        )
            .into_response(),
    }
}

async fn save_config(
    State(state): State<Arc<AppState>>,
    Json(config): Json<GatewayConfig>,
) -> impl IntoResponse {
    match toml::to_string_pretty(&config) {
        Ok(toml_content) => match fs::write(&state.config_path, toml_content) {
            Ok(_) => (StatusCode::OK, "Config saved successfully").into_response(),
            Err(e) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to write config: {}", e),
            )
                .into_response(),
        },
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to serialize config: {}", e),
        )
            .into_response(),
    }
}

#[tokio::main]
async fn main() {
    let config_path = PathBuf::from("../config.toml");
    let static_dir = PathBuf::from("../frontend/dist");

    if !config_path.exists() {
        let default_config = GatewayConfig {
            network: NetworkConfig {
                ip_address: "192.168.1.100".to_string(),
                subnet_mask: "255.255.255.0".to_string(),
                gateway: "192.168.1.1".to_string(),
                dns: "8.8.8.8".to_string(),
            },
            mqtt: MqttConfig {
                broker: "mqtt.example.com".to_string(),
                port: 1883,
                username: "user".to_string(),
                password: "pass".to_string(),
                client_id: "edge-gateway-001".to_string(),
                topic_prefix: "industrial/gateway".to_string(),
            },
            modbus: ModbusConfig {
                enabled: true,
                slave_id: 1,
                baud_rate: 9600,
                parity: "N".to_string(),
                stop_bits: 1,
            },
            logging: LoggingConfig {
                level: "info".to_string(),
                file_path: "/var/log/gateway.log".to_string(),
                max_size: 10485760,
            },
        };
        let toml_content = toml::to_string_pretty(&default_config).unwrap();
        fs::write(&config_path, toml_content).unwrap();
        println!("Created default config.toml");
    }

    let state = Arc::new(AppState { config_path, static_dir });

    let cors = CorsLayer::new()
        .allow_origin("http://localhost:8080".parse::<HeaderValue>().unwrap())
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_headers([axum::http::header::CONTENT_TYPE]);

    let app = Router::new()
        .route("/api/config", get(get_config))
        .route("/api/config", post(save_config))
        .route("/api/logs/stream", get(log_stream))
        .fallback(get(serve_static))
        .layer(cors)
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    println!("Server running on http://localhost:3000");
    axum::serve(listener, app).await.unwrap();
}
