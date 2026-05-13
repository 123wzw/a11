use gloo_net::http::Request;
use serde::{Deserialize, Serialize};
use wasm_bindgen::{JsCast, Closure};
use web_sys::{HtmlInputElement, EventSource};
use yew::prelude::*;

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct GatewayConfig {
    pub network: NetworkConfig,
    pub mqtt: MqttConfig,
    pub modbus: ModbusConfig,
    pub logging: LoggingConfig,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct NetworkConfig {
    pub ip_address: String,
    pub subnet_mask: String,
    pub gateway: String,
    pub dns: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct MqttConfig {
    pub broker: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub client_id: String,
    pub topic_prefix: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct ModbusConfig {
    pub enabled: bool,
    pub slave_id: u8,
    pub baud_rate: u32,
    pub parity: String,
    pub stop_bits: u8,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct LoggingConfig {
    pub level: String,
    pub file_path: String,
    pub max_size: u64,
}

#[function_component(App)]
fn app() -> Html {
    let config = use_state(|| None::<GatewayConfig>);
    let loading = use_state(|| true);
    let saving = use_state(|| false);
    let message = use_state(|| None::<(String, bool)>);
    
    let logs = use_state(|| Vec::new());
    let connected = use_state(|| false);
    let auto_scroll = use_state(|| true);
    let log_container_ref = use_node_ref();

    {
        let config = config.clone();
        let loading = loading.clone();
        let message = message.clone();
        use_effect_with((), move |_| {
            wasm_bindgen_futures::spawn_local(async move {
                match Request::get("/api/config").send().await {
                    Ok(response) => {
                        if response.ok() {
                            match response.json::<GatewayConfig>().await {
                                Ok(data) => {
                                    config.set(Some(data));
                                }
                                Err(e) => {
                                    message.set(Some((format!("解析配置失败: {}", e), false)));
                                }
                            }
                        } else {
                            message.set(Some((format!("服务器错误: {}", response.status()), false)));
                        }
                    }
                    Err(e) => {
                        message.set(Some((format!("网络请求失败: {}", e), false)));
                    }
                }
                loading.set(false);
            });
            || ()
        });
    }

    {
        let logs = logs.clone();
        let connected = connected.clone();
        use_effect_with((), move |_| {
            let es = EventSource::new("/api/logs/stream").ok();
            
            if let Some(es) = es {
                let es_clone = es.clone();
                let logs_clone = logs.clone();
                let connected_clone = connected.clone();
                
                let on_open = Closure::wrap(Box::new(move |_| {
                    connected_clone.set(true);
                }) as Box<dyn FnMut(_)>);
                es.set_onopen(Some(on_open.as_ref().unchecked_ref()));
                on_open.forget();
                
                let on_message = Closure::wrap(Box::new(move |e: web_sys::MessageEvent| {
                    if let Some(data) = e.data().as_string() {
                        let mut current = (*logs_clone).clone();
                        current.push(data);
                        if current.len() > 500 {
                            current.drain(0..100);
                        }
                        logs_clone.set(current);
                    }
                }) as Box<dyn FnMut(_)>);
                es.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
                on_message.forget();
                
                let connected_clone = connected.clone();
                let on_error = Closure::wrap(Box::new(move |_| {
                    connected_clone.set(false);
                }) as Box<dyn FnMut(_)>);
                es.set_onerror(Some(on_error.as_ref().unchecked_ref()));
                on_error.forget();
                
                move || {
                    es_clone.close();
                }
            } else {
                move || {}
            }
        });
    }

    {
        let log_container_ref = log_container_ref.clone();
        let auto_scroll = auto_scroll.clone();
        use_effect_with(logs.clone(), move |_| {
            if *auto_scroll {
                if let Some(el) = log_container_ref.cast::<web_sys::HtmlElement>() {
                    let _ = el.scroll_to_with_x_and_y(0.0, el.scroll_height() as f64);
                }
            }
            || ()
        });
    }

    let on_save = {
        let config = config.clone();
        let saving = saving.clone();
        let message = message.clone();
        Callback::from(move |_| {
            let config = config.clone();
            let saving = saving.clone();
            let message = message.clone();
            wasm_bindgen_futures::spawn_local(async move {
                saving.set(true);
                message.set(None);
                if let Some(cfg) = &*config {
                    match Request::post("/api/config")
                        .json(cfg)
                        .send()
                        .await
                    {
                        Ok(response) => {
                            if response.ok() {
                                message.set(Some(("配置保存成功！".to_string(), true)));
                            } else {
                                message.set(Some((format!("保存失败: {}", response.status()), false)));
                            }
                        }
                        Err(e) => {
                            message.set(Some((format!("网络请求失败: {}", e), false)));
                        }
                    }
                }
                saving.set(false);
            });
        })
    };

    let on_change = {
        let config = config.clone();
        Callback::from(move |(section, field, value): (String, String, String)| {
            if let Some(mut cfg) = (*config).clone() {
                match section.as_str() {
                    "network" => match field.as_str() {
                        "ip_address" => cfg.network.ip_address = value,
                        "subnet_mask" => cfg.network.subnet_mask = value,
                        "gateway" => cfg.network.gateway = value,
                        "dns" => cfg.network.dns = value,
                        _ => {}
                    },
                    "mqtt" => match field.as_str() {
                        "broker" => cfg.mqtt.broker = value,
                        "port" => cfg.mqtt.port = value.parse().unwrap_or_default(),
                        "username" => cfg.mqtt.username = value,
                        "password" => cfg.mqtt.password = value,
                        "client_id" => cfg.mqtt.client_id = value,
                        "topic_prefix" => cfg.mqtt.topic_prefix = value,
                        _ => {}
                    },
                    "modbus" => match field.as_str() {
                        "enabled" => cfg.modbus.enabled = value == "true",
                        "slave_id" => cfg.modbus.slave_id = value.parse().unwrap_or_default(),
                        "baud_rate" => cfg.modbus.baud_rate = value.parse().unwrap_or_default(),
                        "parity" => cfg.modbus.parity = value,
                        "stop_bits" => cfg.modbus.stop_bits = value.parse().unwrap_or_default(),
                        _ => {}
                    },
                    "logging" => match field.as_str() {
                        "level" => cfg.logging.level = value,
                        "file_path" => cfg.logging.file_path = value,
                        "max_size" => cfg.logging.max_size = value.parse().unwrap_or_default(),
                        _ => {}
                    },
                    _ => {}
                }
                config.set(Some(cfg));
            }
        })
    };

    let clear_logs = {
        let logs = logs.clone();
        Callback::from(move |_| {
            logs.set(Vec::new());
        })
    };

    let toggle_auto_scroll = {
        let auto_scroll = auto_scroll.clone();
        Callback::from(move |_| {
            auto_scroll.set(!*auto_scroll);
        })
    };

    if *loading {
        return html! {
            <div class="loading">{"正在加载配置..."}</div>
        };
    }

    let message_html = if let Some((msg, is_success)) = &*message {
        let class = if *is_success { "message success" } else { "message error" };
        html! { <div class={class}>{msg}</div> }
    } else {
        html! {}
    };

    let log_lines = logs.iter().map(|line| {
        html! { <div class="log-line">{line}</div> }
    }).collect::<Html>();

    let status_class = if *connected { "log-status connected" } else { "log-status disconnected" };
    let status_text = if *connected { "已连接" } else { "未连接" };

    if let Some(cfg) = &*config {
        html! {
            <div class="container">
                <div class="header">
                    <h1>{"工业边缘网关配置"}</h1>
                    <p>{"Industrial Edge Gateway Configuration"}</p>
                </div>
                {message_html}

                <div class="section">
                    <h2>{"网络配置"}</h2>
                    <div class="form-row">
                        <InputField label="IP 地址" value={cfg.network.ip_address.clone()} section="network" field="ip_address" on_change={on_change.clone()} />
                        <InputField label="子网掩码" value={cfg.network.subnet_mask.clone()} section="network" field="subnet_mask" on_change={on_change.clone()} />
                    </div>
                    <div class="form-row">
                        <InputField label="网关" value={cfg.network.gateway.clone()} section="network" field="gateway" on_change={on_change.clone()} />
                        <InputField label="DNS 服务器" value={cfg.network.dns.clone()} section="network" field="dns" on_change={on_change.clone()} />
                    </div>
                </div>

                <div class="section">
                    <h2>{"MQTT 配置"}</h2>
                    <div class="form-row">
                        <InputField label="MQTT 服务器" value={cfg.mqtt.broker.clone()} section="mqtt" field="broker" on_change={on_change.clone()} />
                        <InputField label="端口" value={cfg.mqtt.port.to_string()} section="mqtt" field="port" on_change={on_change.clone()} />
                    </div>
                    <div class="form-row">
                        <InputField label="用户名" value={cfg.mqtt.username.clone()} section="mqtt" field="username" on_change={on_change.clone()} />
                        <InputField label="密码" value={cfg.mqtt.password.clone()} section="mqtt" field="password" on_change={on_change.clone()} />
                    </div>
                    <div class="form-row">
                        <InputField label="客户端 ID" value={cfg.mqtt.client_id.clone()} section="mqtt" field="client_id" on_change={on_change.clone()} />
                        <InputField label="主题前缀" value={cfg.mqtt.topic_prefix.clone()} section="mqtt" field="topic_prefix" on_change={on_change.clone()} />
                    </div>
                </div>

                <div class="section">
                    <h2>{"Modbus 配置"}</h2>
                    <div class="form-group">
                        <CheckboxField label="启用 Modbus" checked={cfg.modbus.enabled} section="modbus" field="enabled" on_change={on_change.clone()} />
                    </div>
                    <div class="form-row">
                        <InputField label="从站 ID" value={cfg.modbus.slave_id.to_string()} section="modbus" field="slave_id" on_change={on_change.clone()} />
                        <InputField label="波特率" value={cfg.modbus.baud_rate.to_string()} section="modbus" field="baud_rate" on_change={on_change.clone()} />
                    </div>
                    <div class="form-row">
                        <SelectField label="校验位" value={cfg.modbus.parity.clone()} options={vec!["N".to_string(), "E".to_string(), "O".to_string()]} section="modbus" field="parity" on_change={on_change.clone()} />
                        <InputField label="停止位" value={cfg.modbus.stop_bits.to_string()} section="modbus" field="stop_bits" on_change={on_change.clone()} />
                    </div>
                </div>

                <div class="section">
                    <h2>{"日志配置"}</h2>
                    <div class="form-row">
                        <SelectField label="日志级别" value={cfg.logging.level.clone()} options={vec!["debug".to_string(), "info".to_string(), "warn".to_string(), "error".to_string()]} section="logging" field="level" on_change={on_change.clone()} />
                        <InputField label="最大大小 (字节)" value={cfg.logging.max_size.to_string()} section="logging" field="max_size" on_change={on_change.clone()} />
                    </div>
                    <InputField label="日志文件路径" value={cfg.logging.file_path.clone()} section="logging" field="file_path" on_change={on_change.clone()} />
                </div>

                <button class="btn" onclick={on_save} disabled={*saving}>
                    {if *saving { "正在保存..." } else { "保存配置" }}
                </button>

                <div class="log-section" style="margin-top: 20px;">
                    <h2>
                        {"实时日志流"}
                        <span class={status_class}>{status_text}</span>
                    </h2>
                    <div class="log-container" ref={log_container_ref}>
                        {log_lines}
                    </div>
                    <div class="log-controls">
                        <button class="log-btn secondary" onclick={clear_logs}>{"清空日志"}</button>
                        <div class="auto-scroll-toggle">
                            <input type="checkbox" id="auto_scroll" checked={*auto_scroll} onchange={toggle_auto_scroll} />
                            <label for="auto_scroll">{"自动滚动"}</label>
                        </div>
                    </div>
                </div>
            </div>
        }
    } else {
        html! {
            <div class="loading">{"加载配置失败，请刷新页面重试"}</div>
        }
    }
}

#[derive(Properties, PartialEq)]
struct InputFieldProps {
    label: String,
    value: String,
    section: &'static str,
    field: &'static str,
    on_change: Callback<(String, String, String)>,
}

#[function_component(InputField)]
fn input_field(props: &InputFieldProps) -> Html {
    let onchange = {
        let on_change = props.on_change.clone();
        let section = props.section;
        let field = props.field;
        Callback::from(move |e: Event| {
            let input: HtmlInputElement = e.target_unchecked_into();
            on_change.emit((section.to_string(), field.to_string(), input.value()));
        })
    };

    html! {
        <div class="form-group">
            <label>{&props.label}</label>
            <input type="text" value={props.value.clone()} {onchange} />
        </div>
    }
}

#[derive(Properties, PartialEq)]
struct CheckboxFieldProps {
    label: String,
    checked: bool,
    section: &'static str,
    field: &'static str,
    on_change: Callback<(String, String, String)>,
}

#[function_component(CheckboxField)]
fn checkbox_field(props: &CheckboxFieldProps) -> Html {
    let onchange = {
        let on_change = props.on_change.clone();
        let section = props.section;
        let field = props.field;
        Callback::from(move |e: Event| {
            let input: HtmlInputElement = e.target_unchecked_into();
            on_change.emit((section.to_string(), field.to_string(), input.checked().to_string()));
        })
    };

    html! {
        <div class="checkbox-group">
            <input type="checkbox" checked={props.checked} {onchange} id={props.field} />
            <label for={props.field}>{&props.label}</label>
        </div>
    }
}

#[derive(Properties, PartialEq)]
struct SelectFieldProps {
    label: String,
    value: String,
    options: Vec<String>,
    section: &'static str,
    field: &'static str,
    on_change: Callback<(String, String, String)>,
}

#[function_component(SelectField)]
fn select_field(props: &SelectFieldProps) -> Html {
    let onchange = {
        let on_change = props.on_change.clone();
        let section = props.section;
        let field = props.field;
        Callback::from(move |e: Event| {
            let select: web_sys::HtmlSelectElement = e.target_unchecked_into();
            on_change.emit((section.to_string(), field.to_string(), select.value()));
        })
    };

    let options = props.options.iter().map(|opt| {
        html! {
            <option value={opt.clone()} selected={opt == &props.value}>{opt}</option>
        }
    }).collect::<Html>();

    html! {
        <div class="form-group">
            <label>{&props.label}</label>
            <select {onchange}>
                {options}
            </select>
        </div>
    }
}

fn main() {
    yew::Renderer::<App>::new().render();
}
