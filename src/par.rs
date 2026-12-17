//! `std::thread::scope`, except on wasm32 where there are no threads: `spawn` runs the closure
//! right away on the calling thread. Results are identical because every spawned job is
//! independent and joined in order.

#[cfg(not(target_arch = "wasm32"))]
pub use std::thread::scope;

#[cfg(target_arch = "wasm32")]
pub use single::scope;

#[cfg(target_arch = "wasm32")]
mod single {
    use std::marker::PhantomData;

    pub struct Scope<'scope, 'env: 'scope> {
        _scope: PhantomData<&'scope mut &'scope ()>,
        _env: PhantomData<&'env mut &'env ()>,
    }

    pub struct Handle<T>(T);

    impl<T> Handle<T> {
        pub fn join(self) -> Result<T, Box<dyn std::any::Any + Send + 'static>> {
            Ok(self.0)
        }
    }

    impl<'scope, 'env> Scope<'scope, 'env> {
        pub fn spawn<F, T>(&'scope self, f: F) -> Handle<T>
        where
            F: FnOnce() -> T + Send + 'scope,
            T: Send + 'scope,
        {
            Handle(f())
        }
    }

    pub fn scope<'env, F, T>(f: F) -> T
    where
        F: for<'scope> FnOnce(&'scope Scope<'scope, 'env>) -> T,
    {
        f(&Scope { _scope: PhantomData, _env: PhantomData })
    }
}
