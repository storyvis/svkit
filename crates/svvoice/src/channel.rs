use std::cell::RefCell;
use std::collections::VecDeque;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use crate::cancellation::CancellationToken;
use crate::error::{VoiceError, VoiceErrorKind};
use crate::frame::{ControlFrame, DataFrame};

pub fn bounded_channel<T>(
    capacity: usize,
) -> Result<(BoundedSender<T>, BoundedReceiver<T>), VoiceError> {
    if capacity == 0 {
        return Err(VoiceError::new(
            VoiceErrorKind::Config,
            "bounded channel capacity must be greater than zero",
        ));
    }

    let shared = Rc::new(RefCell::new(QueueState::new(capacity)));
    Ok((
        BoundedSender {
            shared: Rc::clone(&shared),
        },
        BoundedReceiver { shared },
    ))
}

/// Single-producer sender for one topology edge.
///
/// This type is intentionally not `Clone`; fan-in is represented by multiple
/// inbound receivers or an explicit bridge/merge processor.
///
/// ```compile_fail
/// let (sender, _receiver) = svvoice::bounded_channel::<u8>(1).unwrap();
/// let _copy = sender.clone();
/// ```
pub struct BoundedSender<T> {
    shared: Rc<RefCell<QueueState<T>>>,
}

impl<T> BoundedSender<T> {
    pub fn try_send(&self, item: T) -> Result<(), TrySendError<T>> {
        self.try_send_inner(item, |_, _| {})
    }

    pub(crate) fn try_send_with_coalescing<F>(
        &self,
        item: T,
        coalesce: F,
    ) -> Result<(), TrySendError<T>>
    where
        F: FnOnce(&mut VecDeque<T>, &T),
    {
        self.try_send_inner(item, coalesce)
    }

    fn try_send_inner<F>(&self, item: T, coalesce: F) -> Result<(), TrySendError<T>>
    where
        F: FnOnce(&mut VecDeque<T>, &T),
    {
        let receiver_waker = {
            let mut state = self.shared.borrow_mut();
            if state.closed {
                return Err(TrySendError::Closed(item));
            }

            if state.queue.len() >= state.capacity {
                coalesce(&mut state.queue, &item);
            }

            if state.queue.len() >= state.capacity {
                return Err(TrySendError::Full(item));
            }

            state.queue.push_back(item);
            state.send_count = state.send_count.saturating_add(1);
            state.receiver_waker.take()
        };

        if let Some(waker) = receiver_waker {
            waker.wake();
        }

        Ok(())
    }

    pub fn send(&self, item: T) -> SendFuture<'_, T> {
        SendFuture {
            sender: self,
            item: Some(item),
            registered_wait: false,
        }
    }

    pub fn close(&self) {
        close_shared(&self.shared);
    }

    pub fn is_closed(&self) -> bool {
        self.shared.borrow().closed
    }

    pub fn capacity(&self) -> usize {
        self.shared.borrow().capacity
    }

    pub fn len(&self) -> usize {
        self.shared.borrow().queue.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn stats(&self) -> BoundedQueueStats {
        self.shared.borrow().stats()
    }

    fn register_sender_waker(&self, waker: &Waker, registered_wait: &mut bool) {
        let mut state = self.shared.borrow_mut();
        if !*registered_wait {
            state.sender_wait_count = state.sender_wait_count.saturating_add(1);
            *registered_wait = true;
        }
        state.sender_waker = Some(waker.clone());
    }
}

impl<T> fmt::Debug for BoundedSender<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BoundedSender")
            .field("stats", &self.stats())
            .finish_non_exhaustive()
    }
}

impl<T> Drop for BoundedSender<T> {
    fn drop(&mut self) {
        close_shared(&self.shared);
    }
}

