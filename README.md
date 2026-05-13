# 工业边缘网关配置系统

基于 Rust 全栈技术构建的工业边缘网关配置管理系统。

## 技术栈

### 后端
- **Axum**: 高性能 Web 框架
- **Tokio**: 异步运行时
- **Serde**: 序列化/反序列化
- **Toml**: 配置文件解析
- **tower-http**: CORS 和静态文件服务

### 前端
- **Yew**: Rust WebAssembly 框架
- **gloo-net**: HTTP 客户端
- **Trunk**: WASM 构建工具
- **WebAssembly**: 纯 Rust 编译，无 JavaScript 框架依赖

## 功能特性

1. **网络配置**: IP 地址、子网掩码、网关、DNS
2. **MQTT 配置**: 服务器地址、端口、认证信息、客户端 ID、主题前缀
3. **Modbus 配置**: 启用开关、从站 ID、波特率、校验位、停止位
4. **日志配置**: 日志级别、文件路径、最大大小

## 快速开始

### 环境准备

1. 安装 Rust: https://www.rust-lang.org/tools/install
2. 安装 Trunk:
   ```bash
   cargo install trunk
   ```
3. 安装 wasm32 目标:
   ```bash
   rustup target add wasm32-unknown-unknown
   ```

### 构建并运行

#### 1. 构建前端

在 `frontend` 目录下执行:

```bash
cd frontend
trunk build --release
```

#### 2. 运行后端

在 `backend` 目录下执行:

```bash
cd backend
cargo run --release
```

#### 3. 访问应用

打开浏览器访问: http://localhost:3000

## 项目结构

```
.
├── Cargo.toml              # 工作空间配置
├── config.toml             # 网关配置文件
├── backend/                # 后端 Axum 服务
│   ├── Cargo.toml
│   └── src/
│       └── main.rs
└── frontend/               # 前端 Yew 应用
    ├── Cargo.toml
    ├── Trunk.toml
    ├── index.html
    └── src/
        └── lib.rs
```

## API 接口

### GET /api/config

获取当前配置，返回 JSON 格式。

### POST /api/config

保存配置，接收 JSON 格式的配置数据。

## CORS 配置

后端已配置 CORS，允许来自 `http://localhost:8080` 的请求，支持:
- GET, POST, OPTIONS 方法
- Content-Type 请求头

## 静态文件服务

后端自动提供前端打包后的静态文件，支持 `application/wasm` MIME 类型。
