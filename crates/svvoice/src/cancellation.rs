use std::cell::RefCell;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CancellationReason {
    message: String,
}

impl CancellationReason {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

impl From<String> for CancellationReason {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

impl From<&str> for CancellationReason {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl fmt::Display for CancellationReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cancelled {
    reason: Option<CancellationReason>,
}

impl Cancelled {
    pub fn reason(&self) -> Option<&CancellationReason> {
        self.reason.as_ref()
    }
}

pub struct CancellationSource {
    state: Rc<RefCell<CancellationState>>,
}

impl CancellationSource {
    pub fn new() -> Self {
        Self {
            state: Rc::new(RefCell::new(CancellationState::default())),
        }
    }

    pub fn token(&self) -> CancellationToken {
        CancellationToken {
            state: Rc::clone(&self.state),
        }
    }

    /// Cancels this source and wakes every waiter.
    ///
    /// Returns `true` only for the first cancellation call. Later calls keep
    /// the original reason and do not create a new invalidation generation.
    pub fn cancel(&self, reason: impl Into<CancellationReason>) -> bool {
        let waiters = {
            let mut state = self.state.borrow_mut();
            if state.cancelled {
                return false;
            }

            state.cancelled = true;
            state.reason = Some(reason.into());
            std::mem::take(&mut state.waiters)
        };

        for waiter in waiters {
            waiter.wake();
        }

        true
    }

    pub fn is_cancelled(&self) -> bool {
        self.state.borrow().cancelled
    }
}

impl Default for CancellationSource {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for CancellationSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CancellationSource")
            .field("cancelled", &self.is_cancelled())
            .finish_non_exhaustive()
    }
}

#[derive(Clone)]
pub struct CancellationToken {
    state: Rc<RefCell<CancellationState>>,
}

impl CancellationToken {
    pub fn is_cancelled(&self) -> bool {
        self.state.borrow().cancelled
    }

    pub fn cancelled_reason(&self) -> Option<CancellationReason> {
        self.state.borrow().reason.clone()
    }

    pub fn cancelled(&self) -> CancellationFuture {
        CancellationFuture {
            state: Rc::clone(&self.state),
        }
    }

    pub(crate) fn register_waker(&self, waker: &Waker) {
        self.state.borrow_mut().register(waker);
    }
}

impl fmt::Debug for CancellationToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CancellationToken")
            .field("cancelled", &self.is_cancelled())
            .finish_non_exhaustive()
    }
}

pub struct CancellationFuture {
    state: Rc<RefCell<CancellationState>>,
}

impl Future for CancellationFuture {
    type Output = Cancelled;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let mut state = self.state.borrow_mut();
        if state.cancelled {
            return Poll::Ready(Cancelled {
                reason: state.reason.clone(),
            });
        }

        state.register(cx.waker());
        Poll::Pending
    }
}

impl Unpin for CancellationFuture {}

#[derive(Default)]
struct CancellationState {
    cancelled: bool,
    reason: Option<CancellationReason>,
    waiters: Vec<Waker>,
}

impl CancellationState {
    fn register(&mut self, waker: &Waker) {
        if let Some(existing) = self
            .waiters
            .iter_mut()
            .find(|existing| existing.will_wake(waker))
        {
            *existing = waker.clone();
        } else {
            self.waiters.push(waker.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::pin::Pin;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::task::{Wake, Waker};

    #[derive(Debug)]
    struct CountWake(AtomicUsize);

    impl Wake for CountWake {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }

        fn wake_by_ref(self: &Arc<Self>) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn counting_waker() -> (Arc<CountWake>, Waker) {
        let counter = Arc::new(CountWake(AtomicUsize::new(0)));
        let waker = Waker::from(Arc::clone(&counter));
        (counter, waker)
    }

    #[test]
    fn token_starts_not_cancelled() {
        let source = CancellationSource::new();
        let token = source.token();

        assert!(!source.is_cancelled());
        assert!(!token.is_cancelled());
        assert_eq!(token.cancelled_reason(), None);
    }

    #[test]
    fn cancel_wakes_registered_waiter() {
        let source = CancellationSource::new();
        let token = source.token();
        let mut future = token.cancelled();
        let (counter, waker) = counting_waker();
        let mut cx = Context::from_waker(&waker);

        assert!(matches!(Pin::new(&mut future).poll(&mut cx), Poll::Pending));
        assert_eq!(counter.0.load(Ordering::SeqCst), 0);

        assert!(source.cancel("interrupt"));

        assert_eq!(counter.0.load(Ordering::SeqCst), 1);
        let cancelled = match Pin::new(&mut future).poll(&mut cx) {
            Poll::Ready(cancelled) => cancelled,
            Poll::Pending => panic!("future should be ready after cancellation"),
        };
        assert_eq!(
            cancelled.reason().map(CancellationReason::message),
            Some("interrupt")
        );
    }

    #[test]
    fn cancellation_is_visible_to_cloned_tokens() {
        let source = CancellationSource::new();
        let token_a = source.token();
        let token_b = token_a.clone();

        assert!(source.cancel("shutdown"));

        assert!(token_a.is_cancelled());
        assert!(token_b.is_cancelled());
        assert_eq!(
            token_b
                .cancelled_reason()
                .as_ref()
                .map(CancellationReason::message),
            Some("shutdown")
        );
    }

    #[test]
    fn second_cancel_does_not_replace_reason() {
        let source = CancellationSource::new();
        let token = source.token();

        assert!(source.cancel("first"));
        assert!(!source.cancel("second"));

        assert_eq!(
            token
                .cancelled_reason()
                .as_ref()
                .map(CancellationReason::message),
            Some("first")
        );
    }

    #[test]
    fn future_created_after_cancellation_is_ready_immediately() {
        let source = CancellationSource::new();
        let token = source.token();
        let (counter, waker) = counting_waker();
        let mut cx = Context::from_waker(&waker);

        source.cancel("already done");
        let mut future = token.cancelled();

        assert!(matches!(
            Pin::new(&mut future).poll(&mut cx),
            Poll::Ready(Cancelled { .. })
        ));
        assert_eq!(counter.0.load(Ordering::SeqCst), 0);
    }
}
