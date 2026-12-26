//! 异步运行时统一入口：桌面端委托给 `tauri::async_runtime`，独立 SDK 宿主（`sayit_sdk_host`）
//! 优先复用调用方注入的 Tokio handle，否则惰性创建受限线程数的共享多线程运行时。

#[cfg(not(sayit_sdk_host))]
pub fn handle() -> tokio::runtime::Handle {
    tauri::async_runtime::handle().inner().clone()
}

#[cfg(not(sayit_sdk_host))]
pub fn spawn<F>(future: F) -> tokio::task::JoinHandle<F::Output>
where
    F: std::future::Future + Send + 'static,
    F::Output: Send + 'static,
{
    handle().spawn(future)
}

#[cfg(not(sayit_sdk_host))]
pub fn spawn_blocking<F, R>(func: F) -> tokio::task::JoinHandle<R>
where
    F: FnOnce() -> R + Send + 'static,
    R: Send + 'static,
{
    handle().spawn_blocking(func)
}

#[cfg(not(sayit_sdk_host))]
pub fn block_on<F: std::future::Future>(future: F) -> F::Output {
    tauri::async_runtime::block_on(future)
}

#[cfg(sayit_sdk_host)]
mod sdk_host_rt {
    use std::sync::OnceLock;

    static CONFIGURED_HANDLE: OnceLock<tokio::runtime::Handle> = OnceLock::new();
    static FALLBACK_RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();

    pub fn configure_runtime_handle(handle: tokio::runtime::Handle) {
        let _ = CONFIGURED_HANDLE.set(handle);
    }

    pub fn handle() -> tokio::runtime::Handle {
        if let Some(configured) = CONFIGURED_HANDLE.get() {
            return configured.clone();
        }
        FALLBACK_RUNTIME
            .get_or_init(|| {
                tokio::runtime::Builder::new_multi_thread()
                    .enable_all()
                    .worker_threads(
                        std::thread::available_parallelism()
                            .map(|n| n.get().clamp(2, 4))
                            .unwrap_or(4),
                    )
                    .thread_name("sayit-sdk-rt")
                    .build()
                    .expect("sayit-sdk tokio runtime")
            })
            .handle()
            .clone()
    }

    pub fn spawn<F>(future: F) -> tokio::task::JoinHandle<F::Output>
    where
        F: std::future::Future + Send + 'static,
        F::Output: Send + 'static,
    {
        handle().spawn(future)
    }

    pub fn spawn_blocking<F, R>(func: F) -> tokio::task::JoinHandle<R>
    where
        F: FnOnce() -> R + Send + 'static,
        R: Send + 'static,
    {
        handle().spawn_blocking(func)
    }

    pub fn block_on<F: std::future::Future>(future: F) -> F::Output {
        if tokio::runtime::Handle::try_current().is_ok() {
            tokio::task::block_in_place(|| handle().block_on(future))
        } else {
            handle().block_on(future)
        }
    }
}

#[cfg(sayit_sdk_host)]
pub use sdk_host_rt::{block_on, configure_runtime_handle, handle, spawn, spawn_blocking};