/// Single-consumer receiver for one topology edge.
///
/// This type is intentionally not `Clone`; a processor with fan-in owns one
/// receiver per inbound topology edge.
///
/// ```compile_fail
/// let (_sender, receiver) = svvoice::bounded_channel::<u8>(1).unwrap();
/// let _copy = receiver.clone();
/// ```
pub struct BoundedReceiver<T> {
    shared: Rc<RefCell<QueueState<T>>>,
}

impl<T> BoundedReceiver<T> {
    pub fn try_recv(&self) -> Result<T, TryRecvError> {
        let (item, sender_waker) = {
            let mut state = self.shared.borrow_mut();
            if let Some(item) = state.queue.pop_front() {
                state.receive_count = state.receive_count.saturating_add(1);
                (Some(item), state.sender_waker.take())
            } else if state.closed {
                return Err(TryRecvError::Closed);
            } else {
                return Err(TryRecvError::Empty);
            }
        };

        if let Some(waker) = sender_waker {
            waker.wake();
        }

        Ok(item.expect("queue item must exist after pop_front"))
    }

    pub fn recv(&self) -> RecvFuture<'_, T> {
        RecvFuture {
            receiver: self,
            registered_wait: false,
        }
    }

    pub fn close(&self) {
        close_shared(&self.shared);
    }

    pub fn is_closed(&self) -> bool {
        self.shared.borrow().closed
    }

    pub fn capacity(&self) -> usize {
        self.shared.borrow().capacity
    }

    pub fn len(&self) -> usize {
        self.shared.borrow().queue.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn stats(&self) -> BoundedQueueStats {
        self.shared.borrow().stats()
    }

    pub(crate) fn drain(&self) -> Vec<T> {
        let (items, sender_waker) = {
            let mut state = self.shared.borrow_mut();
            let items = state.queue.drain(..).collect::<Vec<_>>();
            let sender_waker = if items.is_empty() {
                None
            } else {
                state.sender_waker.take()
            };
            (items, sender_waker)
        };

        if let Some(waker) = sender_waker {
            waker.wake();
        }

        items
    }

    fn register_receiver_waker(&self, waker: &Waker, registered_wait: &mut bool) {
        let mut state = self.shared.borrow_mut();
        if !*registered_wait {
            state.receiver_wait_count = state.receiver_wait_count.saturating_add(1);
            *registered_wait = true;
        }
        state.receiver_waker = Some(waker.clone());
    }
}

impl<T> fmt::Debug for BoundedReceiver<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BoundedReceiver")
            .field("stats", &self.stats())
            .finish_non_exhaustive()
    }
}

impl<T> Drop for BoundedReceiver<T> {
    fn drop(&mut self) {
        close_shared(&self.shared);
    }
}

pub struct SendFuture<'a, T> {
    sender: &'a BoundedSender<T>,
    item: Option<T>,
    registered_wait: bool,
}

impl<T> Future for SendFuture<'_, T> {
    type Output = Result<(), SendError<T>>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.get_mut();
        let item = this
            .item
            .take()
            .expect("SendFuture polled after completion");

        match this.sender.try_send(item) {
            Ok(()) => Poll::Ready(Ok(())),
            Err(TrySendError::Closed(item)) => Poll::Ready(Err(SendError::Closed(item))),
            Err(TrySendError::Full(item)) => {
                this.item = Some(item);
                this.sender
                    .register_sender_waker(cx.waker(), &mut this.registered_wait);
                Poll::Pending
            }
        }
    }
}

impl<T> Unpin for SendFuture<'_, T> {}

pub struct RecvFuture<'a, T> {
    receiver: &'a BoundedReceiver<T>,
    registered_wait: bool,
}

impl<T> Future for RecvFuture<'_, T> {
    type Output = Result<T, RecvError>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.get_mut();
        match this.receiver.try_recv() {
            Ok(item) => Poll::Ready(Ok(item)),
            Err(TryRecvError::Closed) => Poll::Ready(Err(RecvError::Closed)),
            Err(TryRecvError::Empty) => {
                this.receiver
                    .register_receiver_waker(cx.waker(), &mut this.registered_wait);
                Poll::Pending
            }
        }
    }
}

