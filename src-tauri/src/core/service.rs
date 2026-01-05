use std::sync::Arc;
use serde::{Serialize, Deserialize};
use crate::proxy::{ProxyConfig, TokenManager};
use crate::proxy::monitor::ProxyMonitor;

/// 反代服务状态
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyStatus {
    pub running: bool,
    pub port: u16,
    pub base_url: String,
    pub active_accounts: usize,
}

/// 反代服务实例
pub struct ProxyServiceInstance {
    pub config: ProxyConfig,
    pub token_manager: Arc<TokenManager>,
    pub axum_server: crate::proxy::AxumServer,
    pub server_handle: tokio::task::JoinHandle<()>,
}

/// 核心启动逻辑
/// 
/// 这个函数独立于 Tauri AppHandle (monitor_handle 是可选的)
pub async fn start_proxy_server_core(
    config: ProxyConfig,
    monitor_handle: Option<tauri::AppHandle>,
    // 允许传入现有的 monitor (GUI 模式)，或者新建 (CLI 模式)
    existing_monitor: Option<Arc<ProxyMonitor>>,
) -> Result<(ProxyServiceInstance, Arc<ProxyMonitor>), String> {
    
    // 1. Monitor 初始化
    let monitor = if let Some(m) = existing_monitor {
        // 更新 enabled 状态
        m.set_enabled(config.enable_logging);
        m
    } else {
        let m = Arc::new(ProxyMonitor::new(1000, monitor_handle));
        m.set_enabled(config.enable_logging);
        m
    };
    
    // 2. 初始化 Token 管理器
    let app_data_dir = crate::modules::account::get_data_dir()?;
    // Ensure accounts dir exists
    let _ = crate::modules::account::get_accounts_dir()?;
    let accounts_dir = app_data_dir.clone();
    
    let token_manager = Arc::new(TokenManager::new(accounts_dir));
    // 同步 UI 传递的调度配置
    token_manager.update_sticky_config(config.scheduling.clone()).await;
    
    // 3. 加载账号
    let active_accounts = token_manager.load_accounts().await
        .map_err(|e| format!("加载账号失败: {}", e))?;
    
    if active_accounts == 0 {
        let zai_enabled = config.zai.enabled
            && !matches!(config.zai.dispatch_mode, crate::proxy::ZaiDispatchMode::Off);
        if !zai_enabled {
            return Err("没有可用账号，请先添加账号".to_string());
        }
    }
    
    // 4. 启动 Axum 服务器
    let (axum_server, server_handle) =
        match crate::proxy::AxumServer::start(
            config.get_bind_address().to_string(),
            config.port,
            token_manager.clone(),
            config.anthropic_mapping.clone(),
            config.openai_mapping.clone(),
            config.custom_mapping.clone(),
            config.request_timeout,
            config.upstream_proxy.clone(),
            crate::proxy::ProxySecurityConfig::from_proxy_config(&config),
            config.zai.clone(),
            monitor.clone(),
        ).await {
            Ok((server, handle)) => (server, handle),
            Err(e) => return Err(format!("启动 Axum 服务器失败: {}", e)),
        };
    
    // 5. 保存配置到全局 AppConfig (这一步是副作用，但对于核心服务来说是合理的)
    if let Ok(mut app_config) = crate::modules::config::load_app_config() {
        app_config.proxy = config.clone();
        if let Err(e) = crate::modules::config::save_app_config(&app_config) {
            tracing::warn!("保存配置失败: {}", e);
        }
    }

    let instance = ProxyServiceInstance {
        config,
        token_manager,
        axum_server,
        server_handle,
    };
    
    Ok((instance, monitor))
}