impl<T> Unpin for RecvFuture<'_, T> {}

pub async fn send_or_cancel<T>(
    sender: &BoundedSender<T>,
    item: T,
    cancel: &CancellationToken,
) -> Result<(), SendOrCancelError<T>> {
    SendOrCancelFuture {
        sender,
        cancel,
        item: Some(item),
        registered_wait: false,
    }
    .await
}

struct SendOrCancelFuture<'a, T> {
    sender: &'a BoundedSender<T>,
    cancel: &'a CancellationToken,
    item: Option<T>,
    registered_wait: bool,
}

impl<T> Future for SendOrCancelFuture<'_, T> {
    type Output = Result<(), SendOrCancelError<T>>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.get_mut();
        let item = this
            .item
            .take()
            .expect("SendOrCancelFuture polled after completion");

        if this.cancel.is_cancelled() {
            return Poll::Ready(Err(SendOrCancelError::Cancelled(item)));
        }

        match this.sender.try_send(item) {
            Ok(()) => Poll::Ready(Ok(())),
            Err(TrySendError::Closed(item)) => Poll::Ready(Err(SendOrCancelError::Closed(item))),
            Err(TrySendError::Full(item)) => {
                this.item = Some(item);
                this.sender
                    .register_sender_waker(cx.waker(), &mut this.registered_wait);
                this.cancel.register_waker(cx.waker());
                Poll::Pending
            }
        }
    }
}

impl<T> Unpin for SendOrCancelFuture<'_, T> {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoundedQueueStats {
    pub capacity: usize,
    pub depth: usize,
    pub closed: bool,
    pub send_count: u64,
    pub receive_count: u64,
    pub sender_wait_count: u64,
    pub receiver_wait_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrySendError<T> {
    Full(T),
    Closed(T),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendError<T> {
    Closed(T),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TryRecvError {
    Empty,
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecvError {
    Closed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendOrCancelError<T> {
    Cancelled(T),
    Closed(T),
}

pub struct ProcessorInbox {
    pub control: BoundedReceiver<ControlFrame>,
    pub inbound_edges: Vec<BoundedReceiver<DataFrame>>,
}

impl ProcessorInbox {
    pub fn new(
        control: BoundedReceiver<ControlFrame>,
        inbound_edges: Vec<BoundedReceiver<DataFrame>>,
    ) -> Self {
        Self {
            control,
            inbound_edges,
        }
    }

    pub fn try_recv_priority(&self) -> Result<ProcessorInboxFrame, TryRecvError> {
        let mut all_closed = false;

        match self.control.try_recv() {
            Ok(control) => return Ok(ProcessorInboxFrame::Control(control)),
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Closed) => {
                all_closed = true;
            }
        }

        for (edge_index, receiver) in self.inbound_edges.iter().enumerate() {
            match receiver.try_recv() {
                Ok(data) => {
                    return Ok(ProcessorInboxFrame::Data { edge_index, data });
                }
                Err(TryRecvError::Empty) => {
                    all_closed = false;
                }
                Err(TryRecvError::Closed) => {}
            }
        }

        if all_closed {
            Err(TryRecvError::Closed)
        } else {
            Err(TryRecvError::Empty)
        }
    }

    pub(crate) fn drain_data(&self) -> Vec<DataFrame> {
        let mut drained = Vec::new();
        for receiver in &self.inbound_edges {
            drained.extend(receiver.drain());
        }
        drained
    }
}

pub struct ProcessorControlHandle {
    pub control: BoundedSender<ControlFrame>,
}

impl ProcessorControlHandle {
    pub fn new(control: BoundedSender<ControlFrame>) -> Self {
        Self { control }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ProcessorInboxFrame {
    Control(ControlFrame),
    Data { edge_index: usize, data: DataFrame },
}

struct QueueState<T> {
    queue: VecDeque<T>,
    capacity: usize,
    closed: bool,
    sender_waker: Option<Waker>,
    receiver_waker: Option<Waker>,
    send_count: u64,
    receive_count: u64,
    sender_wait_count: u64,
    receiver_wait_count: u64,
}

impl<T> QueueState<T> {
    fn new(capacity: usize) -> Self {
        Self {
            queue: VecDeque::with_capacity(capacity),
            capacity,
            closed: false,
            sender_waker: None,
            receiver_waker: None,
            send_count: 0,
            receive_count: 0,
            sender_wait_count: 0,
            receiver_wait_count: 0,
        }
    }

    fn stats(&self) -> BoundedQueueStats {
        BoundedQueueStats {
            capacity: self.capacity,
            depth: self.queue.len(),
            closed: self.closed,
            send_count: self.send_count,
            receive_count: self.receive_count,
            sender_wait_count: self.sender_wait_count,
            receiver_wait_count: self.receiver_wait_count,
        }
    }
}

fn close_shared<T>(shared: &Rc<RefCell<QueueState<T>>>) {
    let (sender_waker, receiver_waker) = {
        let mut state = shared.borrow_mut();
        if state.closed {
            return;
        }

        state.closed = true;
        (state.sender_waker.take(), state.receiver_waker.take())
    };

    if let Some(waker) = sender_waker {
        waker.wake();
    }
    if let Some(waker) = receiver_waker {
        waker.wake();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{FrameSource, TextRole};
    use crate::ids::{Epoch, FrameSeq, TurnId};
    use crate::time::VoiceInstant;
    use std::future::Future;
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

    fn poll_once<F: Future>(future: Pin<&mut F>, waker: &Waker) -> Poll<F::Output> {
        let mut cx = Context::from_waker(waker);
        future.poll(&mut cx)
    }

    fn text_frame(text: &str) -> DataFrame {
        DataFrame::TextDelta {
            role: TextRole::User,
            turn_id: TurnId::from("turn"),
            epoch: Epoch::ZERO,
            text: text.to_owned(),
            is_final: false,
            source: FrameSource {
                node_id: None,
                sequence: FrameSeq::new(0),
                emitted_at: VoiceInstant::ZERO,
            },
        }
    }

    #[test]
    fn bounded_channel_rejects_zero_capacity() {
        let error = bounded_channel::<u8>(0).expect_err("zero capacity must fail");

        assert_eq!(error.kind, VoiceErrorKind::Config);
    }

    #[test]
    fn data_queue_preserves_fifo_order() {
        let (sender, receiver) = bounded_channel(2).expect("channel should build");

        sender.try_send(1).expect("send 1");
        sender.try_send(2).expect("send 2");

        assert_eq!(receiver.try_recv(), Ok(1));
        assert_eq!(receiver.try_recv(), Ok(2));
    }

    #[test]
    fn strict_capacity_rejects_extra_try_send() {
        let (sender, receiver) = bounded_channel(1).expect("channel should build");

        sender.try_send(1).expect("send");
        assert_eq!(sender.try_send(2), Err(TrySendError::Full(2)));
        assert_eq!(receiver.try_recv(), Ok(1));
    }

    #[test]
    fn full_queue_blocks_send_until_receive_frees_capacity() {
        let (sender, receiver) = bounded_channel(1).expect("channel should build");
        let (counter, waker) = counting_waker();

        sender.try_send(1).expect("initial send");
        let mut send = sender.send(2);

        assert!(matches!(
            poll_once(Pin::new(&mut send), &waker),
            Poll::Pending
        ));
        assert_eq!(sender.stats().sender_wait_count, 1);

        assert_eq!(receiver.try_recv(), Ok(1));
        assert_eq!(counter.0.load(Ordering::SeqCst), 1);
        assert!(matches!(
            poll_once(Pin::new(&mut send), &waker),
            Poll::Ready(Ok(()))
        ));
        assert_eq!(receiver.try_recv(), Ok(2));
    }

    #[test]
    fn empty_queue_blocks_receive_until_send_arrives() {
        let (sender, receiver) = bounded_channel(1).expect("channel should build");
        let (counter, waker) = counting_waker();
        let mut recv = receiver.recv();

        assert!(matches!(
            poll_once(Pin::new(&mut recv), &waker),
            Poll::Pending
        ));
        assert_eq!(receiver.stats().receiver_wait_count, 1);

        sender.try_send(7).expect("send");
        assert_eq!(counter.0.load(Ordering::SeqCst), 1);
        assert_eq!(poll_once(Pin::new(&mut recv), &waker), Poll::Ready(Ok(7)));
    }

    #[test]
    fn closing_wakes_blocked_send() {
        let (sender, receiver) = bounded_channel(1).expect("channel should build");
        let (counter, waker) = counting_waker();

        sender.try_send(1).expect("initial send");
        let mut send = sender.send(2);
        assert!(matches!(
            poll_once(Pin::new(&mut send), &waker),
            Poll::Pending
        ));

        receiver.close();

        assert_eq!(counter.0.load(Ordering::SeqCst), 1);
        assert_eq!(
            poll_once(Pin::new(&mut send), &waker),
            Poll::Ready(Err(SendError::Closed(2)))
        );
    }

    #[test]
    fn closing_wakes_blocked_receive() {
        let (_sender, receiver) = bounded_channel::<u8>(1).expect("channel should build");
        let (counter, waker) = counting_waker();
        let mut recv = receiver.recv();

        assert!(matches!(
            poll_once(Pin::new(&mut recv), &waker),
            Poll::Pending
        ));

        receiver.close();

        assert_eq!(counter.0.load(Ordering::SeqCst), 1);
        assert_eq!(
            poll_once(Pin::new(&mut recv), &waker),
            Poll::Ready(Err(RecvError::Closed))
        );
    }

    #[test]
    fn cancellation_wakes_blocked_send_and_returns_unsent_item() {
        let (sender, receiver) = bounded_channel(1).expect("channel should build");
        let source = crate::CancellationSource::new();
        let token = source.token();
        let (counter, waker) = counting_waker();

        sender.try_send(1).expect("initial send");
        let mut send = std::pin::pin!(send_or_cancel(&sender, 2, &token));
        assert!(matches!(poll_once(send.as_mut(), &waker), Poll::Pending));

        source.cancel("interrupt");

        assert_eq!(counter.0.load(Ordering::SeqCst), 1);
        assert_eq!(
            poll_once(send.as_mut(), &waker),
            Poll::Ready(Err(SendOrCancelError::Cancelled(2)))
        );
        assert_eq!(receiver.try_recv(), Ok(1));
        assert_eq!(receiver.try_recv(), Err(TryRecvError::Empty));
    }

    #[test]
    fn cancellation_before_send_returns_immediately() {
        let (sender, receiver) = bounded_channel(1).expect("channel should build");
        let source = crate::CancellationSource::new();
        let token = source.token();
        let (_counter, waker) = counting_waker();

        source.cancel("interrupt");
        let mut send = std::pin::pin!(send_or_cancel(&sender, 9, &token));

        assert_eq!(
            poll_once(send.as_mut(), &waker),
            Poll::Ready(Err(SendOrCancelError::Cancelled(9)))
        );
        assert_eq!(receiver.try_recv(), Err(TryRecvError::Empty));
    }

    #[test]
    fn send_or_cancel_reports_closed_channel() {
        let (sender, receiver) = bounded_channel(1).expect("channel should build");
        let source = crate::CancellationSource::new();
        let token = source.token();
        let (_counter, waker) = counting_waker();

        receiver.close();
        let mut send = std::pin::pin!(send_or_cancel(&sender, 9, &token));

        assert_eq!(
            poll_once(send.as_mut(), &waker),
            Poll::Ready(Err(SendOrCancelError::Closed(9)))
        );
    }

    #[test]
    fn processor_inbox_polls_control_before_data() {
        let (control_tx, control_rx) = bounded_channel(1).expect("control channel");
        let (data_tx, data_rx) = bounded_channel(1).expect("data channel");
        let inbox = ProcessorInbox::new(control_rx, vec![data_rx]);

        data_tx
            .try_send(text_frame("data"))
            .expect("data send should succeed");
        control_tx
            .try_send(ControlFrame::Drain {
                at: VoiceInstant::ZERO,
            })
            .expect("control send should succeed");

        assert!(matches!(
            inbox.try_recv_priority(),
            Ok(ProcessorInboxFrame::Control(ControlFrame::Drain { .. }))
        ));
    }

    #[test]
    fn processor_inbox_polls_data_edges_in_declared_order() {
        let (_control_tx, control_rx) = bounded_channel(1).expect("control channel");
        let (first_tx, first_rx) = bounded_channel(1).expect("first data channel");
        let (second_tx, second_rx) = bounded_channel(1).expect("second data channel");
        let inbox = ProcessorInbox::new(control_rx, vec![first_rx, second_rx]);

        second_tx
            .try_send(text_frame("second"))
            .expect("second send should succeed");
        first_tx
            .try_send(text_frame("first"))
            .expect("first send should succeed");

        match inbox.try_recv_priority() {
            Ok(ProcessorInboxFrame::Data { edge_index, data }) => {
                assert_eq!(edge_index, 0);
                assert!(matches!(data, DataFrame::TextDelta { ref text, .. } if text == "first"));
            }
            other => panic!("expected first edge data, got {other:?}"),
        }

        match inbox.try_recv_priority() {
            Ok(ProcessorInboxFrame::Data { edge_index, data }) => {
                assert_eq!(edge_index, 1);
                assert!(matches!(data, DataFrame::TextDelta { ref text, .. } if text == "second"));
            }
            other => panic!("expected second edge data, got {other:?}"),
        }
    }

    #[test]
    fn explicit_bridge_style_fan_in_uses_multiple_spsc_receivers() {
        let (_control_tx, control_rx) = bounded_channel(1).expect("control channel");
        let (tool_result_tx, tool_result_rx) = bounded_channel(1).expect("tool edge");
        let (stt_tx, stt_rx) = bounded_channel(1).expect("stt edge");
        let inbox = ProcessorInbox::new(control_rx, vec![tool_result_rx, stt_rx]);

        tool_result_tx
            .try_send(text_frame("tool"))
            .expect("tool result send");
        stt_tx.try_send(text_frame("stt")).expect("stt send");

        assert!(matches!(
            inbox.try_recv_priority(),
            Ok(ProcessorInboxFrame::Data { edge_index: 0, .. })
        ));
        assert!(matches!(
            inbox.try_recv_priority(),
            Ok(ProcessorInboxFrame::Data { edge_index: 1, .. })
        ));
    }

    #[test]
    fn queue_stats_expose_depth_capacity_and_wait_counts() {
        let (sender, receiver) = bounded_channel(2).expect("channel should build");
        let (_counter, waker) = counting_waker();
        let mut recv = receiver.recv();

        assert!(matches!(
            poll_once(Pin::new(&mut recv), &waker),
            Poll::Pending
        ));
        sender.try_send(1).expect("send");

        let stats = sender.stats();
        assert_eq!(stats.capacity, 2);
        assert_eq!(stats.depth, 1);
        assert_eq!(stats.send_count, 1);
        assert_eq!(stats.receive_count, 0);
        assert_eq!(stats.receiver_wait_count, 1);
        assert!(!stats.closed);
    }
}
